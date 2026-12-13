//! The conformance suite: test vectors of the specification, case files,
//! and the drift check between them.

pub mod case;
pub mod drift;
pub mod examples;
pub mod lists;
pub mod num;
pub mod run;
pub mod spec;
pub mod stdlib;
pub mod table;

pub use case::{
    Case, Excluded, SpecExamples, StaticExpect, TestBlockExpect, Verdict, error_markers,
    load_cases, program_path,
};
pub use num::{Kind, SpecNum};
pub use spec::{SpecVector, read_spec};
pub use table::{Row, Run, Table};

use std::fmt;

/// An error reading the specification or the suite, with a message that
/// names the file or vector involved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Error {
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_displays_message() {
        let e = Error {
            message: "x".into(),
        };
        assert_eq!(e.to_string(), "x");
    }
}
