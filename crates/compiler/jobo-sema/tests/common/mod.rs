//! The standard library as the tests' loader gives it.
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_sema::{Analysis, Modules};

/// The modules of the top-level `std/` directory.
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
    (
        "std.boards.xiao_nrf52840",
        include_str!("../../../../../std/boards/xiao_nrf52840.jobo"),
    ),
];

/// Checks `src` with the standard library available.
pub fn check(src: &str) -> Analysis {
    jobo_sema::check(src, &Modules(STD))
}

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
