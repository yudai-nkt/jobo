//! The interpreter: it executes a program's bytecode (`jobo-bytecode`)
//! on the runtime (`jobo-runtime`), as the behavior side of its
//! interface (milestone 4 design, §4.3, §5.2). Until plan 2c's Task 5,
//! behaviors still run on the IR (`run`, `eval`).

mod eval;
mod fault;
// Behaviors on bytecode (Task 5) use what is unused until then.
#[allow(dead_code)]
mod machine;
mod run;
#[allow(dead_code)]
mod storage;

pub use fault::Fault;
pub use machine::call;
pub use run::Interp;
pub use storage::{ActSlot, Sizes, Storage};
