//! The standard library's tap-hold (Rules 9.5–9.7), with the modules
//! as `std/` holds them (plan 3d).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_sema::{Modules, check};

const STD: [(&str, &str); 2] = [
    ("std.tap_hold", include_str!("../../../std/tap_hold.jobo")),
    ("std.behaviors", include_str!("../../../std/behaviors.jobo")),
];

const PRE: &str = "import intrinsic.mcu;\n\
import std.tap_hold.{tap_or_hold, by_term, permissive, chordal, first_decided, Observation, Verdict, Hand};\n\
import std.behaviors.{linger, noop};\n\
board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; D4 = P4; }; }\n\
hardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); K2 = direct(D4, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\n";

const MAIN: &str = "main = Firmware { hardware: Pad, keymap: keys };\n";

/// The codes of the program made of `body`, and the line of each.
fn found(body: &str) -> Vec<(usize, &'static str)> {
    let src = format!("{PRE}{body}{MAIN}");
    let a = check(&src, &Modules(&STD));
    let first = PRE.lines().count() + 1;
    a.lines(&src)
        .into_iter()
        .map(|l| {
            (
                src[..l.span.start as usize].lines().count().max(1) - first + 1,
                l.code,
            )
        })
        .collect()
}

#[test]
#[ignore = "plan 3d, Task 3: imported functions as values are lowered"]
fn a_tap_or_hold_key() {
    let body = "keymap keys { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: by_term); _ => B; }\n";
    assert_eq!(found(body), []);
}

const HOME_ROW: &str = "fn hand(k: PhysicalKey) -> Hand { match k { K0 | K1 => LeftHand; _ => RightHand; }; }\n\
fn home_row(me: InputSource, o: Observation) -> Verdict { first_decided(chordal(hand, me, o), permissive(me, o)); }\n";

#[test]
fn home_row_types() {
    let body = format!(
        "{HOME_ROW}keymap keys {{ K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: home_row); _ => B; }}\n"
    );
    assert_eq!(found(&body), []);
}

#[test]
fn observation_carries_the_program_input_source() {
    // Review Focus 2 of plan 3d.
    let body = "fn f(me: InputSource, o: Observation) -> Verdict { match o { OtherPressed(Key(K1)) => Held; _ => Undecided; }; }\n\
keymap keys { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: f); _ => B; }\n";
    assert_eq!(found(body), []);
}

#[test]
fn a_decision_function_that_writes() {
    // TV 9.19.
    let body = "state seen: Bool = false;\n\
fn noting(me: InputSource, o: Observation) -> Verdict involves writes { seen := true; by_term(me, o); }\n\
keymap keys { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: noting); _ => B; }\n";
    assert_eq!(found(body), [(3, "effect_not_allowed_here")]);
}

#[test]
fn a_decision_function_of_the_wrong_type() {
    // TV 9.20.
    let body = "fn yes(me: InputSource, o: Observation) -> Bool { true; }\n\
keymap keys { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: yes); _ => B; }\n";
    assert_eq!(found(body), [(2, "type_mismatch")]);
}

#[test]
fn a_behavior_as_now() {
    // TV 9.27, with `noop()` for the layer toggle.
    let body = "keymap keys { K0 => linger(now: noop(), retap: B, otherwise: noop(), window: 200ms); _ => B; }\n";
    assert_eq!(found(body), [(1, "type_mismatch")]);
}

#[test]
#[ignore = "plan 3d, Task 3: imported functions as values are lowered"]
fn linger_steps() {
    let body = "keymap keys {\n\
  K0 => tap_or_hold(\n\
          tap: linger(now: None, otherwise: Escape, window: 200ms,\n\
                      retap: tap_or_hold(\n\
                        tap: linger(now: None, otherwise: CapsLock, window: 200ms, retap: noop()),\n\
                        hold: LGui, term: 200ms, decide: by_term)),\n\
          hold: LCtrl, term: 200ms, decide: by_term);\n\
  K1 => linger(now: Backspace, retap: LCtrl + Backspace, otherwise: noop(), window: 200ms);\n\
  _ => B;\n\
}\n";
    assert_eq!(found(body), []);
}

#[test]
fn no_program_keyset() {
    // Review Focus 5 of plan 3d: without `main`, the same codes as
    // without the import, and no panic.
    let with = "import std.tap_hold.{tap_or_hold, by_term};\nconst T = tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: by_term);\n";
    let without = "const T = A;\n";
    let codes = |src: &str| -> Vec<&'static str> {
        check(src, &Modules(&STD))
            .lines(src)
            .into_iter()
            .map(|l| l.code)
            .collect()
    };
    assert_eq!(codes(with), codes(without));
}
