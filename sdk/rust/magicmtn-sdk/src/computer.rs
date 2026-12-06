//! Machine configurations advertised by a sandbox provider.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OperatingSystem {
    #[default]
    Linux,
    Windows,
    Macos,
}

/// One deployable CPU and memory combination. Disk endpoints are inclusive,
/// in whole GiB, and every whole size between them must be provisionable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComputerOffering {
    pub id: String,
    pub os: OperatingSystem,
    pub ram_mib: u32,
    pub vcpu: u32,
    pub min_disk_gib: u32,
    pub max_disk_gib: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComputerAllocation {
    pub offering_id: String,
    pub disk_gib: u32,
}

impl ComputerOffering {
    pub fn supports(&self, allocation: &ComputerAllocation) -> bool {
        self.id == allocation.offering_id
            && (self.min_disk_gib..=self.max_disk_gib).contains(&allocation.disk_gib)
    }
}
