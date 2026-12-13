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
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect()
}

fn left_out_at(src: &str, line: u32) {
    assert_eq!(found(src), [(line, "left_out")], "{src}");
}

#[test]
fn each_feature_of_a_later_step() {
    left_out_at("resident watch { loop { }; }", 1);
    left_out_at("mapping swap(c, mods) { Some(c); }", 1);
    left_out_at("test t { }", 1);
    left_out_at("export const A = 1;", 1);
    left_out_at("import p.keysets;", 1);
    left_out_at("import std.tap_hold.{tap_or_hold};", 1);
    left_out_at("import std.behaviors.{linger};", 1);
    left_out_at("@expect(unreachable)\nconst A = 1;", 1);
    left_out_at("const F: (Int) -> Int = g;", 1);
    left_out_at("const F = fn(x: Int) -> Int { x; };", 1);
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
    left_out_at("mapping swap(c, mods) { Some(c); }\nconst Y = swap;", 1);
    left_out_at(
        "import std.tap_hold.{tap_or_hold};\nconst B = tap_or_hold;",
        1,
    );
}

#[test]
fn step_one_constructs_pass_the_gate() {
    assert!(found("import std.behaviors.{noop};\nimport intrinsic.mcu;").is_empty());
}

/// The keys K0, K1, with `rest` from line 4 and `main` after it.
fn program(rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D2 = P2; D3 = P3; }}; }}\n\
         hardware Pad {{ board: Bd; keys {{ K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); }}; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }}\n\
         {rest}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    )
}

#[test]
fn a_behavior_parameter_is_tapped_as_a_behavior() {
    // Rule 5.11: the operand's type decides, not its value. Tapping a
    // behavior is a become (Rule 5.10), which comes with tap-hold.
    let src = program(
        "behavior pick(b: Behavior) {\n  tap b;\n}\nkeymap keys { K0 => pick(A); _ => B; }",
    );
    let a = check(&src);
    let lines = a.lines(&src);
    assert_eq!(found(&src), [(5, "left_out")], "{lines:?}");
    assert!(
        lines[0]
            .message
            .contains("tapping a behavior (Rules 5.10, 5.11)"),
        "{lines:?}"
    );
}

#[test]
fn the_not_run_phrase_reads() {
    // An assignment to a field is not run yet; any `NotRun` gap will do.
    let src = program(
        "type P = { a: Int };\n\
         fn f() -> Int { var p = P { a: 1 }; p.a := 2; p.a; }\n\
         keymap keys { _ => B; }",
    );
    let lines = check(&src).lines(&src);
    assert!(
        lines
            .iter()
            .any(|l| l.message == "running this construct is not implemented yet (Rule 7.26)"),
        "{lines:?}"
    );
}

#[test]
fn a_tap_of_an_item_is_lowered() {
    let src = program("behavior t() { tap A; }\nkeymap keys { K0 => t(); _ => B; }");
    let a = check(&src);
    assert_eq!(a.lines(&src), []);
    assert!(a.ir.is_some());
}

#[test]
fn state_and_scoped_writes_are_not_left_out() {
    // A module: it is checked, not lowered.
    let src = "state lower: Bool = false;\n\
               behavior hold() involves await, writes {\n\
                 scoped lower := true;\n\
                 match await { release(self) => (); };\n\
               }";
    let a = check(src);
    assert_eq!(a.lines(src), []);
}

#[test]
fn scoped_add_is_still_left_out() {
    let src = "type L = A1 | B1;\nstate s: Set<L> = #{};\nbehavior h() involves writes { scoped s |= #{A1}; }";
    let a = check(src);
    let codes: Vec<&str> = a.lines(src).iter().map(|l| l.code).collect();
    assert_eq!(codes, ["left_out"]);
}

#[test]
fn a_state_program_is_lowered() {
    let src = program(
        "state lower: Bool = false;\n\
         behavior hold() involves await, writes {\n  scoped lower := true;\n  match await { release(self) => (); };\n}\n\
         keymap keys { K0 => hold(); _ => if lower { B; } else { C; }; }",
    );
    let a = check(&src);
    assert_eq!(a.lines(&src), []);
    let ir = a.ir.expect("lowered");
    assert_eq!(ir.states, [jobo_ir::Value::Bool(false)]);
    assert_eq!(a.symbols.expect("symbols").states, ["lower"]);
}

#[test]
fn a_state_initial_value_is_at_its_type() {
    // Rule 7.7: the initializer is a coercion site of the state's type.
    let src = program("state k: KeyIntent = A;\nkeymap keys { _ => k; }");
    let a = check(&src);
    assert_eq!(a.lines(&src), []);
    let ir = a.ir.expect("lowered");
    assert_eq!(
        ir.states,
        [jobo_ir::Value::Intent {
            key: Some(0),
            add: 0,
            suppress: 0
        }]
    );
}

#[test]
fn a_layer_block_is_not_left_out() {
    let codes: Vec<_> = found("layer nav { _ => None; }")
        .into_iter()
        .map(|(_, c)| c)
        .collect();
    assert!(!codes.contains(&"left_out"), "{codes:?}");
}
