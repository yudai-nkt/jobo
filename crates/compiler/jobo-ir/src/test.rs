//! Test blocks (Rule 6.12), lowered. They are never part of a firmware
//! (Rule 10.15), so they may hold names.

use crate::{Program, Scenario, Symbols};

/// A module's tests: the program with the tests' functions and keymaps
/// added, its symbols, and each test block in source order.
#[derive(Debug, Clone)]
pub struct Tests {
    pub program: Program,
    pub symbols: Symbols,
    pub tests: Vec<Test>,
}

/// One test block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    pub name: String,
    pub kind: TestKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestKind {
    /// Its assertions, in order.
    Assertions(Vec<Assertion>),
    /// A scenario: the keymap and deferral capacity it runs with, in
    /// place of `main`'s, and its lines.
    Scenario {
        keymap: u32,
        deferral_capacity: u32,
        scenario: Scenario,
    },
}

/// An assertion: a function without parameters that returns `Bool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Assertion {
    pub function: u32,
    /// The byte offset of its expression in the module, for messages.
    pub at: u32,
}
