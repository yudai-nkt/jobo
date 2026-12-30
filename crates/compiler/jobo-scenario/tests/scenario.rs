//! Running a scenario on the runtime, and comparing its outputs.

#![allow(clippy::disallowed_macros)]

mod common;

use common::{ORDER_MD, compile, program};
use jobo_runtime::{KeyboardReport, Output};
use jobo_scenario::{compare, run_scenario};

fn scenario(src: &str, lines: &str) -> (jobo_ir::Program, jobo_ir::Scenario) {
    let a = common::analysis(src);
    let s = a.scenario(lines).expect("the lines resolve");
    (a.ir.expect("an IR"), s)
}

#[test]
fn the_timeline_of_order_md_compares_equal() {
    let lines = "at 0 { press K0; expect { kb A } }\n\
        at 30 { release K0; expect { kb } }\n\
        at 100 { press K1; expect { kb LCtrl C } }\n\
        at 130 { release K1; expect { kb } }\n\
        at 200 { step E0 cw; expect { cc VolumeUp; cc } }\n\
        at 250 { step E0 ccw; expect { cc VolumeDown; cc } }\n\
        at 300 { press KE; expect { cc Mute } }\n\
        at 340 { release KE; expect { cc } }\n\
        at 400 { press K2; expect { kb CapsLock } }\n\
        at 405 { led Caps on; expect { ind CapsInd on } }\n\
        at 430 { release K2; expect { kb } }\n\
        at 500 { press K3; expect { bootloader } }";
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
        "at 0 { press K0; expect { kb A } }\nat 10 { release K0; press K1; expect { kb; kb B } }",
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
    let (ir, s) = scenario(&src, "at 0 { press K0; expect { kb B LShift } }");
    assert_eq!(
        compare(&s, &run_scenario(&ir, &s).expect("well-formed IR")),
        None
    );
    let (ir, s) = scenario(&src, "at 0 { press K0; expect { kb; kb LShift B } }");
    let m = compare(&s, &run_scenario(&ir, &s).expect("well-formed IR")).expect("a mismatch");
    assert_eq!(m.line, 0);
}

#[test]
fn a_line_without_input_fires_a_timer() {
    // Review Focus 4.
    let rest = "behavior b() { match await { release(self) => (); after(200ms) => { claim A; match await { release(self) => (); }; }; }; }";
    let src = program("keymap keys { K0 => b(); _ => C; }", rest);
    let (ir, s) = scenario(&src, "at 0 { press K0 }\nat 200 { expect { kb A } }");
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
    let (ir, s) = scenario(&src, "at 10 { press K0 }");
    assert_eq!(run_scenario(&ir, &s).expect("well-formed IR")[0].0, 0);
}

// A reset starts a new run (Rule 6.9); keys held through it are ignored
// until released (Rule 4.16).

/// Runs `lines` on `src` and asserts that every expectation holds.
fn passes(src: &str, lines: &str) {
    let (ir, s) = scenario(src, lines);
    let got = run_scenario(&ir, &s).expect("well-formed IR");
    assert_eq!(compare(&s, &got), None, "{got:?}");
}

const TOGGLE: &str = "type Layer = Base | Nav;\n\
    state layer: Layer = Base;\n\
    behavior toggle(l: Layer) involves reads, writes {\n\
      layer := if layer == l { Base; } else { l; };\n\
    }";

/// Output times are in microseconds.
const MS: u64 = 1000;

/// Resets 100 ms after its press, unless released first.
const LATER: &str = "behavior later() involves await, system {\n\
      match await { release(self) => (); after(100ms) => reset(); };\n\
    }";

const TAP_OR_HOLD: &str = "behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
      match await deferring {\n\
        release(self)   => become tap t;\n\
        after(d) | full => become h;\n\
      };\n\
    }";

#[test]
fn a_reset_starts_a_new_run_with_initial_state() {
    let src = program(
        "keymap keys { K0 => toggle(Nav); K1 => reset(); K2 => match layer { Base => A; Nav => B; }; _ => C; }",
        TOGGLE,
    );
    passes(
        &src,
        "at 0 { press K0 }\n\
         at 10 { release K0 }\n\
         at 20 { press K2; expect { kb B } }\n\
         at 30 { release K2; expect { kb } }\n\
         at 40 { press K1; expect { reset } }\n\
         at 50 { release K1 }\n\
         at 60 { press K2; expect { kb A } }\n\
         at 70 { release K2; expect { kb } }",
    );
}

#[test]
fn a_key_held_through_a_reset_releases_silently() {
    let src = program("keymap keys { K0 => A; K1 => reset(); _ => C; }", "");
    passes(
        &src,
        "at 0 { press K0; expect { kb A } }\n\
         at 10 { press K1; expect { reset } }\n\
         at 20 { release K0 }\n\
         at 30 { press K0; expect { kb A } }\n\
         at 40 { release K0; expect { kb } }",
    );
}

#[test]
fn a_key_pressed_after_the_reset_at_its_time_is_held() {
    // K2 comes after K1 at 10 (Rule 4.14), so the step has stopped.
    let src = program("keymap keys { K1 => reset(); K2 => B; _ => C; }", "");
    passes(
        &src,
        "at 10 { press K1; press K2; expect { reset } }\nat 20 { release K2 }\nat 30 { press K2; expect { kb B } }",
    );
}

#[test]
fn a_reset_by_a_timer_comes_before_a_later_batch() {
    let src = program("keymap keys { K0 => later(); K2 => B; _ => C; }", LATER);
    let (ir, s) = scenario(
        &src,
        "at 0 { press K0 }\nat 150 { press K2 }\nat 160 { release K2 }\nat 200 { release K0 }",
    );
    let got = run_scenario(&ir, &s).expect("well-formed IR");
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(got[0], (100 * MS, Output::Reset));
    let b = jobo_ir::builtin_constants::index(jobo_ir::builtin_constants::HOST_KEYS, "B")
        .expect("B is a host key") as u8;
    assert_eq!(got[1].0, 150 * MS);
    assert_eq!(
        jobo_scenario::observed(&got[1].1),
        jobo_ir::Expected::Kb {
            mods: 0,
            keys: vec![b]
        }
    );
    assert_eq!(
        got[2],
        (160 * MS, Output::Keyboard(KeyboardReport::default()))
    );
}

#[test]
fn the_old_runs_timers_and_deferrals_end_with_it() {
    // K3's activation is ahead of K0's tap-hold, so its timer is not held
    // back by K0's deferral (Rule 5.8): the reset at 100 comes while K2's
    // press is deferred and K0's term is pending.
    let src = program(
        "keymap keys { K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms); K2 => B; K3 => later(); _ => C; }",
        &[TAP_OR_HOLD, LATER].join("\n"),
    );
    let (ir, s) = scenario(
        &src,
        "at 0 { press K3 }\nat 10 { press K0 }\nat 50 { press K2 }\nat 300 { release K0 }\nat 310 { release K2 }\nat 320 { release K3 }",
    );
    let got = run_scenario(&ir, &s).expect("well-formed IR");
    assert_eq!(got, [(100 * MS, Output::Reset)]);
}

#[test]
fn two_resets_each_start_a_run() {
    let src = program("keymap keys { K0 => A; K1 => reset(); _ => C; }", "");
    passes(
        &src,
        "at 0 { press K1; expect { reset } }\n\
         at 10 { release K1 }\n\
         at 20 { press K1; expect { reset } }\n\
         at 30 { press K0; expect { kb A } }\n\
         at 40 { release K1 }\n\
         at 50 { release K0; expect { kb } }",
    );
}

#[test]
fn indicators_are_evaluated_again_in_the_new_run() {
    let src = program("keymap keys { K1 => reset(); _ => C; }", "").replace(
        "bind CapsInd = host.caps_lock;",
        "bind CapsInd = !host.caps_lock;",
    );
    let (ir, s) = scenario(&src, "at 10 { press K1 }");
    let on = Output::Indicator { index: 0, on: true };
    assert_eq!(
        run_scenario(&ir, &s).expect("well-formed IR"),
        [(0, on), (10 * MS, Output::Reset), (10 * MS, on)]
    );
}

#[test]
fn a_bootloader_still_ends_the_scenario() {
    // A regression test: it passes before and after the change.
    let src = program("keymap keys { K0 => A; K1 => bootloader(); _ => C; }", "");
    let (ir, s) = scenario(&src, "at 0 { press K1 }\nat 10 { press K0 }");
    assert_eq!(
        run_scenario(&ir, &s).expect("well-formed IR"),
        [(0, Output::Bootloader)]
    );
}

#[test]
fn a_timeline_with_qualified_names_passes() {
    // https://github.com/yudai-nkt/jobo/issues/129: the names resolve as
    // in the entry module (Rules 7.17, 10.5).
    let lines = "at 0 { press K0; expect { kb HostKey.A } }\n\
        at 30 { release K0; expect { kb } }\n\
        at 100 { press K1; expect { kb Modifier.LCtrl HostKey.C } }\n\
        at 130 { release K1; expect { kb } }\n\
        at 200 { step E0 cw; expect { cc ConsumerControl.VolumeUp; cc } }\n\
        at 400 { press K2; expect { kb HostKey.CapsLock } }\n\
        at 405 { led HostLed.Caps on; expect { ind CapsInd on } }";
    let (ir, s) = scenario(ORDER_MD, lines);
    let got = run_scenario(&ir, &s).expect("well-formed IR");
    assert_eq!(compare(&s, &got), None);
}
