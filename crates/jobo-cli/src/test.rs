//! `jobo test`: runs a module's test and scenario blocks (Rules 6.12, 6.13).

use std::process::ExitCode;

use jobo_ir::{Test, Tests};
use jobo_scenario::{TestResult, run_test};
use jobo_syntax::LineIndex;

use crate::check::{StdDir, report};
use crate::run::fault;
use crate::timeline::{ms, output_text};

/// `jobo test <file>`: checks the file, then runs each test and scenario
/// block, one line each, then a summary. Exit 0 when every test passes; 1 for a
/// failure or a rejected program; 2 when the file cannot be read.
pub fn test_file(file: &str, std_dir: &StdDir) -> Result<ExitCode, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let analysis = jobo_sema::check_bytes(&bytes, std_dir);
    if !analysis.is_accepted() {
        let report = report(file, &bytes, &analysis);
        for line in &report.lines {
            eprintln!("{line}");
        }
        eprintln!("{}", report.summary);
        return Ok(ExitCode::from(1));
    }
    // An accepted module's warnings, as `jobo check` shows them.
    for line in &report(file, &bytes, &analysis).lines {
        eprintln!("{line}");
    }
    let src = String::from_utf8_lossy(&bytes);
    let (mut passed, mut failed) = (0, 0);
    if let Some(tests) = &analysis.tests {
        for t in &tests.tests {
            let kind = match t.kind {
                jobo_ir::TestKind::Assertions(_) => "test",
                jobo_ir::TestKind::Scenario { .. } => "scenario",
            };
            match outcome(tests, t, &src) {
                Ok(()) => {
                    println!("{kind} {} ... ok", t.name);
                    passed += 1;
                }
                Err(why) => {
                    println!("{kind} {} ... FAILED: {why}", t.name);
                    failed += 1;
                }
            }
        }
    }
    println!("{passed} passed, {failed} failed");
    Ok(if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// Runs `t`: `Ok` when it passes, else why not. `src` is the module's
/// text, for the line of a false assertion.
pub fn outcome(tests: &Tests, t: &Test, src: &str) -> Result<(), String> {
    match run_test(tests, t) {
        Ok(TestResult::Passed) => Ok(()),
        Ok(TestResult::AssertionFailed(n)) => {
            let at = match &t.kind {
                jobo_ir::TestKind::Assertions(list) => list.get(n).map_or(0, |a| a.at),
                jobo_ir::TestKind::Scenario { .. } => 0,
            };
            let (line, _) = LineIndex::new(src).line_col(at);
            Err(format!("assertion {} is false (line {line})", n + 1))
        }
        Ok(TestResult::Mismatch(m)) => {
            let show = |x: &Option<(u64, jobo_ir::Expected)>| match x {
                Some((at, e)) => format!("{} at {}", output_text(&tests.symbols, e), ms(*at)),
                None => "nothing".into(),
            };
            // The `at` node the mismatch belongs to.
            let at = match &t.kind {
                jobo_ir::TestKind::Scenario { scenario, .. } => {
                    scenario.lines.get(m.line).map_or(0, |l| l.at)
                }
                jobo_ir::TestKind::Assertions(_) => 0,
            };
            Err(format!(
                "at {}: expected {}, got {}",
                ms(at),
                show(&m.expected),
                show(&m.got)
            ))
        }
        Err(f) => Err(format!(
            "internal error: the interpreter met ill-formed IR ({})",
            fault(f)
        )),
    }
}
