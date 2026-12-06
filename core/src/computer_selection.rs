//! Deterministic election over a snapshot of provisionable computer offerings.
use anyhow::{ensure, Result};
use magicmtn_sdk::computer::{ComputerAllocation, ComputerOffering, OperatingSystem};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use uuid::Uuid;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wildcard {
    Any,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Quantity {
    Exact(u32),
    Range([u32; 2]),
    Any(Wildcard),
}

impl Quantity {
    fn bounds(self) -> (u32, u32) {
        match self {
            Self::Any(_) => (1, u32::MAX),
            Self::Range([lo, hi]) => (lo, hi),
            Self::Exact(n) => (n, n),
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ComputerFilters {
    pub os: OperatingSystem,
    /// Whole GiB. Offerings can advertise finer memory granularity in MiB.
    pub ram: Quantity,
    pub vcpu: Quantity,
    pub disk: Quantity,
}
impl Default for ComputerFilters {
    fn default() -> Self {
        Self {
            os: OperatingSystem::Linux,
            ram: Quantity::Exact(1),
            vcpu: Quantity::Exact(1),
            disk: Quantity::Exact(10),
        }
    }
}
impl ComputerFilters {
    pub fn validate(&self) -> Result<()> {
        for q in [self.ram, self.vcpu, self.disk] {
            let (lo, hi) = q.bounds();
            ensure!(
                lo > 0 && lo <= hi,
                "resource bounds must be positive and ordered"
            );
        }
        ensure!(
            matches!(self.disk, Quantity::Any(_)) || self.disk.bounds().1 <= 100,
            "disk cannot exceed 100 GiB"
        );
        Ok(())
    }
    /// Iterate matching offerings and their smallest feasible disk allocations.
    pub fn eligible<'a>(
        &'a self,
        offerings: impl IntoIterator<Item = (&'a str, Uuid, &'a ComputerOffering)> + 'a,
    ) -> Result<impl Iterator<Item = Candidate> + 'a> {
        self.validate()?;
        Ok(offerings
            .into_iter()
            .filter_map(move |(provider, connection, offer)| {
                let disk_gib = self.disk_for(offer)?;
                Some(Candidate {
                    provider: provider.into(),
                    connection,
                    allocation: ComputerAllocation {
                        offering_id: offer.id.clone(),
                        disk_gib,
                    },
                })
            }))
    }
    fn disk_for(&self, offer: &ComputerOffering) -> Option<u32> {
        let (ram_min, ram_max) = self.ram.bounds();
        let mib = u64::from(offer.ram_mib);
        let (cpu_min, cpu_max) = self.vcpu.bounds();
        if self.os != offer.os
            || !matches!(self.ram, Quantity::Any(_))
                && !(u64::from(ram_min) * 1024..=u64::from(ram_max) * 1024).contains(&mib)
            || !(cpu_min..=cpu_max).contains(&offer.vcpu)
        {
            return None;
        }
        let (lo, hi) = self.disk.bounds();
        let disk = offer.min_disk_gib.max(lo).max(5);
        let ceiling = if matches!(self.disk, Quantity::Range(_)) {
            hi
        } else {
            100
        };
        (disk <= ceiling.min(100).min(offer.max_disk_gib)).then_some(disk)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub provider: String,
    pub connection: Uuid,
    pub allocation: ComputerAllocation,
}

/// Layers compare eligible candidates using immutable inputs for an election.
/// A lower key wins. Install layers in descending priority.
pub trait ElectionLayer: Send + Sync {
    fn rank(&self, candidate: &Candidate) -> i64;
}

#[derive(Default)]
pub struct ComputerEligibleSetElectionDecider<'a> {
    pub layers: &'a [&'a dyn ElectionLayer],
}

impl ComputerEligibleSetElectionDecider<'_> {
    pub fn compare(&self, a: &Candidate, b: &Candidate) -> Ordering {
        for layer in self.layers {
            let order = layer.rank(a).cmp(&layer.rank(b));
            if order != Ordering::Equal {
                return order;
            }
        }
        a.allocation
            .disk_gib
            .cmp(&b.allocation.disk_gib)
            .then_with(|| a.provider.cmp(&b.provider))
            .then_with(|| a.allocation.offering_id.cmp(&b.allocation.offering_id))
            .then_with(|| a.connection.cmp(&b.connection))
    }

    /// Elect with a single linear scan, retaining only the best eligible candidate.
    /// For n offerings and k constant-time ranking layers, this takes O(n * (k + 1))
    /// time and O(1) auxiliary space for bounded identifiers. With a fixed number
    /// of layers, time is O(n). Filtering and comparison are lazy and need no sort.
    ///
    /// With the default decider, a 10 GiB minimum selects an adjustable 1–100 GiB
    /// offering at 10 GiB ahead of a fixed 12 GiB offering. A disk range of 10–11
    /// GiB excludes that fixed offering. Equal disk allocations use stable IDs,
    /// so reversing the input order produces the same winner.
    pub fn elect<'a>(
        &self,
        filters: &'a ComputerFilters,
        offerings: impl IntoIterator<Item = (&'a str, Uuid, &'a ComputerOffering)> + 'a,
    ) -> Result<Option<Candidate>> {
        Ok(filters
            .eligible(offerings)?
            .min_by(|a, b| self.compare(a, b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn offer(id: &str, vcpu: u32, ram: u32, min: u32, max: u32) -> ComputerOffering {
        ComputerOffering {
            id: id.into(),
            os: OperatingSystem::Linux,
            vcpu,
            ram_mib: ram * 1024,
            min_disk_gib: min,
            max_disk_gib: max,
        }
    }

    #[test]
    fn exact_wildcard_range_and_disk_bounds() {
        let offers = [
            offer("elastic", 4, 8, 1, 100),
            offer("fixed", 2, 4, 12, 12),
            offer("oversized", 1, 1, 101, 128),
        ];
        let select = |input: Value| {
            let filters = serde_json::from_value(input).unwrap();
            ComputerEligibleSetElectionDecider::default()
                .elect(&filters, offers.iter().map(|o| ("test", Uuid::nil(), o)))
                .map(|c| c.map(|c| (c.allocation.offering_id, c.allocation.disk_gib)))
        };
        for (input, id, disk) in [
            (json!({"ram":8,"vcpu":4}), "elastic", 10),
            (json!({"ram":8,"vcpu":"any","disk":"any"}), "elastic", 5),
            (json!({"ram":[4,8],"vcpu":2}), "fixed", 12),
            (json!({"ram":8,"vcpu":4,"disk":[100,100]}), "elastic", 100),
        ] {
            assert_eq!(select(input).unwrap(), Some((id.into(), disk)));
        }
        for input in [
            json!({}),
            json!({"ram":4,"vcpu":2,"disk":[5,10]}),
            json!({"os":"windows"}),
        ] {
            assert!(select(input).unwrap().is_none());
        }
        assert!(select(json!({"disk":101})).is_err());
        assert!(select(json!({"ram":[8,4]})).is_err());
    }

    #[test]
    fn equal_disk_uses_stable_identity_and_layers_have_configured_priority() {
        struct Prefer(&'static str);
        impl ElectionLayer for Prefer {
            fn rank(&self, c: &Candidate) -> i64 {
                i64::from(c.provider != self.0)
            }
        }
        let a = offer("a", 1, 1, 1, 100);
        let b = offer("b", 1, 1, 10, 50);
        for order in [
            [("a", Uuid::nil(), &a), ("b", Uuid::nil(), &b)],
            [("b", Uuid::nil(), &b), ("a", Uuid::nil(), &a)],
        ] {
            let select = |layers: &[&dyn ElectionLayer]| {
                ComputerEligibleSetElectionDecider { layers }
                    .elect(&ComputerFilters::default(), order)
                    .unwrap()
                    .unwrap()
                    .provider
            };
            assert_eq!(select(&[]), "a");
            assert_eq!(select(&[&Prefer("b"), &Prefer("a")]), "b");
        }
    }
}
