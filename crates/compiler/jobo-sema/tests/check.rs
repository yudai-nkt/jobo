//! The entry point: syntax first, then the semantic passes.

mod common;
use common::check;

#[test]
fn syntax_errors_stop_the_analysis() {
    let a = check("const A = ;");
    assert_eq!(a.syntax.len(), 1);
    assert!(a.semantic.is_empty());
    assert!(!a.is_accepted());
    let lines = a.lines("const A = ;");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].code, "unexpected_token");
}

#[test]
fn an_empty_module_is_accepted() {
    let a = check("");
    assert!(a.is_accepted());
    assert!(a.lines("").is_empty());
}
