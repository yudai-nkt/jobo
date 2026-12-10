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
