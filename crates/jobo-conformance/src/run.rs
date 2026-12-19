//! Running the cases: selection by implemented rules (design §6.2) and
//! comparison of the checker's outcome with each case's expectations.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::case::error_markers;
use crate::examples::{ExampleBlock, example_blocks};
use crate::lists::{Implemented, load_lists};
use crate::{Case, Error, Kind, SpecNum, Verdict, load_cases};

/// What the implementation says about one program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckOutcome {
    pub verdict: Verdict,
    /// The lines of the diagnostics, in the order they were reported.
    pub error_lines: Vec<u32>,
    /// The names of the warnings reported.
    pub warnings: Vec<String>,
    /// What to show when a case fails: the diagnostics, briefly.
    pub notes: Vec<String>,
}

/// What running a dynamic case's program over one run's scenario gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicOutcome {
    Passed,
    /// The first difference, described.
    Mismatch(String),
    /// The program was rejected: its diagnostics, briefly.
    Rejected(Vec<String>),
    /// The scenario's lines did not read or resolve.
    BadScenario(String),
    /// The program is accepted but has no `main`, so nothing runs.
    NoMain,
    /// The checker runs no programs (the trait's default).
    Unsupported,
    /// The interpreter met ill-formed IR: what was wrong.
    Fault(String),
}

/// What running a test-block case gave. A case's program holds one
/// test block, and the outcome is that block's, unless the program
/// cannot give one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestBlockOutcome {
    /// The test block passed.
    Passed,
    /// The test block failed: why, briefly.
    Failed(String),
    /// The program was rejected: its diagnostics, briefly.
    Rejected(Vec<String>),
    /// The program holds no test block, or several, so the case is
    /// malformed: how many it holds.
    NotOneBlock(usize),
    /// The checker runs no test blocks (the trait's default).
    Unsupported,
}

/// The implementation under test.
pub trait Checker {
    fn check_program(&self, program: &str) -> CheckOutcome;
    /// TV 11.1: every block must be accepted by the grammar.
    fn check_examples(&self, blocks: &[ExampleBlock]) -> CheckOutcome;
    /// Runs `program` over `scenario`, a timeline (Rule 11.21), and
    /// compares its outputs with the timeline's expectations.
    fn run_dynamic(&self, program: &str, scenario: &str) -> DynamicOutcome {
        let _ = (program, scenario);
        DynamicOutcome::Unsupported
    }
    /// Runs the one test block of `program` (Rule 6.12).
    fn run_test_block(&self, program: &str) -> TestBlockOutcome {
        let _ = program;
        TestBlockOutcome::Unsupported
    }
}

/// One run's rows as a timeline (Rule 11.21): one `at` per time, holding
/// the rows' inputs, then their outputs in one `expect`. `t` in
/// milliseconds (fractions allowed) is written back exactly; a row with
/// neither input nor outputs states that nothing happens then, and is left
/// out. The rows' forms (`step(E0, cw)`, `kb{LShift, A}`) become nodes
/// (`step E0 cw`, `kb LShift A`).
pub fn scenario_of(run: &crate::Run) -> Result<String, Error> {
    let mut ats: Vec<(u64, Vec<String>, Vec<String>)> = Vec::new();
    for row in &run.rows {
        if row.input.is_none() && row.outputs.is_empty() {
            continue;
        }
        let t = if row.t == "start" { 0 } else { micros(&row.t)? };
        if ats.last().is_none_or(|a| a.0 != t) {
            ats.push((t, Vec::new(), Vec::new()));
        }
        let Some(at) = ats.last_mut() else { continue };
        at.1.extend(row.input.iter().map(|i| node(i)));
        at.2.extend(row.outputs.iter().map(|o| node(o)));
    }
    let mut out = String::new();
    for (t, inputs, outputs) in ats {
        let mut children = inputs;
        if !outputs.is_empty() {
            children.push(format!("expect {{ {} }}", outputs.join("; ")));
        }
        out.push_str(&format!("at {} {{ {} }}\n", ms(t), children.join("; ")));
    }
    Ok(out)
}

/// A row's input or output as a node: `step(E0, cw)` is `step E0 cw`,
/// `kb{LShift, A}` is `kb LShift A`, and `kb{}` is `kb`.
fn node(text: &str) -> String {
    text.split(|c: char| "{}(),".contains(c) || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Microseconds as a timeline's time: milliseconds, with up to three
/// decimals (`60.5`, `0.001`, `200`).
fn ms(us: u64) -> String {
    let (whole, frac) = (us / 1_000, us % 1_000);
    if frac == 0 {
        return whole.to_string();
    }
    let frac = format!("{frac:03}");
    format!("{whole}.{}", frac.trim_end_matches('0'))
}

/// Milliseconds, as a decimal with up to three fraction digits, in µs.
fn micros(t: &str) -> Result<u64, Error> {
    let bad = || {
        Error::new(format!(
            "a row's time `{t}` is not milliseconds with up to three decimals"
        ))
    };
    let (whole, frac) = t.split_once('.').unwrap_or((t, ""));
    if frac.len() > 3 || whole.is_empty() {
        return Err(bad());
    }
    let whole: u64 = whole.parse().map_err(|_| bad())?;
    let frac: u64 = if frac.is_empty() {
        0
    } else {
        format!("{frac:0<3}").parse().map_err(|_| bad())?
    };
    Ok(whole * 1_000 + frac)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseResult {
    Passed,
    Failed(String),
    Skipped(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    pub results: Vec<(SpecNum, CaseResult)>,
}

impl Report {
    pub fn failed(&self) -> usize {
        self.results
            .iter()
            .filter(|(_, r)| matches!(r, CaseResult::Failed(_)))
            .count()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (id, r) in &self.results {
            match r {
                CaseResult::Failed(m) => writeln!(f, "TV {id}: FAILED — {m}")?,
                CaseResult::Skipped(m) => writeln!(f, "TV {id}: skipped — {m}")?,
                CaseResult::Passed => {}
            }
        }
        let mut per: BTreeMap<u8, [usize; 3]> = BTreeMap::new();
        for (id, r) in &self.results {
            let c = per.entry(id.chapter).or_default();
            match r {
                CaseResult::Passed => c[0] += 1,
                CaseResult::Failed(_) => c[1] += 1,
                CaseResult::Skipped(_) => c[2] += 1,
            }
        }
        writeln!(
            f,
            "{:<8}{:>7}{:>7}{:>8}",
            "chapter", "passed", "failed", "skipped"
        )?;
        let mut total = [0; 3];
        for (ch, c) in &per {
            writeln!(
                f,
                "{:<8}{:>7}{:>7}{:>8}",
                format!("ch{ch:02}"),
                c[0],
                c[1],
                c[2]
            )?;
            for k in 0..3 {
                total[k] += c[k];
            }
        }
        writeln!(
            f,
            "{:<8}{:>7}{:>7}{:>8}",
            "total", total[0], total[1], total[2]
        )
    }
}

/// Runs every case of the suite under `root` (the repository root).
pub fn run_suite(root: &Path, checker: &dyn Checker) -> Result<Report, Error> {
    let dir = root.join("conformance");
    let (_, _, implemented) = load_lists(&dir)?;
    let mut report = Report::default();
    for (_, case) in load_cases(&dir)? {
        let result = run_case(&case, &implemented, checker, root)?;
        report.results.push((case.id, result));
    }
    report.results.sort_by_key(|(id, _)| *id);
    Ok(report)
}

fn run_case(
    case: &Case,
    implemented: &Implemented,
    checker: &dyn Checker,
    root: &Path,
) -> Result<CaseResult, Error> {
    let missing: Vec<String> = case
        .follows_from
        .iter()
        .chain(&case.needs)
        .filter(|r| !implemented.rules.contains(r))
        .map(|r| r.to_string())
        .collect();
    if !missing.is_empty() {
        return Ok(CaseResult::Skipped(format!(
            "needs rules not implemented yet: {}",
            missing.join(", ")
        )));
    }
    if let Some(component) = &case.waits_for {
        return Ok(CaseResult::Skipped(format!(
            "waits for the {component}, which milestone 1 leaves out"
        )));
    }
    let expect = match (case.kind, &case.static_expect) {
        (Kind::Dynamic, _) => return run_dynamic(case, checker),
        (Kind::TestBlock, _) => return Ok(run_test_block(case, checker)),
        (Kind::Static, Some(e)) => e,
        (Kind::Static, None) => unreachable!("validated when loaded"),
    };
    if expect.findings.is_some() {
        return Ok(CaseResult::Skipped(
            "finding counts are checked from plan 3".into(),
        ));
    }
    let outcome = match (&case.program, &case.spec_examples) {
        (Some(program), _) => checker.check_program(program),
        (None, Some(examples)) => {
            let blocks: Vec<ExampleBlock> = example_blocks(&root.join("docs/spec"))?
                .into_iter()
                .filter(|b| {
                    !b.vector
                        .is_some_and(|v| examples.exclude.iter().any(|e| e.id == v))
                })
                .collect();
            checker.check_examples(&blocks)
        }
        (None, None) => unreachable!("validated when loaded"),
    };
    let marked = case
        .program
        .as_deref()
        .map(error_markers)
        .unwrap_or_default();
    Ok(compare(expect, &marked, &outcome))
}

/// Runs a test-block case's one test block, and compares whether it
/// passes with the case.
fn run_test_block(case: &Case, checker: &dyn Checker) -> CaseResult {
    let program = case.program.as_deref().unwrap_or("");
    let expected = case.test_block.as_ref().is_some_and(|t| t.passes);
    let (passed, why) = match checker.run_test_block(program) {
        TestBlockOutcome::Passed => (true, String::new()),
        TestBlockOutcome::Failed(why) => (false, why),
        TestBlockOutcome::Rejected(notes) => {
            return CaseResult::Failed(format!(
                "the program is rejected\n    {}",
                notes.join("\n    ")
            ));
        }
        TestBlockOutcome::NotOneBlock(n) => {
            return CaseResult::Failed(format!("the program has {n} test blocks; a case has one"));
        }
        TestBlockOutcome::Unsupported => {
            return CaseResult::Skipped("this checker runs no test blocks".into());
        }
    };
    match (expected, passed) {
        (true, true) | (false, false) => CaseResult::Passed,
        (true, false) => CaseResult::Failed(format!("the test should pass, but: {why}")),
        (false, true) => CaseResult::Failed("the test should fail, but it passes".into()),
    }
}

/// Runs each run of a dynamic case; all must pass.
fn run_dynamic(case: &Case, checker: &dyn Checker) -> Result<CaseResult, Error> {
    let program = case.program.as_deref().unwrap_or("");
    let runs = case.runs.as_deref().unwrap_or(&[]);
    for (i, run) in runs.iter().enumerate() {
        let which = if runs.len() > 1 {
            format!("run {}: ", i + 1)
        } else {
            String::new()
        };
        match checker.run_dynamic(program, &scenario_of(run)?) {
            DynamicOutcome::Passed => {}
            DynamicOutcome::Mismatch(m) => return Ok(CaseResult::Failed(format!("{which}{m}"))),
            DynamicOutcome::Rejected(notes) => {
                return Ok(CaseResult::Failed(format!(
                    "{which}the program is rejected\n    {}",
                    notes.join("\n    ")
                )));
            }
            DynamicOutcome::BadScenario(m) => {
                return Ok(CaseResult::Failed(format!(
                    "{which}its rows do not read: {m}"
                )));
            }
            DynamicOutcome::Unsupported => {
                return Ok(CaseResult::Skipped("this checker runs no programs".into()));
            }
            DynamicOutcome::Fault(f) => {
                return Ok(CaseResult::Failed(format!(
                    "{which}the interpreter met ill-formed IR: {f}"
                )));
            }
            DynamicOutcome::NoMain => {
                return Ok(CaseResult::Failed(format!(
                    "{which}the program has no `main`"
                )));
            }
        }
    }
    Ok(CaseResult::Passed)
}

/// Compares an outcome with a case: the verdict, the warnings, and for an
/// error the lines marked `//~ error`: the first diagnostic is on the
/// first marked line, and every marked line has a diagnostic.
fn compare(expect: &crate::StaticExpect, marked: &[u32], got: &CheckOutcome) -> CaseResult {
    let describe = |verdict: Verdict, lines: &[u32]| match verdict {
        Verdict::Error if !lines.is_empty() => format!("errors on lines {lines:?}"),
        v => format!("{v:?}").to_lowercase(),
    };
    let expected = describe(expect.verdict, marked);
    let actual = describe(got.verdict, &got.error_lines);
    let notes = if got.notes.is_empty() {
        String::new()
    } else {
        format!("\n    {}", got.notes.join("\n    "))
    };
    if got.verdict != expect.verdict {
        return CaseResult::Failed(format!("expected {expected}, got {actual}{notes}"));
    }
    let lines_match = marked.first() == got.error_lines.first()
        && marked.iter().all(|l| got.error_lines.contains(l));
    if !marked.is_empty() && !lines_match {
        return CaseResult::Failed(format!("expected {expected}, got {actual}{notes}"));
    }
    let mut want = expect.warnings.clone();
    let mut have = got.warnings.clone();
    want.sort();
    have.sort();
    if want != have {
        return CaseResult::Failed(format!("expected warnings {want:?}, got {have:?}{notes}"));
    }
    CaseResult::Passed
}
