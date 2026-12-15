//! Behaviors as control-flow graphs, run on the runtime.

mod common;

use common::run::{Row, run};
use common::{compile, program};
use jobo_runtime::{Input, Key, KeyboardReport, Output, Time};

const A: u8 = 0;
const B: u8 = 1;
const C: u8 = 2;
const LSHIFT: u8 = 1;
const MS: Time = 1_000;

fn kb(mods: u8, keys: &[u8]) -> Output {
    let mut r = KeyboardReport {
        mods,
        ..KeyboardReport::default()
    };
    for &k in keys {
        r.keys[k as usize / 64] |= 1 << (k % 64);
    }
    Output::Keyboard(r)
}

fn press(k: u16) -> Input {
    Input::Press(Key(k))
}

fn release(k: u16) -> Input {
    Input::Release(Key(k))
}

fn go(keymap: &str, rest: &str, rows: &[Row]) -> Vec<(Time, Output)> {
    run(&compile(&program(keymap, rest)), rows)
}

#[test]
fn a_claim_until_release() {
    let got = go(
        "keymap keys { K0 => b(); _ => B; }",
        "behavior b() { claim A; match await { release(self) => (); }; }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(10 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

const TOH: &str = "behavior toh() {\n\
  match await {\n\
    release(self) => { claim A; end A; };\n\
    after(200ms) => { claim LShift; match await { release(self) => (); }; };\n\
  };\n\
}";

#[test]
fn a_hold_or_a_tap() {
    let keymap = "keymap keys { K0 => toh(); _ => B; }";
    let got = go(
        keymap,
        TOH,
        &[
            Row::At(0, vec![press(0)]),
            Row::At(100 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(100 * MS, kb(0, &[A])), (100 * MS, kb(0, &[]))]);
    let got = go(
        keymap,
        TOH,
        &[Row::At(0, vec![press(0)]), Row::Advance(250 * MS)],
    );
    assert_eq!(got, [(200 * MS, kb(1 << LSHIFT, &[]))]);
}

#[test]
fn locals_across_waits() {
    // Review Focus 1.
    let got = go(
        "keymap keys { K0 => b(); _ => B; }",
        "behavior b() { let x = C; match await { release(self) => { claim x; end x; }; }; }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(5 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(5 * MS, kb(0, &[C])), (5 * MS, kb(0, &[]))]);
    // A loop that waits on each pass keeps its counter.
    let counting = "behavior b() {\n\
      var n = 0;\n\
      var done = false;\n\
      while !done {\n\
        match await {\n\
          press(self) => { take; done := true; };\n\
          press(other _) => { n := n + 1; };\n\
          release(self) => { done := true; };\n\
        };\n\
      };\n\
      if n == 2 { claim C; end C; };\n\
    }";
    let got = go(
        "keymap keys { K0 => b(); _ => B; }",
        counting,
        &[
            Row::At(0, vec![press(0)]),
            Row::At(MS, vec![press(1)]),
            Row::At(2 * MS, vec![press(2)]),
            Row::At(3 * MS, vec![release(0)]),
        ],
    );
    // K1 and K2 still hold `B`; at K0's release, `C` is tapped.
    assert!(got.contains(&(3 * MS, kb(0, &[B, C]))), "{got:?}");
}

#[test]
fn a_guard_reads_a_parameter() {
    // Review Focus 2: a false guard means "not waiting", so the press
    // passes and starts K1's own behavior.
    let rest = "behavior b(n: Int) { match await { press(other _) if n > 2 => { claim A; end A; }; release(self) => (); }; }";
    let keymap = "keymap keys { K0 => b(3); K2 => b(1); _ => B; }";
    let got = go(
        keymap,
        rest,
        &[Row::At(0, vec![press(2)]), Row::At(MS, vec![press(1)])],
    );
    assert_eq!(got, [(MS, kb(0, &[B]))]);
    let got = go(
        keymap,
        rest,
        &[Row::At(0, vec![press(0)]), Row::At(MS, vec![press(1)])],
    );
    assert_eq!(
        got,
        [(MS, kb(0, &[A])), (MS, kb(0, &[])), (MS, kb(0, &[B]))]
    );
}

#[test]
fn take_keeps_a_press() {
    let rest = "behavior b() { match await { press(other _) => { take; claim A; match await { release(self) => (); }; }; release(self) => (); }; }";
    let got = go(
        "keymap keys { K0 => b(); _ => B; }",
        rest,
        &[Row::At(0, vec![press(0)]), Row::At(MS, vec![press(1)])],
    );
    assert_eq!(got, [(MS, kb(0, &[A]))]);
}

#[test]
fn bootloader_as_a_statement() {
    let got = go(
        "keymap keys { K0 => b(); _ => B; }",
        "behavior b() { bootloader(); }",
        &[Row::At(0, vec![press(0)])],
    );
    assert_eq!(got, [(0, Output::Bootloader)]);
}

#[test]
fn arguments_of_a_behavior() {
    // Review Focus 5, in step 1's terms: a keymap entry passes a value.
    let got = go(
        "keymap keys { K0 => b(LShift); _ => B; }",
        "behavior b(m: Modifier) { claim m; match await { release(self) => (); }; }",
        &[Row::At(0, vec![press(0)])],
    );
    assert_eq!(got, [(0, kb(1 << LSHIFT, &[]))]);
}

// ---- The final review's findings ----

#[test]
fn a_false_guard_on_a_timeout_does_not_end_the_wait() {
    // Critical 2 (Rule 5.3).
    let rest = "behavior b(c: Bool) { match await { after(10ms) if c => { claim A; end A; }; release(self) => (); }; }";
    let got = go(
        "keymap keys { K0 => b(false); _ => B; }",
        rest,
        &[Row::At(0, vec![press(0)]), Row::Advance(50 * MS)],
    );
    assert_eq!(got, []);
    let got = go(
        "keymap keys { K0 => b(true); _ => B; }",
        rest,
        &[Row::At(0, vec![press(0)]), Row::Advance(50 * MS)],
    );
    assert_eq!(got, [(10 * MS, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn a_binding_with_a_local() {
    // Critical 3: it ran with no slots and panicked.
    use jobo_runtime::{HostEvent, HostLed};
    let src = program("keymap keys { _ => B; }", "").replace(
        "bind CapsInd = host.caps_lock;",
        "bind CapsInd = { let x = host.caps_lock; x; };",
    );
    let got = run(
        &compile(&src),
        &[Row::At(
            0,
            vec![Input::Host(HostEvent::Led(HostLed::Caps, true))],
        )],
    );
    assert_eq!(got, [(0, Output::Indicator { index: 0, on: true })]);
}

#[test]
fn a_keymap_reads_host_state() {
    // Important 4: the keymap may read `host.x` (Rule 6.5, owner-confirmed
    // in plan 3b's review), so it sees the host state of its press.
    use jobo_runtime::{HostEvent, HostLed};
    let got = go(
        "keymap keys { K0 => if host.caps_lock { A; } else { C; }; _ => B; }",
        "",
        &[
            Row::At(0, vec![Input::Host(HostEvent::Led(HostLed::Caps, true))]),
            Row::At(MS, vec![press(0)]),
        ],
    );
    assert_eq!(
        got,
        [
            (0, Output::Indicator { index: 0, on: true }),
            (MS, kb(0, &[A]))
        ]
    );
}

#[test]
fn a_loop_that_waits_keeps_its_locals() {
    // Minor (Review Focus 1 with `loop`).
    let rest = "behavior b() {\n\
      let x = C;\n\
      var n = 0;\n\
      loop {\n\
        match await {\n\
          press(self) => { take; };\n\
          press(other _) => { n := n + 1; };\n\
          release(self) => { if n == 1 { claim x; end x; }; return; };\n\
        };\n\
      };\n\
    }";
    let got = go(
        "keymap keys { K0 => b(); _ => B; }",
        rest,
        &[
            Row::At(0, vec![press(0)]),
            Row::At(MS, vec![press(1)]),
            Row::At(2 * MS, vec![release(0)]),
        ],
    );
    assert!(got.contains(&(2 * MS, kb(0, &[B, C]))), "{got:?}");
}

// ---- `tap` of an output item (Rules 3.15, 5.11) ----

fn press_release(at: Time) -> [Row; 2] {
    [Row::At(0, vec![press(0)]), Row::At(at, vec![release(0)])]
}

#[test]
fn a_tap_outputs_a_press_and_release() {
    // The shape of TV 3.13.
    let got = go(
        "keymap keys { K0 => t(); _ => B; }",
        "behavior t() { tap A; }",
        &press_release(50 * MS),
    );
    assert_eq!(got, [(0, kb(0, &[A])), (0, kb(0, &[]))]);
}

#[test]
fn a_tap_of_a_claimed_item() {
    // Rule 3.16: the item stays claimed, so the tap outputs only the
    // release-and-press pair.
    let got = go(
        "keymap keys { K0 => t(); _ => B; }",
        "behavior t() { claim A; tap A; match await { release(self) => (); }; }",
        &press_release(10 * MS),
    );
    assert_eq!(
        got,
        [
            (0, kb(0, &[A])),
            (0, kb(0, &[])),
            (0, kb(0, &[A])),
            (10 * MS, kb(0, &[]))
        ]
    );
}

#[test]
fn a_function_taps_for_its_behavior() {
    // The shape of TV 6.20.
    let got = go(
        "keymap keys { K0 => w(); _ => A; }",
        "fn word(a: HostKey, b: HostKey) involves claim { tap a; tap b; }\n\
         behavior w() involves await, claim { match await { release(self) => word(B, C); }; }",
        &press_release(10 * MS),
    );
    assert_eq!(
        got,
        [
            (10 * MS, kb(0, &[B])),
            (10 * MS, kb(0, &[])),
            (10 * MS, kb(0, &[C])),
            (10 * MS, kb(0, &[]))
        ]
    );
}

#[test]
fn a_claim_in_a_function_is_the_behaviors() {
    // Finishing ends the claim (Rule 5.12).
    let got = go(
        "keymap keys { K0 => h(); _ => B; }",
        "fn hold(k: HostKey) involves claim { claim k; }\n\
         behavior h() involves await, claim { hold(A); match await { release(self) => (); }; }",
        &press_release(10 * MS),
    );
    assert_eq!(got, [(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn a_tap_in_an_expression_block() {
    let got = go(
        "keymap keys { K0 => e(); _ => B; }",
        "behavior e() { let n = { tap A; 1; }; }",
        &press_release(10 * MS),
    );
    assert_eq!(got, [(0, kb(0, &[A])), (0, kb(0, &[]))]);
}

#[test]
fn a_tapped_intent() {
    let got = go(
        "keymap keys { K0 => i(); _ => B; }",
        "behavior i() { tap LShift + C; }",
        &press_release(10 * MS),
    );
    assert_eq!(got, [(0, kb(1 << LSHIFT, &[C])), (0, kb(0, &[]))]);
}

#[test]
fn become_starts_the_new_behavior_from_the_press() {
    let got = go(
        "keymap keys { K0 => b(); _ => C; }",
        "behavior b() involves await, claim { match await { press(other _) => become B; }; }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(50 * MS, vec![press(1)]),
            Row::At(60 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(
        got,
        [
            (50 * MS, kb(0, &[B])),
            (50 * MS, kb(0, &[B, C])),
            (60 * MS, kb(0, &[C])),
        ]
    );
}

#[test]
fn become_tap_of_an_item_taps_it() {
    let got = go(
        "keymap keys { K0 => b(); _ => C; }",
        "behavior b() involves await, claim { match await { release(self) => become tap A; }; }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(100 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(100 * MS, kb(0, &[A])), (100 * MS, kb(0, &[]))]);
}

#[test]
fn become_tap_of_a_declared_behavior() {
    let got = go(
        "keymap keys { K0 => b(); _ => C; }",
        "behavior h() involves await, claim { claim A; match await { release(self) => (); }; }\n\
         behavior b() involves await, claim { match await { release(self) => become tap h(); }; }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(100 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(100 * MS, kb(0, &[A])), (100 * MS, kb(0, &[]))]);
}

#[test]
fn a_bootloader_successor_ends_the_run() {
    let got = go(
        "keymap keys { K0 => b(); _ => C; }",
        "behavior b() involves await, system { match await { release(self) => become bootloader(); }; }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(100 * MS, vec![release(0)]),
            Row::At(200 * MS, vec![press(1)]),
        ],
    );
    assert_eq!(got, [(100 * MS, Output::Bootloader)]);
}

#[test]
fn a_key_pattern_over_an_input_source() {
    // `Key(p)` matches a source that is a key, and that key against `p`.
    let got = go(
        "keymap keys { K0 => b(); K1 => b(); _ => C; }",
        "behavior b() involves await, claim {\n\
           match self { Key(K1) => claim B; Key(_) => claim A; _ => (); };\n\
           match await {\n\
             press(other Key(k)) if k == K2 => { take; claim C; match await { release(self) => (); }; };\n\
             release(self) => ();\n\
           };\n\
         }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(10 * MS, vec![press(1)]),
            Row::At(20 * MS, vec![press(2)]),
        ],
    );
    assert_eq!(
        got,
        [
            (0, kb(0, &[A])),
            (10 * MS, kb(0, &[A, B])),
            // K2's press reaches K0's activation first, which takes it.
            (20 * MS, kb(0, &[A, B, C])),
        ]
    );
}

/// Ch. 5's simple tap-hold, which defers (Rules 5.6, 5.13).
const TAP_OR_HOLD: &str = "behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
  match await deferring {\n\
    release(self)   => become tap t;\n\
    after(d) | full => become h;\n\
  };\n\
}";

const LCTRL: u8 = 0;

#[test]
fn a_tap_hold_defers_a_key_pressed_during_its_term() {
    let got = go(
        "keymap keys { K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms); _ => B; }",
        TAP_OR_HOLD,
        &[
            Row::At(0, vec![press(0)]),
            Row::At(50 * MS, vec![press(1)]),
            Row::At(100 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(
        got,
        [
            (100 * MS, kb(0, &[A])),
            (100 * MS, kb(0, &[])),
            (100 * MS, kb(0, &[B])),
        ]
    );
}

#[test]
fn a_permissive_hold() {
    // TV 5.6.
    let got = go(
        "keymap keys { K0 => permissive(tap: A, hold: LShift, term: 200ms); _ => B; }",
        "behavior permissive(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
           match await deferring {\n\
             release(self)                       => become tap t;\n\
             release(deferred) | after(d) | full => become h;\n\
           };\n\
         }",
        &[
            Row::At(0, vec![press(0)]),
            Row::At(50 * MS, vec![press(1)]),
            Row::At(70 * MS, vec![release(1)]),
            Row::At(120 * MS, vec![release(0)]),
        ],
    );
    assert_eq!(
        got,
        [
            (70 * MS, kb(1 << LSHIFT, &[])),
            (70 * MS, kb(1 << LSHIFT, &[B])),
            (70 * MS, kb(1 << LSHIFT, &[])),
            (120 * MS, kb(0, &[])),
        ]
    );
}

#[test]
fn the_deferral_capacity_comes_from_main() {
    // TV 5.15, with the keys of this keyboard.
    let src = program(
        "keymap keys { K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms); K1 => B; K2 => C; _ => D; }",
        TAP_OR_HOLD,
    )
    .replace(
        "main = Firmware { hardware: Pad, keymap: keys };",
        "main = Firmware { hardware: Pad, keymap: keys, deferral_capacity: 2 };",
    );
    let ir = compile(&src);
    assert_eq!(ir.deferral_capacity, 2);
    const D: u8 = 3;
    let got = run(
        &ir,
        &[
            Row::At(0, vec![press(0)]),
            Row::At(10 * MS, vec![press(1)]),
            Row::At(20 * MS, vec![press(2)]),
            Row::At(30 * MS, vec![press(3)]),
        ],
    );
    let ctrl = 1 << LCTRL;
    assert_eq!(
        got,
        [
            (30 * MS, kb(ctrl, &[])),
            (30 * MS, kb(ctrl, &[B])),
            (30 * MS, kb(ctrl, &[B, C])),
            (30 * MS, kb(ctrl, &[B, C, D])),
        ]
    );
}
