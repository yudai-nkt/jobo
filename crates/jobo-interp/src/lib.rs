//! The interpreter: it executes a program's bytecode (`jobo-bytecode`)
//! on the runtime (`jobo-runtime`), as the behavior side of its
//! interface (milestone 4 design, §4.3, §5.2), in storage its caller
//! gives.

mod behavior;
mod fault;
mod machine;
mod pack;
mod storage;

pub use behavior::Interp;
pub use fault::Fault;
pub use machine::call;
pub use storage::{ActSlot, Sizes, Storage};
