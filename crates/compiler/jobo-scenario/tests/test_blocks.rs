//! Running test blocks (Rule 6.12).

#![allow(clippy::disallowed_macros)]

mod common;

use common::{STD, program};
use jobo_scenario::{TestResult, run_scenario, run_test};
use jobo_sema::Modules;

/// The tests of `src`, which must be accepted, each run.
fn results(src: &str) -> Vec<TestResult> {
    let a = jobo_sema::check(src, &Modules(STD));
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    let tests = a.tests.expect("tests");
    tests
        .tests
        .iter()
        .map(|t| run_test(&tests, t).expect("well-formed IR"))
        .collect()
}

fn passes(src: &str) {
    assert_eq!(results(src), [TestResult::Passed], "{src}");
}

const TAP_OR_HOLD: &str = "behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
      match await deferring {\n\
        release(self)   => become tap t;\n\
        after(d) | full => become h;\n\
      };\n\
    }\n";

fn with_tap_hold(test: &str) -> String {
    program(
        "keymap keys { K1 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms); _ => C; }",
        &[TAP_OR_HOLD, test].concat(),
    )
}

#[test]
fn tv_6_36_a_passing_scenario() {
    passes(&with_tap_hold(
        "scenario hold {\n  at 0 { press K1 }\n  at 200 {\n    expect { kb LCtrl }\n  }\n  at 300 {\n    release K1\n    expect { kb }\n  }\n}\n",
    ));
}

#[test]
fn tv_6_37_a_scenario_that_misses_an_output() {
    let r = results(&with_tap_hold(
        "scenario missing_release {\n  at 0 { press K1 }\n  at 120 {\n    release K1\n    expect { kb A }\n  }\n}\n",
    ));
    match &r[..] {
        [TestResult::Mismatch(m)] => assert_eq!(m.line, 1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn tv_6_38_its_own_keymap_and_no_input() {
    passes(&program(
        "keymap keys { _ => C; }",
        "scenario nothing_happens {\n  keymap { _ => A; };\n}\n",
    ));
}

#[test]
fn tv_6_39_assertions() {
    let src = "fn is_letter(k: HostKey) -> Bool { match k { A => true; B => true; _ => false; }; }\n\
        test letters {\n  assert is_letter(A);\n  assert is_letter(Space);\n}\n";
    assert_eq!(results(src), [TestResult::AssertionFailed(1)]);
}

#[test]
fn the_vectors_of_ch_7_pass_without_main() {
    passes(
        "type Counter = { n: Int };\n\
         fn changed_copy() -> Int {\n  let r = Counter { n: 0 };\n  var s = r;\n  s.n := 1;\n  r.n;\n}\n\
         test copies { assert changed_copy() == 0; }\n",
    );
    passes(
        "fn inc(x: Int) -> Int { x + 1; }\n\
         fn sum3(a: Int, b: Int, c: Int) -> Int { a + b + c; }\n\
         test saturation {\n  assert inc(Int.MAX) == Int.MAX;\n  assert sum3(Int.MAX, 1, -1) == Int.MAX - 1;\n  assert sum3(Int.MAX, 0, 0) == Int.MAX;\n}\n",
    );
    passes(
        "const MODES = 3;\n\
         fn next(i: Int) -> Int { (i + 1) % MODES; }\n\
         fn half_of(i: Int) -> Int { i / 2; }\n\
         test division {\n  assert next(2) == 0;\n  assert next(-5) == -1;\n  assert half_of(-7) == -3;\n}\n",
    );
    passes(
        "fn shorten(d: Duration, by: Duration) -> Duration { d - by; }\n\
         fn scaled(d: Duration, k: Int) -> Duration { d * k; }\n\
         test clamping {\n  assert shorten(100ms, 200ms) == 0us;\n  assert scaled(200ms, -1) == 0us;\n  assert scaled(Duration.MAX, 2) == Duration.MAX;\n}\n",
    );
    passes(
        "fn plus_shift(x: KeyIntent) -> KeyIntent { LShift + x; }\n\
         const NoShift = intent(Delete, suppress: #{LShift});\n\
         test addition_wins {\n  assert plus_shift(NoShift) == LShift + Delete;\n}\n",
    );
    passes(
        "type Tap = { count: Int, last: Option<HostKey> };\n\
         test equality {\n  assert Tap { count: 1, last: Some(A) } == Tap { count: 1, last: Some(A) };\n  assert #{LShift, LCtrl} == #{LCtrl, LShift};\n  assert LShift + A != LShift + B;\n}\n",
    );
}

#[test]
fn a_scenario_stops_at_reset() {
    let src = program(
        "keymap keys { K0 => A; K1 => reset(); _ => C; }",
        "scenario after {\n  at 0 {\n    press K1\n    expect { reset }\n  }\n  at 10 {\n    press K0\n    expect { kb A }\n  }\n}\n",
    );
    match &results(&src)[..] {
        [TestResult::Mismatch(_)] => {}
        other => panic!("{other:?}"),
    }
    // `jobo run` simulates the keyboard, which goes on in a new run.
    let a = jobo_sema::check(&src, &Modules(STD));
    let (ir, symbols) = (a.ir.expect("ir"), a.symbols.expect("symbols"));
    let s = jobo_sema::scenario(
        &symbols,
        "at 0 { press K1; expect { reset } }\nat 10 { press K0; expect { kb A } }",
    )
    .expect("lines");
    let got = run_scenario(&ir, &s).expect("well-formed IR");
    assert_eq!(jobo_scenario::compare(&s, &got), None);
}

#[test]
fn a_field_of_a_field_is_assigned() {
    // TV 7.7's assignment one level deeper: the copy changes, the
    // original does not (Rule 7.5).
    passes(
        "type Inner = { b: Int, c: Int };\n\
         type Outer = { a: Inner, d: Int };\n\
         fn deep() -> Int {\n  let r = Outer { a: Inner { b: 1, c: 2 }, d: 3 };\n  var s = r;\n  s.a.b := 10;\n  s.a.b + s.a.c + s.d + r.a.b;\n}\n\
         test nested { assert deep() == 16; }\n",
    );
}

#[test]
fn a_state_field_write_changes_the_base_value_only() {
    // Final review, Important: a plain write of a field of state changes
    // the base value (Rule 6.7); a scoped write's other fields stay out.
    let src = program(
        "keymap keys { K0 => hold(); K1 => seta(); _ => if cfg.b == 0 { A; } else { B; }; }",
        "type Cfg = { a: Int, b: Int };\n\
         state cfg: Cfg = Cfg { a: 0, b: 0 };\n\
         behavior hold() involves await, writes {\n\
           scoped cfg := Cfg { a: 5, b: 5 };\n\
           match await { release(self) => (); };\n\
         }\n\
         behavior seta() involves writes { cfg.a := 1; }\n\
         scenario leak {\n\
           at 0 { press K0 }\n\
           at 10 { press K1 }\n\
           at 20 { release K1 }\n\
           at 30 { release K0 }\n\
           at 40 {\n\
             step E0 cw\n\
             expect { kb A; kb }\n\
           }\n\
         }\n",
    );
    passes(&src);
}

#[test]
fn a_field_assignment_evaluates_its_value_first() {
    // Final review, Minor 1: the value first, then the variable, read
    // once, whichever field is assigned.
    passes(
        "type P = { a: Int, b: Int };\n\
         fn second() -> Int { var p = P { a: 0, b: 0 }; p.b := { p := P { a: 7, b: 0 }; 1; }; p.a; }\n\
         fn first() -> Int { var p = P { a: 0, b: 0 }; p.a := { p := P { a: 0, b: 7 }; 1; }; p.b; }\n\
         test order { assert second() == 7; assert first() == 7; }\n",
    );
}
