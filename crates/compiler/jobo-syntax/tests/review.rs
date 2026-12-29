//! Findings of the final review, each pinned by a test.
// Tests may format; the rule (clippy.toml) is for the library.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]
mod common;
use common::*;
use jobo_syntax::Code;

// Critical 1: long flat chains build trees as deep as they are long.
#[test]
fn long_left_deep_chains_are_bounded() {
    let n = 100_000;
    let shapes = [
        format!("const X = 1{};", " + 1".repeat(n)),
        format!("const X = a{};", ".b".repeat(n)),
        format!("const X = f{};", "()".repeat(n)),
        format!(
            "fn f() {{ if a {{ 1; }}{} }}",
            " else if a { 1; }".repeat(n)
        ),
    ];
    for src in &shapes {
        assert!(codes(src).contains(&Code::NestingTooDeep), "{}", &src[..30]);
    }
    accepts(&format!("const X = 1{};", " + 1".repeat(100)));
}

// Important 3: valid programs of moderate depth are accepted.
#[test]
fn moderate_depth_is_accepted() {
    let ladder = format!(
        "fn f(x: Int) -> Int {{ if x == 0 {{ 0; }}{} else {{ 1; }}; }}",
        " else if x == 1 { 1; }".repeat(62)
    );
    accepts(&ladder);
    let mut nested = String::from("0;");
    for _ in 0..16 {
        nested = format!("match x {{ _ => {{ {nested} }}; }};");
    }
    accepts(&format!("fn f(x: Int) -> Int {{ {nested} }}"));
}

// Important 4: trivia after `.` separates cells too.
#[test]
fn trivia_after_dot_splits_cells() {
    assert_eq!(codes("base b { grid { E0. cw  A; }; }")[0], Code::GridCell);
    assert_eq!(
        codes("base b { grid { E0./* c */cw A; }; }")[0],
        Code::GridCell
    );
    assert_eq!(
        codes("hardware H { keys { K0 K1. K2; }; }")[0],
        Code::GridCell
    );
    accepts("base b { grid { E0.cw A; }; }");
}

// Important 5: recovery neither swallows `base`/`layer` nor invents errors.
#[test]
fn recovery_keeps_base_and_layer() {
    assert_eq!(
        codes("const lower = 1;\nlayer nav { grid { A + B; }; }"),
        [Code::WrongCase, Code::GridCell]
    );
    assert_eq!(
        codes("const Bad = 1 < 2 < 3;\nbase main_keys { _ => A; }"),
        [Code::ChainedComparison]
    );
    assert_eq!(
        codes("const = 1;\nbase main_keys { grid { A + B; }; }"),
        [Code::UnexpectedToken, Code::GridCell]
    );
}

// Important 6: the grammar's restrictions.
#[test]
fn lists_that_need_an_element() {
    for src in [
        "@expect() const X = 1;",
        "import std.{};",
        "type T = A();",
        "const X: Set<> = 1;",
        "fn f(x: Int) -> Int { match x { Some() => 1; }; }",
        "keymap k() = 1;",
    ] {
        assert!(!codes(src).is_empty(), "{src}");
    }
}

#[test]
fn no_trailing_comma_after_effects() {
    assert!(!codes("fn f() involves await, { 1; }").is_empty());
}

#[test]
fn places_have_lower_case_labels() {
    assert_eq!(codes("fn f() { x.Foo := 1; }"), [Code::NotAPlace]);
    assert_eq!(codes("scenario t { keymap Foo; }"), [Code::NotAPlace]);
    accepts("fn f() { x.tap := 1; }");
}

#[test]
fn implements_takes_a_type_path() {
    assert!(!codes("hardware H implements Set<A> { board: B; }").is_empty());
    assert!(!codes("keyset K extends Set<A> { }").is_empty());
    assert!(!codes("board B implements X, Set<A> { }").is_empty());
}

#[test]
fn lists_only_as_arguments_or_settings() {
    assert_eq!(
        codes("hardware H { host: usb(x: fn() { [1]; }); }"),
        [Code::ListOutsideHardware]
    );
    assert_eq!(
        codes("hardware H { reserved: [[P0]]; }"),
        [Code::ListOutsideHardware]
    );
    assert_eq!(
        codes("hardware H { K0 = [P0]; }"),
        [Code::ListOutsideHardware]
    );
    assert_eq!(
        codes("hardware H { reserved: [P0] | x; }"),
        [Code::ListOutsideHardware]
    );
    accepts(
        "hardware H { matrix Mx = matrix(rows: [R0], cols: [C0, C1], diodes: PerKey); reserved: [P0_10]; }",
    );
}
