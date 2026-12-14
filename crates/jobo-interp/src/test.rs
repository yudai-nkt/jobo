//! Running a test block (Rule 6.12): its assertions, or its scenario.

use jobo_ir::{Test, TestKind, Tests, Value};

use crate::eval::call;
use crate::fault::Fault;
use crate::scenario::{AfterReset, Mismatch, compare, run_with};

/// What running a test gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestResult {
    Passed,
    /// The assertion at this index, from 0, was false.
    AssertionFailed(usize),
    /// The scenario's outputs differ from those expected.
    Mismatch(Mismatch),
}

/// Runs `t`, one of `tests`. An assertion is evaluated now, at run time
/// (Rule 7.10). A scenario runs with its keymap and deferral capacity in
/// place of `main`'s, and stops at the end of the run (Rule 6.12). It
/// fails if the IR turned out ill-formed.
pub fn run_test(tests: &Tests, t: &Test) -> Result<TestResult, Fault> {
    match &t.kind {
        TestKind::Assertions(list) => {
            for (n, a) in list.iter().enumerate() {
                match call(&tests.program, a.function, Vec::new())? {
                    Value::Bool(true) => {}
                    Value::Bool(false) => return Ok(TestResult::AssertionFailed(n)),
                    _ => return Err(Fault::Operand),
                }
            }
            Ok(TestResult::Passed)
        }
        TestKind::Scenario {
            keymap,
            deferral_capacity,
            scenario,
        } => {
            let mut program = tests.program.clone();
            program.keymap = *keymap;
            program.deferral_capacity = *deferral_capacity;
            let got = run_with(&program, scenario, AfterReset::Stop)?;
            Ok(match compare(scenario, &got) {
                None => TestResult::Passed,
                Some(m) => TestResult::Mismatch(m),
            })
        }
    }
}
