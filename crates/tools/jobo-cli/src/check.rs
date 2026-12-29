//! `jobo check`, and the checker the conformance runner uses.
//!
//! Checking a program is `jobo_sema::check`: parsing, then semantic
//! analysis.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use jobo_conformance::Verdict;
use jobo_conformance::examples::ExampleBlock;
use jobo_conformance::run::{CheckOutcome, Checker, DynamicOutcome, TestBlockOutcome};
use jobo_sema::{Line, Severity};
use jobo_syntax::{LineIndex, TimelineMode, parse_fragment};

/// Lines and columns of one file, built once: also for a file that is
/// not UTF-8, where the column counts bytes after the last line break.
pub enum Positions<'a> {
    Text(LineIndex),
    Bytes(&'a [u8]),
}

impl<'a> Positions<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        match std::str::from_utf8(bytes) {
            Ok(src) => Positions::Text(LineIndex::new(src)),
            Err(_) => Positions::Bytes(bytes),
        }
    }

    fn at(&self, offset: u32) -> (u32, u32) {
        match self {
            Positions::Text(index) => index.line_col(offset),
            Positions::Bytes(bytes) => {
                let before = &bytes[..(offset as usize).min(bytes.len())];
                let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
                let col = before.len()
                    - before
                        .iter()
                        .rposition(|&b| b == b'\n')
                        .map_or(0, |i| i + 1)
                    + 1;
                (line as u32, col as u32)
            }
        }
    }

    /// `line:col: severity[code]: message`.
    pub fn render(&self, l: &Line) -> String {
        let (line, col) = self.at(l.span.start);
        let severity = l.severity.as_str();
        format!("{line}:{col}: {severity}[{}]: {}", l.code, l.message)
    }
}

/// The standard library as a directory of `.jobo` files: module
/// `std.a.b` is the file `a/b.jobo` in it.
pub struct StdDir(pub PathBuf);

impl StdDir {
    /// `--std DIR`, else `$JOBO_STD`, else the repository's `std/`.
    pub fn locate(flag: Option<&Path>) -> StdDir {
        if let Some(dir) = flag {
            return StdDir(dir.to_path_buf());
        }
        if let Some(dir) = std::env::var_os("JOBO_STD") {
            return StdDir(PathBuf::from(dir));
        }
        StdDir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../std"))
    }
}

impl jobo_sema::Loader for StdDir {
    fn load(&self, path: &[&str]) -> Option<String> {
        let [first, rest @ ..] = path else {
            return None;
        };
        if *first != "std" || rest.is_empty() {
            return None;
        }
        let mut file = self.0.clone();
        for part in rest {
            file.push(part);
        }
        file.set_extension("jobo");
        std::fs::read_to_string(file).ok()
    }
}

/// What `jobo check` reports about a file: a line per diagnostic, then
/// a summary of the count.
pub struct Report {
    pub lines: Vec<String>,
    pub summary: String,
    pub accepted: bool,
}

/// The report of `analysis` for `file`, whose bytes are `bytes`.
pub fn report(file: &str, bytes: &[u8], analysis: &jobo_sema::Analysis) -> Report {
    let positions = Positions::new(bytes);
    // A file that is not UTF-8 has one diagnostic, which quotes nothing.
    let text = String::from_utf8_lossy(bytes);
    let diagnostics = analysis.lines(&text);
    let count = |severity| {
        diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    };
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let summary = match (errors, warnings) {
        (0, 0) => "accepted".to_string(),
        (0, w) => format!("accepted, {}", plural(w, "warning")),
        (e, _) => plural(e, "error"),
    };
    Report {
        lines: diagnostics
            .iter()
            .map(|d| format!("{file}:{}", positions.render(d)))
            .collect(),
        summary,
        accepted: errors == 0,
    }
}

/// `jobo check <file>`: exit 0 when accepted (perhaps with warnings), 1
/// on any error, 2 when the file cannot be read.
pub fn check_file(file: &str, std_dir: &StdDir) -> Result<ExitCode, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let analysis = jobo_sema::check_bytes(&bytes, std_dir);
    let report = report(file, &bytes, &analysis);
    // Diagnostics go to stderr; the summary goes with them when the
    // check fails, and to stdout when it passes (#50).
    for line in &report.lines {
        eprintln!("{line}");
    }
    if report.accepted {
        println!("{}", report.summary);
        Ok(ExitCode::SUCCESS)
    } else {
        eprintln!("{}", report.summary);
        Ok(ExitCode::from(1))
    }
}

/// The checker of this stage: the parser and semantic analysis, with the
/// standard library from a directory.
pub struct FrontEndChecker(pub StdDir);

impl Checker for FrontEndChecker {
    fn check_program(&self, program: &str) -> CheckOutcome {
        let diagnostics = jobo_sema::check(program, &self.0).lines(program);
        let positions = Positions::new(program.as_bytes());
        let of = |severity| diagnostics.iter().filter(move |d| d.severity == severity);
        let error_lines: Vec<u32> = of(Severity::Error)
            .map(|d| positions.at(d.span.start).0)
            .collect();
        let warnings: Vec<String> = of(Severity::Warning).map(|d| d.code.into()).collect();
        CheckOutcome {
            verdict: if !error_lines.is_empty() {
                Verdict::Error
            } else if !warnings.is_empty() {
                Verdict::Warning
            } else {
                Verdict::Accepted
            },
            error_lines,
            warnings,
            notes: diagnostics
                .iter()
                .take(3)
                .map(|d| positions.render(d))
                .collect(),
        }
    }

    /// Runs the program's one test block (Rule 6.12).
    fn run_test_block(&self, program: &str) -> TestBlockOutcome {
        let analysis = jobo_sema::check(program, &self.0);
        if !analysis.is_accepted() {
            let positions = Positions::new(program.as_bytes());
            return TestBlockOutcome::Rejected(
                analysis
                    .lines(program)
                    .iter()
                    .map(|l| positions.render(l))
                    .collect(),
            );
        }
        let Some(tests) = &analysis.tests else {
            return TestBlockOutcome::NotOneBlock(0);
        };
        let [t] = &tests.tests[..] else {
            return TestBlockOutcome::NotOneBlock(tests.tests.len());
        };
        match crate::test::outcome(tests, t, program) {
            Ok(()) => TestBlockOutcome::Passed,
            Err(why) => TestBlockOutcome::Failed(why),
        }
    }

    /// Runs a vector's timeline. It is read as a scenario's timeline
    /// (`jobo_sema::scenario`), so vector notation in it is a syntax
    /// error, reported as `BadScenario`.
    fn run_dynamic(&self, program: &str, timeline: &str) -> DynamicOutcome {
        let analysis = jobo_sema::check(program, &self.0);
        if !analysis.is_accepted() {
            let positions = Positions::new(program.as_bytes());
            return DynamicOutcome::Rejected(
                analysis
                    .lines(program)
                    .iter()
                    .map(|l| positions.render(l))
                    .collect(),
            );
        }
        // An accepted program has an IR unless it has no `main`.
        let (Some(ir), Some(symbols)) = (analysis.ir, analysis.symbols) else {
            return DynamicOutcome::NoMain;
        };
        let s = match jobo_sema::scenario(&symbols, timeline) {
            Ok(s) => s,
            Err(errors) => {
                let messages: Vec<String> = errors
                    .iter()
                    .map(|e| format!("[{}] {}", e.code, e.message))
                    .collect();
                return DynamicOutcome::BadScenario(messages.join("; "));
            }
        };
        let got = match jobo_scenario::run_scenario(&ir, &s) {
            Ok(got) => got,
            Err(f) => return DynamicOutcome::Fault(crate::run::fault(f).into()),
        };
        match jobo_scenario::compare(&s, &got) {
            None => burst_fits(&ir, &got),
            Some(m) => {
                let show = |x: &Option<(u64, jobo_ir::Expected)>| match x {
                    Some((t, e)) => format!(
                        "{} at {}",
                        crate::timeline::output_text(&symbols, e),
                        crate::timeline::ms(*t)
                    ),
                    None => "nothing".into(),
                };
                DynamicOutcome::Mismatch(format!(
                    "at {}: expected {}, got {}",
                    crate::timeline::ms(s.lines.get(m.line).map_or(0, |l| l.at)),
                    show(&m.expected),
                    show(&m.got)
                ))
            }
        }
    }

    /// TV 11.1: each block is read as a fragment (`parse_fragment`), or,
    /// marked `kdl`, as a timeline with the vector notation; any block
    /// that is not accepted fails the case, with a note naming it and its
    /// first diagnostic.
    fn check_examples(&self, blocks: &[ExampleBlock]) -> CheckOutcome {
        let mut notes = Vec::new();
        for b in blocks {
            let read = if b.kdl {
                let d = jobo_syntax::parse_timeline(&b.text, TimelineMode::Vector).diagnostics;
                if d.is_empty() { Ok(()) } else { Err(d) }
            } else {
                parse_fragment(&b.text).map(|_| ())
            };
            if let Err(diagnostics) = read {
                let vector = b.vector.map(|v| format!(" (TV {v})")).unwrap_or_default();
                let first = diagnostics.first().map_or(String::from("no reading"), |d| {
                    let (line, col) = Positions::new(b.text.as_bytes()).at(d.span.start);
                    format!(
                        "line {}:{col}: error[{}]: {}",
                        b.line + line as usize - 1,
                        d.code(),
                        d.render(&b.text)
                    )
                });
                notes.push(format!("docs/spec/{}:{}{vector}: {first}", b.file, b.line));
            }
        }
        CheckOutcome {
            verdict: if notes.is_empty() {
                Verdict::Accepted
            } else {
                Verdict::Error
            },
            error_lines: vec![],
            warnings: vec![],
            notes,
        }
    }
}

/// Whether the report changes `got` commits at one timestamp fit the
/// burst written into `ir`'s bytecode (Rule 7.23): a run that passes it
/// shows the compiler's bound wrong, as a run that passes the storage
/// sizes faults.
fn burst_fits(ir: &jobo_ir::Program, got: &[(u64, jobo_runtime::Output)]) -> DynamicOutcome {
    let burst = jobo_ir::to_bytecode(ir)
        .ok()
        .and_then(|b| jobo_bytecode::Bytecode::new(&b).ok()?.info())
        .map_or(u32::MAX, |i| i.burst);
    let most = jobo_scenario::largest_burst(got);
    if most > burst {
        DynamicOutcome::Mismatch(format!(
            "{most} report changes at one timestamp, more than the burst of {burst} the compiler bounds them by (Rule 7.23)"
        ))
    } else {
        DynamicOutcome::Passed
    }
}
