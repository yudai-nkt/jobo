//! Helpers shared by the parser tests.
#![allow(dead_code)]
// Tests may format; the rule (clippy.toml) is for the library.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

pub mod sexpr;
// Each test binary uses some of these.
#[allow(unused_imports)]
pub use sexpr::{sexpr_expr, sexpr_pattern, sexpr_type};

use jobo_syntax::{Code, Diagnostic, LineIndex, parse_expr, parse_module};

fn codes_of(d: Vec<Diagnostic>) -> Vec<Code> {
    d.into_iter().map(|d| d.kind.code()).collect()
}

fn first_of(src: &str, d: Vec<Diagnostic>) -> (Code, u32) {
    let first = d
        .first()
        .unwrap_or_else(|| panic!("no diagnostic for {src:?}"));
    (
        first.kind.code(),
        LineIndex::new(src).line_col(first.span.start).0,
    )
}

/// The codes of every diagnostic of `src` read as a module, in order.
pub fn codes(src: &str) -> Vec<Code> {
    codes_of(parse_module(src).diagnostics)
}

/// The first diagnostic's code and line, `src` read as a module.
pub fn first_error(src: &str) -> (Code, u32) {
    first_of(src, parse_module(src).diagnostics)
}

/// Panics, showing the diagnostics, unless `src` parses as a module
/// without any.
pub fn accepts(src: &str) {
    let d = parse_module(src).diagnostics;
    assert!(d.is_empty(), "{src:?}: {:#?}", messages(src, &d));
}

pub fn expr_codes(src: &str) -> Vec<Code> {
    codes_of(parse_expr(src).diagnostics)
}

pub fn expr_first_error(src: &str) -> (Code, u32) {
    first_of(src, parse_expr(src).diagnostics)
}

pub fn expr_accepts(src: &str) {
    let d = parse_expr(src).diagnostics;
    assert!(d.is_empty(), "{src:?}: {:#?}", messages(src, &d));
}

/// The S-expression of an expression.
pub fn expr(src: &str) -> String {
    let p = parse_expr(src);
    assert!(
        p.diagnostics.is_empty(),
        "{src:?}: {:#?}",
        messages(src, &p.diagnostics)
    );
    sexpr_expr(&p.tree)
}

/// Each diagnostic as `code: message`.
pub fn messages(src: &str, d: &[Diagnostic]) -> Vec<String> {
    d.iter()
        .map(|d| format!("{}: {}", d.code(), d.render(src)))
        .collect()
}
