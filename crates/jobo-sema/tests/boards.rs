//! Boards for the device back end (plan 6a): the `nRF52840` MCU, the
//! module `intrinsic.boot` and a board's `bootloader:` (Rule 10.10).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

/// The codes of every diagnostic of `src`, with the text each points at.
fn found(src: &str) -> Vec<(&'static str, String)> {
    let a = check(src);
    assert!(a.syntax.is_empty(), "syntax errors: {:?}", a.lines(src));
    a.lines(src)
        .into_iter()
        .map(|l| {
            (
                l.code,
                src[l.span.start as usize..l.span.end as usize].to_string(),
            )
        })
        .collect()
}

/// A board on `nRF52840` whose printed name `D6` is `pin`, and a key on
/// `D6`, with `extra` in the board.
fn nrf(pin: &str, extra: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         import intrinsic.boot;\n\
         board Bd {{ mcu: mcu.nRF52840; {extra} pins {{ D0 = P0_02; D6 = {pin}; }}; }}\n\
         hardware Pad {{ board: Bd; keys {{ K0 = direct(D6, active: Low); }}; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }}\n\
         keymap keys {{ K0 => A; }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    )
}

#[test]
fn nrf52840_pins_are_named_by_port() {
    assert_eq!(found(&nrf("P1_11", "")), []);
    for bad in ["P0_2", "P0_32", "P1_16", "P2_00", "P02", "P0_002"] {
        let codes = found(&nrf(bad, ""));
        assert!(
            codes.iter().any(|(c, t)| *c == "unknown_pin" && t == bad),
            "{bad}: {codes:?}"
        );
    }
    let codes = found(&nrf("P0_18", ""));
    assert!(
        codes.iter().any(|(c, _)| *c == "reserved_pin"),
        "P0_18: {codes:?}"
    );
}

#[test]
fn virtual_keeps_flat_names() {
    let src = |pin: &str| {
        format!(
            "import intrinsic.mcu;\n\
             board Bd {{ mcu: mcu.Virtual; pins {{ D6 = {pin}; }}; }}\n\
             hardware Pad {{ board: Bd; keys {{ K0 = direct(D6, active: Low); }}; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }}\n\
             keymap keys {{ K0 => A; }}\n\
             main = Firmware {{ hardware: Pad, keymap: keys }};\n"
        )
    };
    assert_eq!(found(&src("P2")), []);
    let codes = found(&src("P0_02"));
    assert!(
        codes
            .iter()
            .any(|(c, t)| *c == "unknown_pin" && t == "P0_02"),
        "{codes:?}"
    );
}

#[test]
fn a_board_names_its_bootloader() {
    assert_eq!(found(&nrf("P1_11", "bootloader: boot.adafruit_nrf52;")), []);
    // TV 10.34.
    let codes = found(&nrf("P1_11", "bootloader: boot.Absent;"));
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert_eq!(codes[0].1, "boot.Absent");
    let codes = found(&nrf("P1_11", "bootloader: P2;"));
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert_eq!(codes[0].1, "P2");
    let codes = found(&nrf(
        "P1_11",
        "bootloader: boot.adafruit_nrf52; bootloader: boot.adafruit_nrf52;",
    ));
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert_eq!(codes[0].0, "duplicate_setting");
}
