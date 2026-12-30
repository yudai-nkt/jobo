//! Compiling a test program to the IR.
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_sema::Modules;

pub const STD: &[(&str, &str)] = &[
    (
        "std.behaviors",
        include_str!("../../../../../std/behaviors.jobo"),
    ),
    (
        "std.tap_hold",
        include_str!("../../../../../std/tap_hold.jobo"),
    ),
    (
        "std.overrides",
        include_str!("../../../../../std/overrides.jobo"),
    ),
    ("std.us", include_str!("../../../../../std/us.jobo")),
    ("std.jis", include_str!("../../../../../std/jis.jobo")),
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

/// The analysis of `src`, which must be accepted.
pub fn analysis(src: &str) -> jobo_sema::Analysis {
    let a = jobo_sema::check(src, &Modules(STD));
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    a
}

/// The IR and the symbols of `src`, which must be accepted.
pub fn compile_with_symbols(src: &str) -> (jobo_ir::Program, jobo_ir::Symbols) {
    let a = jobo_sema::check(src, &Modules(STD));
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    (
        a.ir.expect("an accepted entry module has an IR"),
        a.symbols.expect("and its symbols"),
    )
}

/// The index of the function named `name` in the program `src`.
pub fn func(src: &str, name: &str) -> u32 {
    let (_, symbols) = compile_with_symbols(src);
    symbols
        .functions
        .iter()
        .position(|f| f == name)
        .expect("a function of that name") as u32
}

pub mod host;
pub mod physical;
pub mod run;

/// The program of `docs/implementation/order.md`'s step 1, with the
/// board its hardware names.
pub const ORDER_MD: &str = "import intrinsic.mcu;\n\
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

/// The start of a test program: `import intrinsic.mcu;`, a board, and a
/// keyboard `Pad` of `keys` direct keys `K0`, `K1`, …, key `Kn` on pin
/// `Dn`. Further imports go before it. Test files that assert the line
/// numbers of diagnostics keep their own preludes, so that their
/// expected lines stay put.
pub fn keyboard(keys: usize) -> String {
    let mut pins = String::new();
    let mut wired = String::new();
    for i in 0..keys {
        pins.push_str(&format!("D{i} = P{i}; "));
        wired.push_str(&format!("K{i} = direct(D{i}, active: Low); "));
    }
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ {pins}}}; }}\n\
         hardware Pad {{ board: Bd; keys {{ {wired}}}; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }}\n"
    )
}
