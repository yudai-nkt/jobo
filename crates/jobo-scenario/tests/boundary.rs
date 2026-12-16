//! Chapter 4's input vectors from physical switch movements: bytecode,
//! the input boundary set up from it, and the runtime (plan 4, Task 4).
//! The run starts at 0 with its first scan; each vector's time 0 is
//! `T0`, 1 ms later, so that its first press is not held at the start
//! (Rule 4.16).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::compile;
use common::physical::{Physical, physical};
use jobo_runtime::{ConsumerReport, HostEvent, HostLed, KeyboardReport, Output, Time};

const T0: Time = 1000;
const A: u8 = 0;
const B: u8 = 1;
const LSHIFT: u8 = 1 << 1;
const VOLUME_UP: u16 = 0;

/// `ms` milliseconds after `T0`, plus `us` µs.
fn at(ms: u64, us: u64) -> Time {
    T0 + ms * 1000 + us
}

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

fn cc(controls: &[u16]) -> Output {
    Output::Consumer(ConsumerReport(controls.iter().fold(0, |r, &c| r | 1 << c)))
}

/// A keyboard with `keys` (in declaration order), encoder `E0` of
/// resolution `resolution`, debounce `debounce`, then `rest`.
fn source(keys: &[&str], resolution: u8, debounce: &str, rest: &str) -> String {
    let wired: String = keys
        .iter()
        .map(|k| format!("{k} = direct(D{}, active: Low); ", &k[1..]))
        .collect();
    format!(
        "import intrinsic.mcu;\n\
         import std.tap_hold.{{tap_or_hold, by_term, hold_on_other_press}};\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D0 = P0; D1 = P1; D10 = P10; D11 = P11; }}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ {wired}}};\n\
           encoder E0 = encoder(a: D10, b: D11, resolution: {resolution});\n\
           debounce: {debounce};\n\
           host: usb();\n\
         }}\n\
         behavior nothing() {{ }}\n\
         {rest}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    )
}

const EAGER: &str = "debounce(press: eager(5ms), release: eager(5ms))";
const DEFERRED_PRESS: &str = "debounce(press: deferred(5ms), release: eager(5ms))";

fn tap_or_hold(debounce: &str) -> String {
    source(
        &["K0", "K1"],
        4,
        debounce,
        "keymap keys { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: by_term); _ => nothing(); }",
    )
}

#[test]
fn tv_4_18_deferred_debounce_keeps_the_timestamp() {
    let ir = compile(&tap_or_hold(DEFERRED_PRESS));
    let got = physical(
        &ir,
        &[],
        &[
            (at(0, 0), Physical::Close(0)),
            (at(198, 0), Physical::Open(0)),
        ],
        at(400, 0),
    );
    assert_eq!(got, [(at(198, 0), kb(0, &[A])), (at(198, 0), kb(0, &[]))]);
}

#[test]
fn tv_4_19_a_timeout_waits_for_the_delivery_bound() {
    let ir = compile(&tap_or_hold(DEFERRED_PRESS));
    let got = physical(
        &ir,
        &[],
        &[
            (at(0, 0), Physical::Close(0)),
            (at(300, 0), Physical::Open(0)),
        ],
        at(400, 0),
    );
    assert_eq!(
        got,
        [(at(200, 0), kb(LSHIFT, &[])), (at(300, 0), kb(0, &[]))]
    );
}

#[test]
fn tv_4_20_a_roll_within_one_scan_reads_as_release_first() {
    // K1 is declared before K0.
    let src = source(
        &["K1", "K0"],
        4,
        EAGER,
        "keymap keys {\n\
           K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: hold_on_other_press);\n\
           K1 => B;\n\
           _ => nothing();\n\
         }",
    );
    let got = physical(
        &compile(&src),
        &[],
        // K1 is key 0 and K0 key 1, in declaration order.
        &[
            (at(0, 0), Physical::Close(1)),
            (at(120, 300), Physical::Close(0)),
            (at(120, 600), Physical::Open(1)),
            (at(180, 0), Physical::Open(0)),
        ],
        at(400, 0),
    );
    assert_eq!(
        got,
        [
            (at(121, 0), kb(0, &[A])),
            (at(121, 0), kb(0, &[])),
            (at(121, 0), kb(0, &[B])),
            (at(180, 0), kb(0, &[])),
        ]
    );
}

#[test]
fn tv_4_21_same_timestamp_order() {
    let src = source(
        &["K0", "K1"],
        1,
        EAGER,
        "keymap keys { K0 => A; K1 => B; E0.cw => VolumeUp; _ => nothing(); }",
    );
    // Clockwise from 00: 10 (resolution 1, one step).
    let got = physical(
        &compile(&src),
        &[],
        &[
            (at(0, 0), Physical::Close(0)),
            (at(9, 500), Physical::Open(0)),
            (at(9, 600), Physical::Phases(0, true, false)),
            (at(9, 700), Physical::Close(1)),
            (
                at(10, 0),
                Physical::Host(HostEvent::Led(HostLed::Caps, true)),
            ),
        ],
        at(50, 0),
    );
    assert_eq!(
        got,
        [
            (at(0, 0), kb(0, &[A])),
            (at(10, 0), kb(0, &[])),
            (at(10, 0), cc(&[VOLUME_UP])),
            (at(10, 0), cc(&[])),
            (at(10, 0), kb(0, &[B])),
        ]
    );
}

#[test]
fn tv_4_22_two_steps_in_one_scan() {
    let src = source(
        &["K0"],
        1,
        EAGER,
        "keymap keys { E0.cw => VolumeUp; _ => nothing(); }",
    );
    let got = physical(
        &compile(&src),
        &[],
        &[
            (at(19, 300), Physical::Phases(0, true, false)),
            (at(19, 600), Physical::Phases(0, true, true)),
        ],
        at(50, 0),
    );
    let pair = [(at(20, 0), cc(&[VOLUME_UP])), (at(20, 0), cc(&[]))];
    assert_eq!(got, [pair, pair].concat());
}

#[test]
fn tv_4_23_missed_changes_never_reverse() {
    let src = source(
        &["K0"],
        4,
        EAGER,
        "keymap keys { E0.cw => VolumeUp; E0.ccw => VolumeDown; _ => nothing(); }",
    );
    let cw = [(true, false), (true, true), (false, true), (false, false)];
    let mut timeline: Vec<(Time, Physical)> = cw
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| (at(2 * i as u64 + 1, 0), Physical::Phases(0, a, b)))
        .collect();
    // Two positions at once: 00 → 11.
    timeline.push((at(11, 0), Physical::Phases(0, true, true)));
    let got = physical(&compile(&src), &[], &timeline, at(50, 0));
    assert_eq!(got, [(at(7, 0), cc(&[VOLUME_UP])), (at(7, 0), cc(&[]))]);
}

#[test]
fn tv_4_25_a_key_held_at_the_start() {
    let src = source(
        &["K0", "K1"],
        4,
        EAGER,
        "keymap keys { K0 => A; K1 => B; _ => nothing(); }",
    );
    let got = physical(
        &compile(&src),
        &[0],
        &[
            (at(30, 0), Physical::Close(1)),
            (at(40, 0), Physical::Open(1)),
            (at(60, 0), Physical::Open(0)),
            (at(100, 0), Physical::Close(0)),
            (at(150, 0), Physical::Open(0)),
        ],
        at(200, 0),
    );
    assert_eq!(
        got,
        [
            (at(30, 0), kb(0, &[B])),
            (at(40, 0), kb(0, &[])),
            (at(100, 0), kb(0, &[A])),
            (at(150, 0), kb(0, &[])),
        ]
    );
}
