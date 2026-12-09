//! Rule 7.26: a construct of a later step is one `left_out` error, at
//! the construct, and nothing else follows from it.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

/// The (line, code) of every diagnostic of `src`.
fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    check(src)
        .lines(src)
        .into_iter()
        .map(|(span, code, _)| (index.line_col(span.start).0, code))
        .collect()
}

fn left_out_at(src: &str, line: u32) {
    assert_eq!(found(src), [(line, "left_out")], "{src}");
}

#[test]
fn each_feature_of_a_later_step() {
    left_out_at("state x: Int = 0;", 1);
    left_out_at("resident watch { loop { }; }", 1);
    left_out_at("layer nav { _ => None; }", 1);
    left_out_at("mapping swap(c, mods) { Some(c); }", 1);
    left_out_at("test t { }", 1);
    left_out_at("export const A = 1;", 1);
    left_out_at("import p.keysets;", 1);
    left_out_at("import std.tap_hold.{tap_or_hold};", 1);
    left_out_at("import std.behaviors.{linger};", 1);
    left_out_at("@expect(unreachable)\nconst A = 1;", 1);
    left_out_at("const F: (Int) -> Int = g;", 1);
    left_out_at("const F = fn(x: Int) -> Int { x; };", 1);
    left_out_at("behavior b() {\n  tap A;\n}", 2);
    left_out_at("behavior b() {\n  become b();\n}", 2);
    left_out_at("behavior b() {\n  scoped s |= #{A};\n}", 2);
    left_out_at(
        "behavior b() {\n  match await deferring { release(self) => (); };\n}",
        2,
    );
    left_out_at(
        "behavior b() {\n  match await { full => (); release(self) => (); };\n}",
        2,
    );
    left_out_at("keymap k(src) = chain layers { } over base(src);", 1);
    left_out_at("keyset Big extends Small { keys { K9; }; }", 1);
    left_out_at(
        "hardware H { LeftHalf: B1; keys { K0 = direct(D2, active: Low); }; }",
        1,
    );
    left_out_at("hardware H { keys { Mx = round_robin(D1, D2); }; }", 1);
}

#[test]
fn left_out_reports_nothing_else() {
    // Review Focus 4: the gated declaration's name resolves silently.
    left_out_at("state x: Int = 0;\nconst Y = x;", 1);
    left_out_at(
        "import std.tap_hold.{tap_or_hold};\nconst B = tap_or_hold;",
        1,
    );
}

#[test]
fn step_one_constructs_pass_the_gate() {
    assert!(found("import std.behaviors.{noop};\nimport std.mcu;").is_empty());
}
