//! `jobo check`, and the checker the conformance runner uses.
//!
//! Until semantic analysis exists (plan 3), checking a program is parsing
//! it: a program is accepted when it has no syntax error.

use std::process::ExitCode;

use jobo_conformance::Verdict;
use jobo_conformance::examples::ExampleBlock;
use jobo_conformance::run::{CheckOutcome, Checker};
use jobo_syntax::{Diagnostic, LineIndex, parse_bytes, parse_fragment, parse_module};

/// Lines and columns of one file, built once: also for a file that is
/// not UTF-8, where the column counts bytes after the last line break.
enum Positions<'a> {
    Text(LineIndex),
    Bytes(&'a [u8]),
}

impl<'a> Positions<'a> {
    fn new(bytes: &'a [u8]) -> Self {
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

    /// `line:col: error[code]: message`; `src` is the parsed text.
    fn render(&self, d: &Diagnostic, src: &str) -> String {
        let (line, col) = self.at(d.span.start);
        format!(
            "{line}:{col}: error[{}]: {}",
            d.code().as_str(),
            d.render(src)
        )
    }
}

/// `jobo check <file>`: exit 0 when accepted, 1 on any error, 2 when the
/// file cannot be read.
pub fn check_file(file: &str) -> Result<ExitCode, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let diagnostics = parse_bytes(&bytes).diagnostics;
    let positions = Positions::new(&bytes);
    // A file that is not UTF-8 has one diagnostic, which quotes nothing.
    let text = String::from_utf8_lossy(&bytes);
    for d in &diagnostics {
        println!("{file}:{}", positions.render(d, &text));
    }
    if diagnostics.is_empty() {
        println!("accepted");
        Ok(ExitCode::SUCCESS)
    } else {
        let n = diagnostics.len();
        println!("{n} error{}", if n == 1 { "" } else { "s" });
        Ok(ExitCode::from(1))
    }
}

/// The checker of this stage: the parser.
pub struct SyntaxChecker;

impl Checker for SyntaxChecker {
    fn check_program(&self, program: &str) -> CheckOutcome {
        let diagnostics = parse_module(program).diagnostics;
        let positions = Positions::new(program.as_bytes());
        CheckOutcome {
            verdict: if diagnostics.is_empty() {
                Verdict::Accepted
            } else {
                Verdict::Error
            },
            error_lines: diagnostics
                .iter()
                .map(|d| positions.at(d.span.start).0)
                .collect(),
            warnings: vec![],
            notes: diagnostics
                .iter()
                .take(3)
                .map(|d| positions.render(d, program))
                .collect(),
        }
    }

    /// TV 11.1: each block is read as a fragment (`parse_fragment`); any
    /// block that no reading accepts fails the case, with a note naming
    /// it and its first diagnostic.
    fn check_examples(&self, blocks: &[ExampleBlock]) -> CheckOutcome {
        let mut notes = Vec::new();
        for b in blocks {
            if let Err(diagnostics) = parse_fragment(&b.text) {
                let vector = b.vector.map(|v| format!(" (TV {v})")).unwrap_or_default();
                let first = diagnostics.first().map_or(String::from("no reading"), |d| {
                    let (line, col) = Positions::new(b.text.as_bytes()).at(d.span.start);
                    format!(
                        "line {}:{col}: error[{}]: {}",
                        b.line + line as usize - 1,
                        d.code().as_str(),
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
