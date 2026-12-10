//! The keymap, output items as behaviors (Rule 3.7), and bindings
//! (Rule 4.25), end to end.

mod common;

use common::run::{Row, run};
use common::{compile, program};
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

/// The program of `docs/implementation/order.md`'s step 1, with the
/// board its hardware names.
const ORDER_MD: &str = "import intrinsic.mcu;\n\
board VirtualBoard {\n\
  mcu: mcu.Virtual;\n\
  pins { D0 = P0; D1 = P1; D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6; D7 = P7; D8 = P8; D9 = P9; };\n\
}\n\
hardware Pad {\n\
  board: VirtualBoard;\n\
  keys {\n\
    K0 = direct(D2, active: Low);\n\
    K1 = direct(D3, active: Low);\n\
    K2 = direct(D4, active: Low);\n\
    K3 = direct(D5, active: Low);\n\
    KE = direct(D8, active: Low);\n\
  };\n\
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);\n\
  indicator CapsInd = led(D9, lit: High);\n\
  layout {\n\
    K0 K1 KE;\n\
    K2 K3 _;\n\
  };\n\
  debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
  host: usb();\n\
}\n\
bind CapsInd = host.caps_lock;\n\
keymap keys {\n\
  K0     => A;\n\
  K1     => LCtrl + C;\n\
  K2     => CapsLock;\n\
  K3     => bootloader();\n\
  KE     => Mute;\n\
  E0.cw  => VolumeUp;\n\
  E0.ccw => VolumeDown;\n\
}\n\
main = Firmware { hardware: Pad, keymap: keys };\n";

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
