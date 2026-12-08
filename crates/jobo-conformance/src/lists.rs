//! The suite's list files: `pending.toml`, `drift-allowlist.toml` and
//! `implemented.toml`.

use std::fs;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{Error, SpecNum};

/// Vectors that have no case file yet.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    #[serde(default)]
    pub vectors: Vec<SpecNum>,
}

/// Dynamic vectors whose table the drift check cannot read, each with
/// the reason.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allowlist {
    #[serde(default)]
    pub entry: Vec<AllowEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllowEntry {
    pub id: SpecNum,
    pub reason: String,
}

/// The rules implemented so far, mirroring `docs/implementation/order.md`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implemented {
    #[serde(default)]
    pub rules: Vec<SpecNum>,
}

/// Reads the three list files of the suite in `dir`; each is required.
pub fn load_lists(dir: &Path) -> Result<(Pending, Allowlist, Implemented), Error> {
    Ok((
        load(&dir.join("pending.toml"))?,
        load(&dir.join("drift-allowlist.toml"))?,
        load(&dir.join("implemented.toml"))?,
    ))
}

fn load<T: DeserializeOwned>(path: &Path) -> Result<T, Error> {
    let text =
        fs::read_to_string(path).map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    toml::from_str(&text).map_err(|e| Error::new(format!("{}: {e}", path.display())))
}
