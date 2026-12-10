//! The IR interpreter: it executes a lowered program (`jobo-ir`) on the
//! runtime (`jobo-runtime`), as the behavior side of its interface
//! (design §4.4, §5.2).

mod eval;
mod run;

pub use eval::call;
pub use run::Interp;
