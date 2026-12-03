//! Host-selected bounds for persistent provider RPC frames.
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    io::{BufRead, Read, Write},
};

pub const MAX_MESSAGE_BYTES_ENV: &str = "MAGICMTN_RPC_MAX_MESSAGE_BYTES";
pub const PROVIDER_LIMITS_ENV: &str = "MAGICMTN_RPC_PROVIDER_LIMITS";
pub const DEFAULT_MAX_MESSAGE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageLimit(u64);

impl MessageLimit {
    pub fn new(bytes: u64) -> Result<Self> {
        ensure!(
            bytes > 0 && bytes < u64::MAX && usize::try_from(bytes).is_ok(),
            "invalid RPC message limit"
        );
        Ok(Self(bytes))
    }

    /// The host passes its resolved policy to the child, including after env_clear.
    pub fn from_env() -> Result<Self> {
        global_limit(optional_env(MAX_MESSAGE_BYTES_ENV)?.as_deref())
    }

    pub fn bytes(self) -> u64 {
        self.0
    }

    pub fn read_frame(
        self,
        input: &mut impl BufRead,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>> {
        let mut bytes = zeroize::Zeroizing::new(Vec::new());
        if input.take(self.0 + 1).read_until(b'\n', &mut bytes)? == 0 {
            return Ok(None);
        }
        ensure!(
            bytes.len() as u64 <= self.0 && bytes.ends_with(b"\n"),
            "invalid or oversized RPC frame"
        );
        Ok(Some(bytes))
    }

    pub fn write_frame(self, output: &mut impl Write, frame: &impl Serialize) -> Result<()> {
        let bytes = zeroize::Zeroizing::new(serde_json::to_vec(frame)?);
        ensure!(
            (bytes.len() as u64) < self.0,
            "provider result exceeds message limit"
        );
        output.write_all(&bytes)?;
        output.write_all(b"\n")?;
        output.flush()?;
        Ok(())
    }
}

/// Control-plane policy. Per-provider entries replace the global bound.
pub struct MessageLimits {
    global: MessageLimit,
    providers: BTreeMap<String, MessageLimit>,
}

impl MessageLimits {
    pub fn from_config(global: Option<&str>, providers: Option<&str>) -> Result<Self> {
        let entries: BTreeMap<String, u64> = providers
            .map(|value| {
                serde_json::from_str(value)
                    .map_err(|_| anyhow::anyhow!("invalid RPC provider limits"))
            })
            .transpose()?
            .unwrap_or_default();
        let mut limits = BTreeMap::new();
        for (provider, value) in entries {
            ensure!(
                !provider.is_empty(),
                "RPC provider limit requires a provider name"
            );
            limits.insert(provider, MessageLimit::new(value)?);
        }
        Ok(Self {
            global: global_limit(global)?,
            providers: limits,
        })
    }

    pub fn from_env() -> Result<Self> {
        Self::from_config(
            optional_env(MAX_MESSAGE_BYTES_ENV)?.as_deref(),
            optional_env(PROVIDER_LIMITS_ENV)?.as_deref(),
        )
    }

    /// Upper bound for shared ingress before the request selects a provider.
    pub fn maximum(&self) -> MessageLimit {
        MessageLimit(
            self.providers
                .values()
                .map(|limit| limit.bytes())
                .fold(self.global.bytes(), u64::max),
        )
    }

    pub fn for_provider(&self, provider: &str) -> MessageLimit {
        self.providers.get(provider).copied().unwrap_or(self.global)
    }
}

fn optional_env(name: &str) -> Result<Option<String>> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(_) => anyhow::bail!("invalid RPC limit configuration encoding"),
    }
}

fn global_limit(value: Option<&str>) -> Result<MessageLimit> {
    let Some(value) = value else {
        return MessageLimit::new(DEFAULT_MAX_MESSAGE_BYTES);
    };
    ensure!(
        !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()),
        "invalid RPC message limit"
    );
    MessageLimit::new(value.parse().context("invalid RPC message limit")?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn policy_resolves_defaults_global_and_provider_overrides() {
        assert_eq!(
            MessageLimits::from_config(None, None)
                .unwrap()
                .for_provider("google")
                .bytes(),
            DEFAULT_MAX_MESSAGE_BYTES
        );
        let limits =
            MessageLimits::from_config(Some("1024"), Some(r#"{"google":2048,"aws":512}"#)).unwrap();
        assert_eq!(limits.for_provider("modal").bytes(), 1024);
        assert_eq!(limits.for_provider("google").bytes(), 2048);
        assert_eq!(limits.for_provider("aws").bytes(), 512);
        assert_eq!(limits.maximum().bytes(), 2048);
    }

    #[test]
    fn invalid_policy_fails_instead_of_using_a_default() {
        for value in [
            "",
            "0",
            "-1",
            "+1",
            "1.5",
            " 1024",
            "18446744073709551615",
            "18446744073709551616",
        ] {
            assert!(
                MessageLimits::from_config(Some(value), None).is_err(),
                "{value}"
            );
        }
        for value in [
            "[]",
            "null",
            "{",
            r#"{"google":0}"#,
            r#"{"google":-1}"#,
            r#"{"google":"1024"}"#,
        ] {
            assert!(
                MessageLimits::from_config(None, Some(value)).is_err(),
                "{value}"
            );
        }
    }

    #[test]
    fn frame_bounds_include_the_newline_and_reject_truncation() {
        let limit = MessageLimit::new(4).unwrap();
        let mut output = Vec::new();
        limit.write_frame(&mut output, &0).unwrap();
        assert_eq!(output, b"0\n");
        assert_eq!(
            &**limit
                .read_frame(&mut Cursor::new(b"123\n"))
                .unwrap()
                .unwrap(),
            b"123\n"
        );
        for bytes in [b"1234\n".as_slice(), b"1234".as_slice()] {
            assert!(limit.read_frame(&mut Cursor::new(bytes)).is_err());
        }
        assert!(limit.write_frame(&mut Vec::new(), &1000).is_err());
        assert!(limit.read_frame(&mut Cursor::new(b"")).unwrap().is_none());
    }
}
