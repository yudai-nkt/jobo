//! Compiling a test program to the IR.
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_sema::Modules;

pub const STD: &[(&str, &str)] = &[
    (
        "std.behaviors",
        include_str!("../../../../std/behaviors.jobo"),
    ),
    (
        "std.tap_hold",
        include_str!("../../../../std/tap_hold.jobo"),
    ),
    (
        "std.overrides",
        include_str!("../../../../std/overrides.jobo"),
    ),
    ("std.us", include_str!("../../../../std/us.jobo")),
    ("std.jis", include_str!("../../../../std/jis.jobo")),
];

/// A keyboard of keys K0–K3, encoder E0 and indicator CapsInd bound to
/// Caps Lock, with keymap `keymap` unless `rest` declares one.
pub fn program(keymap: &str, rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D0 = P0; D1 = P1; D2 = P2; D3 = P3; D6 = P6; D7 = P7; D9 = P9; }}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); K2 = direct(D2, active: Low); K3 = direct(D3, active: Low); }};\n\
           encoder E0 = encoder(a: D6, b: D7, resolution: 4);\n\
           indicator CapsInd = led(D9, lit: High);\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
           host: usb();\n\
         }}\n\
         bind CapsInd = host.caps_lock;\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n\
         {keymap}\n\
         {rest}\n"
    )
}

/// The IR of `src`, which must be accepted.
pub fn compile(src: &str) -> jobo_ir::Program {
    let a = jobo_sema::check(src, &Modules(STD));
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    a.ir.expect("an accepted entry module has an IR")
}

/// The index of the function named `name`.
pub fn func(ir: &jobo_ir::Program, name: &str) -> u32 {
    ir.functions
        .iter()
        .position(|f| f.name == name)
        .expect("a function of that name") as u32
}

pub mod run;
