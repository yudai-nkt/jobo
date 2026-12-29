//! Behaviors as control-flow graphs of basic blocks. A frame is resumed
//! from its block, its position and its locals.

use crate::expr::{Expr, Pattern};

#[derive(Debug, Clone, PartialEq)]
pub struct Behavior {
    /// Parameters are slots `0..params`.
    pub params: u32,
    pub locals: u32,
    /// Each slot's type, parameters first; as long as `locals`.
    pub local_types: Vec<crate::types::TypeId>,
    pub blocks: Vec<Block>,
    pub entry: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub term: Term,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let(u32, Expr),
    Assign(u32, Expr),
    Claim(Expr),
    End(Expr),
    /// Taps an output item or key intent (Rules 3.15, 5.11).
    Tap(Expr),
    /// Takes the press being reacted to (Rule 5.5).
    Take,
    /// A plain write of a shared state variable (Rule 3.6).
    Write(u32, Expr),
    /// A scoped write of a shared state variable (Rule 6.7).
    Scoped(u32, Expr),
    /// A scoped add to a shared state variable of a set type (Rule 8.8).
    ScopedAdd(u32, Expr),
    Eval(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Term {
    Goto(u32),
    If(Expr, u32, u32),
    /// Arms in order, each with an optional guard and its block.
    Match(Expr, Vec<(Pattern, Option<Expr>, u32)>),
    /// A wait (Rule 5.3): its outcomes in order, and its timeout's
    /// duration and block; `deferring` for `match await deferring`
    /// (Rule 5.6).
    Wait {
        outcomes: Vec<WaitArm>,
        timeout: Option<Timeout>,
        deferring: bool,
    },
    Finish,
    /// `become` (`tap: false`) or `become tap` the behavior `target`
    /// evaluates to; it ends the behavior's code (Rule 5.10).
    Become {
        tap: bool,
        target: Expr,
    },
    Bootloader,
    Reset,
}

/// A wait's timeout: its duration, its branch's guard, and its block.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeout {
    pub duration: Expr,
    pub guard: Option<Expr>,
    pub block: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaitArm {
    pub outcome: Outcome,
    pub guard: Option<Expr>,
    pub block: u32,
}

/// What a wait's outcome waits for (Rule 5.3).
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Press(Subject),
    Release(Subject),
    /// A host LED, by index, turning on (`Some(true)`), off, or either.
    Led(u8, Option<bool>),
    Suspend,
    Resume,
    /// `full`, of a deferring wait (Rule 5.13).
    Full,
}

/// Whose press or release.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    /// The activation's own input source.
    SelfSource,
    /// Any other input source, matched against the pattern if given
    /// (binding it, e.g. `press(other k)`).
    Other(Option<Pattern>),
    /// A source the pattern matches.
    Source(Pattern),
    /// A source whose press the activation defers, matched against the
    /// pattern if given (`release(deferred s)`, Rule 5.3).
    Deferred(Option<Pattern>),
}
