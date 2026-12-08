//! The code blocks of the specification that TV 11.1 reads.

use std::path::Path;

use crate::{Error, SpecNum};

/// One code block of chapters 3–11, or one module of a block that holds
/// several files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleBlock {
    /// The chapter file, such as `07-types-and-static-analysis.md`.
    pub file: String,
    /// The line of the block's first line of code in that file.
    pub line: usize,
    /// The test vector the block belongs to, if it is in one's section.
    pub vector: Option<SpecNum>,
    pub text: String,
}

/// The code blocks TV 11.1 reads (filled in by Task 7 of plan 2).
pub fn example_blocks(_spec_dir: &Path) -> Result<Vec<ExampleBlock>, Error> {
    Err(Error::new(
        "reading the specification's examples is not implemented yet",
    ))
}
