//! The intermediate representation that the compiler lowers a checked
//! entry module to, and that an interpreter (or a later back end)
//! executes on the runtime (design §4.4). Only data: values, expression
//! trees, and for each behavior a control-flow graph whose blocks end in
//! waits, branches or the behavior's end.

pub mod arith;
mod cfg;
mod expr;
mod value;

pub use cfg::{Behavior, Block, Outcome, Stmt, Subject, Term, Timeout, WaitArm};
pub use expr::{Arm, BinOp, CoerceKind, Expr, Function, HostRead, Pattern, UnOp};
pub use value::{BehaviorValue, OutputItem, Value};

/// A lowered entry module.
#[derive(Debug, Clone, Default)]
pub struct Program {
    pub functions: Vec<Function>,
    pub behaviors: Vec<Behavior>,
    /// The function that is the program's keymap: from an input source
    /// to a behavior (Rules 8.1, 10.12).
    pub keymap: u32,
    /// Each indicator's binding, by indicator index (Rule 4.25), as a
    /// function without parameters (it may have locals).
    pub bindings: Vec<Function>,
    pub keys: u16,
    pub encoders: u16,
    pub indicators: u16,
}
