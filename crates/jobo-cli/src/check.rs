//! `jobo check`, and the checker the conformance runner uses.
//!
//! Until semantic analysis exists (plan 3), checking a program is parsing
//! it: a program is accepted when it has no syntax error.

use std::process::ExitCode;

use jobo_conformance::Verdict;
use jobo_conformance::examples::ExampleBlock;
use jobo_conformance::run::{CheckOutcome, Checker};
use jobo_syntax::{Diagnostic, LineIndex, parse_bytes, parse_fragment, parse_module};

/// The 1-based line and column of a byte offset, also in a file that is
/// not UTF-8 (where the column counts bytes after the last valid text).
fn position(bytes: &[u8], offset: u32) -> (u32, u32) {
    let offset = (offset as usize).min(bytes.len());
    match std::str::from_utf8(bytes) {
        Ok(src) => LineIndex::new(src).line_col(offset as u32),
        Err(_) => {
            let before = &bytes[..offset];
            let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
            let col = offset
                - before
                    .iter()
                    .rposition(|&b| b == b'\n')
                    .map_or(0, |i| i + 1)
                + 1;
            (line as u32, col as u32)
        }
    }
}

fn render(bytes: &[u8], d: &Diagnostic) -> String {
    let (line, col) = position(bytes, d.span.start);
    format!("{line}:{col}: error[{}]: {}", d.code, d.message)
}

/// `jobo check <file>`: exit 0 when accepted, 1 on any error, 2 when the
/// file cannot be read.
pub fn check_file(file: &str) -> Result<ExitCode, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let diagnostics = parse_bytes(&bytes).diagnostics;
    for d in &diagnostics {
        println!("{file}:{}", render(&bytes, d));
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
        let bytes = program.as_bytes();
        CheckOutcome {
            verdict: if diagnostics.is_empty() {
                Verdict::Accepted
            } else {
                Verdict::Error
            },
            first_error_line: diagnostics.first().map(|d| position(bytes, d.span.start).0),
            warnings: vec![],
            notes: diagnostics
                .iter()
                .take(3)
                .map(|d| render(bytes, d))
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
                    let (line, col) = position(b.text.as_bytes(), d.span.start);
                    format!(
                        "line {}:{col}: error[{}]: {}",
                        b.line + line as usize - 1,
                        d.code,
                        d.message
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
            first_error_line: None,
            warnings: vec![],
            notes,
        }
    }
}
