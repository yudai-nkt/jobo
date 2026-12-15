//! The keymap, output items as behaviors (Rule 3.7), and bindings
//! (Rule 4.25), end to end.

mod common;

use common::run::{Row, run};
use common::{ORDER_MD, compile, program};
use jobo_runtime::{
    ConsumerReport, Dir, Encoder, HostEvent, HostLed, Input, Key, KeyboardReport, Output, Time,
};

const MS: Time = 1_000;
const A: u8 = 0;
const C: u8 = 2;
const CAPS_LOCK: u8 = 53;
const LCTRL: u8 = 0;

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

fn cc(bits: u64) -> Output {
    Output::Consumer(ConsumerReport(bits))
}

#[test]
fn the_timeline_of_order_md() {
    let k = |i| Key(i);
    let rows = [
        Row::At(0, vec![Input::Press(k(0))]),
        Row::At(30 * MS, vec![Input::Release(k(0))]),
        Row::At(100 * MS, vec![Input::Press(k(1))]),
        Row::At(130 * MS, vec![Input::Release(k(1))]),
        Row::At(200 * MS, vec![Input::Step(Encoder(0), Dir::Cw)]),
        Row::At(250 * MS, vec![Input::Step(Encoder(0), Dir::Ccw)]),
        Row::At(300 * MS, vec![Input::Press(k(4))]),
        Row::At(340 * MS, vec![Input::Release(k(4))]),
        Row::At(400 * MS, vec![Input::Press(k(2))]),
        Row::At(
            405 * MS,
            vec![Input::Host(HostEvent::Led(HostLed::Caps, true))],
        ),
        Row::At(430 * MS, vec![Input::Release(k(2))]),
        Row::At(500 * MS, vec![Input::Press(k(3))]),
    ];
    let got = run(&compile(ORDER_MD), &rows);
    assert_eq!(
        got,
        [
            (0, kb(0, &[A])),
            (30 * MS, kb(0, &[])),
            (100 * MS, kb(1 << LCTRL, &[C])),
            (130 * MS, kb(0, &[])),
            (200 * MS, cc(1 << 0)),
            (200 * MS, cc(0)),
            (250 * MS, cc(1 << 1)),
            (250 * MS, cc(0)),
            (300 * MS, cc(1 << 2)),
            (340 * MS, cc(0)),
            (400 * MS, kb(0, &[CAPS_LOCK])),
            (405 * MS, Output::Indicator { index: 0, on: true }),
            (430 * MS, kb(0, &[])),
            (500 * MS, Output::Bootloader),
        ]
    );
}

#[test]
fn a_grid_in_a_base_block() {
    let src = program(
        "keymap keys(src) = main_keys(src);",
        "base main_keys { grid { A B; C D; }; E0.cw => E; E0.ccw => F; }",
    )
    .replacen("debounce:", "layout { K0 K1; K2 K3; }; debounce:", 1);
    let got = run(&compile(&src), &[Row::At(0, vec![Input::Press(Key(2))])]);
    assert_eq!(got, [(0, kb(0, &[C]))]);
}

/// `bootloader()` in a layer block is `Some` of the behavior that enters
/// the bootloader (Rules 6.9, 8.4): its key enters it.
#[test]
fn bootloader_in_a_layer_block() {
    let src = program(
        "layer boot_keys { K0 => bootloader(); _ => None; }\n\
         behavior nothing() { }\n\
         fn pick(top: Option<Behavior>, rest: Behavior) -> Behavior {\n\
           match top { Some(b) => b; None => rest; };\n\
         }\n\
         keymap keys(src) = pick(boot_keys(src), nothing());",
        "",
    );
    let got = run(&compile(&src), &[Row::At(0, vec![Input::Press(Key(0))])]);
    assert_eq!(got, vec![(0, Output::Bootloader)]);
}
