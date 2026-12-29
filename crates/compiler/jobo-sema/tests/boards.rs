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

/// Six direct keys on `D0`–`D5` of the XIAO and an indicator on its red
/// LED (`P0_26`, an on-board part): the shape of the owner's Nape.
pub const NAPE: &str = "import std.boards.xiao_nrf52840.{XiaoNrf52840};\n\
    hardware Nape {\n\
      board: XiaoNrf52840;\n\
      keys { K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); K2 = direct(D2, active: Low);\n\
             K3 = direct(D3, active: Low); K4 = direct(D4, active: Low); K5 = direct(D5, active: Low); };\n\
      indicator CapsInd = led(P0_26, lit: Low);\n\
      debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
      host: usb();\n\
    }\n\
    keymap keys { K0 => A; K1 => B; K2 => C; K3 => D; K4 => E; K5 => F; }\n\
    bind CapsInd = host.caps_lock;\n\
    main = Firmware { hardware: Nape, keymap: keys };\n";

#[test]
fn an_imported_board_is_used() {
    let codes = found(NAPE);
    assert!(
        codes.iter().all(|(c, _)| *c == "on_board_part"),
        "{codes:?}"
    );
    assert!(check(NAPE).ir.is_some());
}

#[test]
fn an_imported_board_reserves_its_pins() {
    let src = NAPE.replace("direct(D5, active: Low)", "direct(P0_20, active: Low)");
    let codes = found(&src);
    assert!(
        codes
            .iter()
            .any(|(c, t)| *c == "reserved_pin" && t == "P0_20"),
        "{codes:?}"
    );
}

/// A module exporting a connector and a board on `nRF52840` that
/// implements it.
const PARTS: &str = "import intrinsic.mcu;\n\
    export connector Two { positions { a: Io; b: Io; gnd: Ground; }; }\n\
    export board TwoBoard implements Two {\n\
      mcu: mcu.nRF52840;\n\
      pins { D0 = P0_02; D1 = P0_03; };\n\
      Two { a = D0; b = P0_20; };\n\
      reserved: [P0_20];\n\
    }\n";

#[test]
fn an_imported_board_chosen_in_main() {
    let mut modules: Vec<(&str, &str)> = common::STD.to_vec();
    modules.push(("std.parts", PARTS));
    let src = "import std.parts.{Two, TwoBoard};\n\
        hardware Pad {\n\
          board: AnyBoardWith(Two);\n\
          keys { K0 = direct(Two.a, active: Low); K1 = direct(Two.b, active: Low); };\n\
          debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
          host: usb();\n\
        }\n\
        keymap keys { K0 => A; K1 => B; }\n\
        main = Firmware { hardware: Pad, keymap: keys, board: TwoBoard };\n";
    let a = jobo_sema::check(src, &jobo_sema::Modules(&modules));
    let codes: Vec<_> = a
        .lines(src)
        .into_iter()
        .map(|l| {
            (
                l.code,
                src[l.span.start as usize..l.span.end as usize].to_string(),
            )
        })
        .collect();
    // Position `b` is the board's reserved `P0_20`: found when `main`
    // names the board, at the key that uses it (Rule 10.10).
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert_eq!(codes[0].0, "reserved_pin", "{codes:?}");
    assert_eq!(codes[0].1, "Two.b", "{codes:?}");
}

#[test]
fn pins_and_the_target_are_lowered() {
    use jobo_ir::{IndicatorPin, KeyWiring};
    let ir = check(NAPE).ir.expect("lowered");
    assert_eq!(ir.target.words(), (1, 1));
    // D0–D5 are P0_02, P0_03, P0_28, P0_29, P0_04, P0_05.
    let pins: Vec<KeyWiring> = [2, 3, 28, 29, 4, 5]
        .into_iter()
        .map(|pin| KeyWiring::Direct {
            pin,
            active_high: false,
        })
        .collect();
    assert_eq!(ir.hardware.keys_wiring, pins);
    assert_eq!(
        ir.hardware.indicators,
        [IndicatorPin {
            pin: 26,
            lit_high: false
        }]
    );
    let virt = check(
        &nrf("P1_11", "")
            .replace("mcu.nRF52840", "mcu.Virtual")
            .replace("P0_02", "P2")
            .replace("P1_11", "P3"),
    )
    .ir
    .expect("lowered");
    assert_eq!(virt.target.words(), (0, 0));
    assert_eq!(
        virt.hardware.keys_wiring,
        [KeyWiring::Direct {
            pin: 3,
            active_high: false
        }]
    );
}

#[test]
fn pins_through_a_board_chosen_in_main() {
    use jobo_ir::KeyWiring;
    let mut modules: Vec<(&str, &str)> = common::STD.to_vec();
    let parts = PARTS.replace("b = P0_20; };\\n", "b = P1_03; };\\n");
    let parts = parts.replace("Two { a = D0; b = P0_20; };", "Two { a = D0; b = P1_03; };");
    modules.push(("std.parts", &parts));
    let src = "import std.parts.{Two, TwoBoard};\n\
        hardware Pad {\n\
          board: AnyBoardWith(Two);\n\
          keys { K0 = direct(Two.b, active: High); K1 = direct(Two.a, active: Low); };\n\
          debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
          host: usb();\n\
        }\n\
        keymap keys { K0 => A; K1 => B; }\n\
        main = Firmware { hardware: Pad, keymap: keys, board: TwoBoard };\n";
    let a = jobo_sema::check(src, &jobo_sema::Modules(&modules));
    let ir = a.ir.expect("lowered");
    assert_eq!(ir.target.words(), (1, 0));
    assert_eq!(
        ir.hardware.keys_wiring,
        [
            KeyWiring::Direct {
                pin: 35,
                active_high: true
            },
            KeyWiring::Direct {
                pin: 2,
                active_high: false
            }
        ]
    );
}

#[test]
fn a_module_imported_twice_is_one_module() {
    let mut modules: Vec<(&str, &str)> = common::STD.to_vec();
    modules.push(("std.parts", PARTS));
    let src = "import std.parts.{TwoBoard};\n\
        import std.parts.{Two};\n\
        hardware Pad {\n\
          board: AnyBoardWith(Two);\n\
          keys { K0 = direct(Two.a, active: Low); };\n\
          debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
          host: usb();\n\
        }\n\
        keymap keys { K0 => A; }\n\
        main = Firmware { hardware: Pad, keymap: keys, board: TwoBoard };\n";
    let a = jobo_sema::check(src, &jobo_sema::Modules(&modules));
    assert_eq!(
        a.lines(src).iter().map(|l| l.code).collect::<Vec<_>>(),
        Vec::<&str>::new()
    );
}
