//! The host side of a run: scenarios (`jobo run`, `jobo check`, the
//! conformance suite) and test blocks (`jobo test`) drive the runtime
//! and the interpreter, and their outputs are compared with what is
//! expected (milestone 4 design, §4.3, §5.8). None of this runs on a
//! keyboard, so it stays out of `jobo-interp`.

mod call;
mod scenario;
mod test;

pub use call::call;
pub use jobo_interp::Fault;
pub use scenario::{AfterReset, Mismatch, compare, observed, run_scenario, run_with, state_words};
pub use test::{TestResult, run_test};
