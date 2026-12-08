//! Numbers of rules and test vectors, and the kinds of test vector.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Error;

/// The number of a rule or a test vector, such as `5.10`: chapter and
/// number within the chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpecNum {
    pub chapter: u8,
    pub number: u8,
}

impl fmt::Display for SpecNum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.chapter, self.number)
    }
}

impl FromStr for SpecNum {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        let bad = || Error::new(format!("not a rule or vector number: {s:?}"));
        let (chapter, number) = s.split_once('.').ok_or_else(bad)?;
        Ok(SpecNum {
            chapter: chapter.parse().map_err(|_| bad())?,
            number: number.parse().map_err(|_| bad())?,
        })
    }
}

impl Serialize for SpecNum {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for SpecNum {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// The kind of a test vector, as its heading states it (ch. 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "static")]
    Static,
    #[serde(rename = "dynamic")]
    Dynamic,
    #[serde(rename = "test-block")]
    TestBlock,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_num_round_trips() {
        assert_eq!("5.10".parse::<SpecNum>().unwrap().to_string(), "5.10");
    }

    #[test]
    fn spec_num_orders_numerically() {
        let a: SpecNum = "5.9".parse().unwrap();
        let b: SpecNum = "5.10".parse().unwrap();
        assert!(a < b);
    }

    #[test]
    fn spec_num_rejects_garbage() {
        assert!("5".parse::<SpecNum>().is_err());
        assert!("a.b".parse::<SpecNum>().is_err());
    }
}
