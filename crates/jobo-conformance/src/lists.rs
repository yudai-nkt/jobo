//! The suite's list files: `pending.toml` and `implemented.toml`.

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

/// The rules implemented so far, mirroring `docs/implementation/order.md`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implemented {
    #[serde(default)]
    pub rules: Vec<SpecNum>,
}

/// Reads the two list files of the suite in `dir`; each is required.
pub fn load_lists(dir: &Path) -> Result<(Pending, Implemented), Error> {
    Ok((
        load(&dir.join("pending.toml"))?,
        load(&dir.join("implemented.toml"))?,
    ))
}

fn load<T: DeserializeOwned>(path: &Path) -> Result<T, Error> {
    let text =
        fs::read_to_string(path).map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    toml::from_str(&text).map_err(|e| Error::new(format!("{}: {e}", path.display())))
}
