//! Running a scenario on the runtime, and comparing its outputs.

mod common;

use common::{ORDER_MD, compile, compile_with_symbols, program};
use jobo_interp::{compare, run_scenario};

fn scenario(src: &str, lines: &str) -> (jobo_ir::Program, jobo_ir::Scenario) {
    let (ir, symbols) = compile_with_symbols(src);
    let s = jobo_sema::scenario(&symbols, lines).expect("the lines resolve");
    (ir, s)
}

#[test]
fn the_timeline_of_order_md_compares_equal() {
    let lines = "0ms press K0 expect kb{A};\n\
        30ms release K0 expect kb{};\n\
        100ms press K1 expect kb{LCtrl, C};\n\
        130ms release K1 expect kb{};\n\
        200ms step(E0, cw) expect cc{VolumeUp}, cc{};\n\
        250ms step(E0, ccw) expect cc{VolumeDown}, cc{};\n\
        300ms press KE expect cc{Mute};\n\
        340ms release KE expect cc{};\n\
        400ms press K2 expect kb{CapsLock};\n\
        405ms led(Caps, on) expect ind(CapsInd, on);\n\
        430ms release K2 expect kb{};\n\
        500ms press K3 expect bootloader;";
    let (ir, s) = scenario(ORDER_MD, lines);
    let got = run_scenario(&ir, &s).expect("well-formed IR");
    assert_eq!(compare(&s, &got), None);
}

#[test]
fn several_lines_at_one_time_are_one_batch() {
    // Review Focus 2: the expectations follow across the two lines.
    let src = program("keymap keys { K0 => A; K1 => B; _ => C; }", "");
    let (ir, s) = scenario(
        &src,
        // Rule 4.14's order at one time: the release, then the press.
        "0ms press K0 expect kb{A};\n10ms release K0 expect kb{};\n10ms press K1 expect kb{B};",
    );
    assert_eq!(
        compare(&s, &run_scenario(&ir, &s).expect("well-formed IR")),
        None
    );
}

#[test]
fn reports_are_sets_but_their_order_counts() {
    // Review Focus 3.
    let src = program("keymap keys { K0 => LShift + B; _ => C; }", "");
    let (ir, s) = scenario(&src, "0ms press K0 expect kb{B, LShift};");
    assert_eq!(
        compare(&s, &run_scenario(&ir, &s).expect("well-formed IR")),
        None
    );
    let (ir, s) = scenario(&src, "0ms press K0 expect kb{}, kb{LShift, B};");
    let m = compare(&s, &run_scenario(&ir, &s).expect("well-formed IR")).expect("a mismatch");
    assert_eq!(m.line, 0);
}

#[test]
fn a_line_without_input_fires_a_timer() {
    // Review Focus 4.
    let rest = "behavior b() { match await { release(self) => (); after(200ms) => { claim A; match await { release(self) => (); }; }; }; }";
    let src = program("keymap keys { K0 => b(); _ => C; }", rest);
    let (ir, s) = scenario(&src, "0ms press K0;\n200ms expect kb{A};");
    assert_eq!(
        compare(&s, &run_scenario(&ir, &s).expect("well-formed IR")),
        None
    );
    let _ = compile(&src);
}

#[test]
fn timestamp_zero_is_always_processed() {
    // Final review, Important 1 (Rules 4.25, 6.12): bindings are evaluated
    // when timestamp 0 finishes, even with no line at 0.
    let src = program("keymap keys { _ => C; }", "").replace(
        "bind CapsInd = host.caps_lock;",
        "bind CapsInd = !host.caps_lock;",
    );
    let (ir, s) = scenario(&src, "");
    assert_eq!(
        run_scenario(&ir, &s).expect("well-formed IR"),
        [(0, jobo_runtime::Output::Indicator { index: 0, on: true })]
    );
    let (ir, s) = scenario(&src, "10ms press K0;");
    assert_eq!(run_scenario(&ir, &s).expect("well-formed IR")[0].0, 0);
}
