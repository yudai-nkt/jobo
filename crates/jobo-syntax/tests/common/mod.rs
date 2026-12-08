//! Helpers shared by the parser tests.
#![allow(dead_code)]

use jobo_syntax::{Code, LineIndex, parse_expr, sexpr_expr};

fn diagnostics(src: &str) -> Vec<jobo_syntax::Diagnostic> {
    parse_expr(src).diagnostics
}

/// The codes of every diagnostic, in order.
pub fn codes(src: &str) -> Vec<Code> {
    diagnostics(src).into_iter().map(|d| d.code).collect()
}

/// The first diagnostic's code and line.
pub fn first_error(src: &str) -> (Code, u32) {
    let d = diagnostics(src);
    let first = d
        .first()
        .unwrap_or_else(|| panic!("no diagnostic for {src:?}"));
    (first.code, LineIndex::new(src).line_col(first.span.start).0)
}

/// Panics, showing the diagnostics, unless `src` parses without any.
pub fn accepts(src: &str) {
    let d = diagnostics(src);
    assert!(d.is_empty(), "{src:?}: {d:#?}");
}

/// The S-expression of an expression.
pub fn expr(src: &str) -> String {
    let p = parse_expr(src);
    assert!(p.diagnostics.is_empty(), "{src:?}: {:#?}", p.diagnostics);
    sexpr_expr(&p.tree)
}
