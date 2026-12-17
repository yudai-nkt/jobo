//! The hardware layer (ch. 4): the MCU, boards, connectors and hardware
//! declarations, against the default board of ch. 4's test vectors.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

/// The (line, code) of every diagnostic of `src`.
fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(
        a.syntax.is_empty(),
        "syntax errors in {src:?}: {:?}",
        a.lines(src)
    );
    a.lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect()
}

/// The connectors of ch. 4's test vectors (lines 2 and 3).
const CONNECTORS: &str = "import intrinsic.mcu;\n\
    connector FootprintX { positions { p0: Io; p1: Io; p2: Io; p3: Io; p4: Io; p5: Io; p6: Io; vcc: Power; gnd: Ground; }; }\n\
    connector FootprintY { positions { p0: Io; p1: Io; vcc: Power; gnd: Ground; }; }\n";

/// The default board's body: `Virtual`, printed names `D0`–`D20` on
/// `P0`–`P20`, `FootprintX`'s `pN` on `DN`, and an LED on `P21`.
fn board_body() -> String {
    let mut s = String::from("  mcu: mcu.Virtual;\n  pins {");
    for i in 0..=20 {
        s.push_str(&format!(" D{i} = P{i};"));
    }
    s.push_str(" };\n  FootprintX {");
    for i in 0..=6 {
        s.push_str(&format!(" p{i} = D{i};"));
    }
    s.push_str(" };\n  parts { Led = P21; };\n");
    s
}

/// The connectors and the default board, with `edit` applied to the
/// board's body; the board starts at line 4, its first part at line 5.
fn with_board(edit: &dyn Fn(String) -> String) -> String {
    let mut s = String::from(CONNECTORS);
    s.push_str("board VirtualBoard implements FootprintX {\n");
    s.push_str(&edit(board_body()));
    s.push_str("}\n");
    s
}

#[test]
fn the_default_board_lowers() {
    assert_eq!(found(&with_board(&|b| b)), []);
}

#[test]
fn a_printed_name_on_a_pin_the_mcu_does_not_have() {
    // `Virtual` has `P0`–`P29` (Rule 10.10).
    let src = with_board(&|b| b.replace("D20 = P20;", "D20 = P30;"));
    assert_eq!(found(&src), [(6, "unknown_pin")]);
}

#[test]
fn a_board_names_its_mcu() {
    let src = with_board(&|b| b.replace("  mcu: mcu.Virtual;\n", ""));
    assert_eq!(found(&src), [(4, "missing_setting")]);
    let src = with_board(&|b| b.replace("mcu.Virtual", "3"));
    assert_eq!(found(&src), [(5, "not_a")]);
}

#[test]
fn a_board_maps_every_general_purpose_position() {
    let src = with_board(&|b| b.replace(" p3 = D3;", ""));
    assert_eq!(found(&src), [(4, "unmapped_position")]);
    // Power and ground positions are not mapped.
    let src = with_board(&|b| b.replace(" p6 = D6;", " p6 = D6; vcc = D7;"));
    assert_eq!(found(&src), [(7, "unknown_setting")]);
}

#[test]
fn on_board_parts_are_wired_to_pins() {
    let src = with_board(&|b| b.replace("Led = P21;", "Led = Q1;"));
    assert_eq!(found(&src), [(8, "unknown_pin")]);
}

#[test]
fn a_board_implements_connectors_only() {
    let src = CONNECTORS.to_string() + "const C = 1;\nboard B implements C { mcu: mcu.Virtual; }\n";
    assert_eq!(found(&src), [(5, "not_a")]);
}

const DEBOUNCE: &str = "  debounce: debounce(press: eager(5ms), release: eager(5ms));\n";

/// The connectors, the default board (with `edit`) and `hardware Pad`
/// with `parts`, one per line from line 12, then `debounce` and
/// `host: usb();`.
fn with_parts(edit: &dyn Fn(String) -> String, parts: &[&str], debounce: &str) -> String {
    let mut s = with_board(edit);
    s.push_str("hardware Pad {\n  board: VirtualBoard;\n");
    for p in parts {
        s.push_str("  ");
        s.push_str(p);
        s.push('\n');
    }
    s.push_str(debounce);
    s.push_str("  host: usb();\n}\n");
    s
}

fn hw(parts: &[&str]) -> String {
    with_parts(&|b| b, parts, DEBOUNCE)
}

#[test]
fn tv_4_1_a_small_macropad() {
    let src = hw(&[
        "keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); K2 = direct(D4, active: Low); K3 = direct(D5, active: Low); KE = direct(D8, active: Low); };",
        "encoder E0 = encoder(a: D6, b: D7, resolution: 4);",
        "indicator CapsInd = led(D9, lit: High);",
        "layout { K0 K1 KE; K2 K3 _; };",
    ]);
    assert_eq!(found(&src), []);
}

#[test]
fn tv_4_2_one_pin_two_uses() {
    let src = hw(&[
        "keys { K0 = direct(D2, active: Low); };",
        "indicator I0 = led(D2, lit: High);",
    ]);
    assert_eq!(found(&src), [(13, "pin_used_twice")]);
}

#[test]
fn tv_4_3_a_missing_pin_and_a_reserved_pin() {
    let src = hw(&[
        "keys {",
        "K0 = direct(P31, active: Low);",
        "K1 = direct(P24, active: Low);",
        "};",
    ]);
    assert_eq!(found(&src), [(13, "unknown_pin"), (14, "reserved_pin")]);
}

#[test]
fn tv_4_4_two_names_for_one_pin() {
    let src = hw(&[
        "keys {",
        "K0 = direct(D3, active: Low);",
        "K1 = direct(FootprintX.p3, active: Low);",
        "};",
    ]);
    assert_eq!(found(&src), [(14, "pin_used_twice")]);
}

#[test]
fn tv_4_5_a_connector_the_board_does_not_implement() {
    let src = hw(&["keys { K0 = direct(FootprintY.p1, active: Low); };"]);
    assert_eq!(found(&src), [(12, "connector_not_implemented")]);
}

#[test]
fn tv_4_6_a_key_on_an_on_board_part() {
    let src = hw(&["keys { K0 = direct(P21, active: Low); };"]);
    assert_eq!(found(&src), [(12, "on_board_part")]);
    let a = check(&src);
    assert!(a.is_accepted(), "a warning only");
    // An indicator on the LED's pin is what the pin is for.
    let src = hw(&[
        "keys { K0 = direct(D2, active: Low); };",
        "indicator I0 = led(P21, lit: High);",
    ]);
    assert_eq!(found(&src), []);
}

#[test]
fn tv_4_12_encoder_resolution() {
    let src = hw(&["encoder E0 = encoder(a: D6, b: D7, resolution: 3);"]);
    assert_eq!(found(&src), [(12, "bad_resolution")]);
    let src = hw(&["encoder E0 = encoder(a: D6, b: D7, resolution: 2, reversed: true);"]);
    assert_eq!(found(&src), []);
    // An encoder has no debounce setting (Rule 4.9).
    let src = hw(&[
        "encoder E0 = encoder(a: D6, b: D7, resolution: 4, debounce: debounce(press: eager(5ms), release: eager(5ms)));",
    ]);
    assert_eq!(found(&src), [(12, "unknown_argument")]);
}

const DEFERRED: &str = "  debounce: debounce(press: deferred(5ms), release: eager(5ms));\n";

#[test]
fn tv_4_13_delivery_bound_below_the_computed_one() {
    let keys = "keys { K0 = direct(D2, active: Low); };";
    let src = with_parts(&|b| b, &[keys, "latency: 2ms;"], DEFERRED);
    assert_eq!(found(&src), [(13, "latency_below_bound")]);
    let src = with_parts(&|b| b, &[keys, "latency: 20ms;"], DEFERRED);
    assert_eq!(found(&src), []);
    // The least bound is the scan period plus 5 ms: 6 ms.
    let src = with_parts(&|b| b, &[keys, "latency: 6ms;"], DEFERRED);
    assert_eq!(found(&src), []);
    // With eager debounce, it is the scan period, 1 ms.
    assert_eq!(found(&hw(&[keys, "latency: 1ms;"])), []);
}

#[test]
fn a_key_override_counts_toward_the_least_bound() {
    let key = "keys { K0 = direct(D2, active: Low, debounce: debounce(press: eager(5ms), release: deferred(8ms))); };";
    assert_eq!(
        found(&hw(&[key, "latency: 8ms;"])),
        [(13, "latency_below_bound")]
    );
    assert_eq!(found(&hw(&[key, "latency: 9ms;"])), []);
}

#[test]
fn tv_4_36_a_position_that_is_not_general_purpose() {
    let src = hw(&["keys { K0 = direct(FootprintX.vcc, active: Low); };"]);
    assert_eq!(found(&src), [(12, "not_general_purpose")]);
}

#[test]
fn one_mistake_one_error() {
    // Review Focus 1.
    let src = hw(&["keys { K0 = direct(Q7, active: Low); K1 = direct(D2, active: Low); };"]);
    assert_eq!(found(&src), [(12, "unknown_pin")]);
    let src = hw(&["keys { K0 = direct(D2, active: Low); };", "colour: 3;"]);
    assert_eq!(found(&src), [(13, "unknown_setting")]);
}

#[test]
fn constants_in_hardware_values() {
    // Review Focus 2.
    let deb = "  debounce: debounce(press: deferred(Deb), release: eager(Deb));\n";
    let src = |latency: &str| {
        let mut s = with_parts(
            &|b| b,
            &["keys { K0 = direct(D2, active: Low); };", latency],
            deb,
        );
        s.push_str("const Deb = 5ms;\n");
        s
    };
    assert_eq!(found(&src("latency: 5ms;")), [(13, "latency_below_bound")]);
    assert_eq!(found(&src("latency: 6ms;")), []);
}

#[test]
fn a_pin_the_board_reserves() {
    // Review Focus 5.
    let src = with_parts(
        &|b| b.replace("  parts", "  reserved: [P10];\n  parts"),
        &["keys { K0 = direct(D10, active: Low); };"],
        DEBOUNCE,
    );
    assert_eq!(found(&src), [(13, "reserved_pin")]);
}

#[test]
fn required_settings() {
    let keys = ["keys { K0 = direct(D2, active: Low); };"];
    assert_eq!(
        found(&with_parts(&|b| b, &keys, "")),
        [(10, "missing_setting")]
    );
    let src = hw(&keys).replace("  host: usb();\n", "");
    assert_eq!(found(&src), [(10, "missing_setting")]);
    let src = hw(&keys).replace("  board: VirtualBoard;\n", "");
    assert_eq!(found(&src), [(10, "missing_setting")]);
}

#[test]
fn the_host_connections_options() {
    // Rules 4.21, 4.22, 11.20 (#42).
    let with = |usb: &str| hw(&["keys { K0 = direct(D2, active: Low); };"]).replace("usb()", usb);
    assert_eq!(found(&with("usb(remote_wakeup: true, capacity: 6)")), []);
    assert_eq!(found(&with("usb(capacity: 1)")), []);
    assert_eq!(found(&with("usb(capacity: 0)")), [(14, "bad_capacity")]);
    assert_eq!(found(&with("usb(remote_wakeup: 1)")), [(14, "not_a")]);
    assert_eq!(found(&with("usb(color: 1)")), [(14, "unknown_argument")]);
}

const MX: &str = "matrix Mx = matrix(rows: [D0, D1], cols: [D2, D3], diodes: ColToRow);";

#[test]
fn tv_4_7_duplicate_names_and_wiring() {
    let src = hw(&[
        MX,
        "keys {",
        "K0 = Mx(D0, D2);",
        "K0 = Mx(D1, D3);",
        "K1 = Mx(D0, D2);",
        "};",
    ]);
    assert_eq!(
        found(&src),
        [(15, "duplicate_name"), (16, "duplicate_wiring")]
    );
}

#[test]
fn tv_4_8_a_matrix_key_between_two_row_pins() {
    let src = hw(&[MX, "keys { K0 = Mx(D0, D1); };"]);
    assert_eq!(found(&src), [(13, "not_row_and_column")]);
}

#[test]
fn tv_4_9_duplex_matrix() {
    let duplex = "matrix Mx = matrix(rows: [D0], cols: [D2], diodes: PerKey);";
    let src = hw(&[
        duplex,
        "keys {",
        "K0 = Mx(D0, D2, RowToCol);",
        "K1 = Mx(D0, D2, ColToRow);",
        "};",
    ]);
    assert_eq!(found(&src), []);
    let src = hw(&[
        duplex,
        "keys {",
        "K0 = Mx(D0, D2, RowToCol);",
        "K1 = Mx(D0, D2, RowToCol);",
        "};",
    ]);
    assert_eq!(found(&src), [(15, "duplicate_wiring")]);
    // A duplex key states its direction; another key does not.
    assert_eq!(
        found(&hw(&[duplex, "keys { K0 = Mx(D0, D2); };"])),
        [(13, "direction_required")]
    );
    assert_eq!(
        found(&hw(&[MX, "keys { K0 = Mx(D0, D2, RowToCol); };"])),
        [(13, "direction_not_allowed")]
    );
}

#[test]
fn tv_4_11_the_only_layout_misses_a_key() {
    let src = hw(&[
        "keys { K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); K2 = direct(D2, active: Low); };",
        "layout {",
        "K0 K1 _;",
        "K1 K9;",
        "};",
    ]);
    assert_eq!(
        found(&src),
        [
            (12, "missing_from_layouts"),
            (15, "layout_cell"),
            (15, "layout_cell")
        ]
    );
}

#[test]
fn tv_4_17_an_extra_direct_pin_key_next_to_a_matrix() {
    let src = hw(&[
        "matrix Mx = matrix(rows: [D0, D1], cols: [D2, D3, D4], diodes: ColToRow);",
        "keys {",
        "Mx {",
        "K00 K01 K02;",
        "K10 K11 K12;",
        "};",
        "Kx = direct(D9, active: Low);",
        "};",
    ]);
    assert_eq!(found(&src), []);
}

#[test]
fn tv_4_42_layout_names() {
    let keys = "keys { K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); };";
    let src = hw(&[keys, "layout { K0 K1; };", "layout split { K0 _ K1; };"]);
    assert_eq!(found(&src), [(13, "unnamed_layout")]);
    let src = hw(&[
        keys,
        "layout wide { K0 K1; };",
        "layout split { K0 _ K1; };",
    ]);
    assert_eq!(found(&src), []);
    let src = hw(&[
        keys,
        "layout split { K0 K1; };",
        "layout split { K0 _ K1; };",
    ]);
    assert_eq!(found(&src), [(14, "duplicate_name")]);
    assert_eq!(found(&hw(&[keys, "layout { K0 K1; };"])), []);
}

#[test]
fn the_matrix_grid_shorthand_follows_the_pins() {
    // Review Focus 4: row i is row pin i, cell j column pin j.
    let one_row = "matrix Mx = matrix(rows: [D0], cols: [D2, D3], diodes: ColToRow);";
    let src = hw(&[
        one_row, "keys {", "Mx {", "K00 K01;", "K10 K11;", "};", "};",
    ]);
    assert_eq!(found(&src), [(16, "matrix_grid_shape")]);
    let src = hw(&[one_row, "keys {", "Mx {", "K00 K01 K02;", "};", "};"]);
    assert_eq!(found(&src), [(15, "matrix_grid_shape")]);
    // A gap wires nothing.
    let src = hw(&[one_row, "keys {", "Mx {", "K00 _;", "};", "};"]);
    assert_eq!(found(&src), []);
    // A duplex matrix's keys state directions, which the shorthand cannot.
    let duplex = "matrix Mx = matrix(rows: [D0], cols: [D2, D3], diodes: PerKey);";
    let src = hw(&[duplex, "keys {", "Mx {", "K00 K01;", "};", "};"]);
    assert_eq!(found(&src), [(14, "direction_required")]);
}

#[test]
fn a_pin_of_two_matrices() {
    let src = hw(&[
        "matrix A = matrix(rows: [D0], cols: [D1], diodes: ColToRow);",
        "matrix B = matrix(rows: [D2], cols: [D0], diodes: ColToRow);",
        "keys { KA = A(D0, D1); KB = B(D2, D0); };",
    ]);
    assert_eq!(found(&src), [(13, "pin_used_twice")]);
}

// ---- The final review's findings ----

#[test]
fn a_part_that_is_not_wired_is_an_error() {
    // Critical 1: a key is a name and a wiring (Rule 4.4).
    assert_eq!(
        found(&hw(&["keys { K0 = D2; };"])),
        [(12, "unknown_setting")]
    );
    assert_eq!(found(&hw(&["encoder E0 = D6;"])), [(12, "unknown_setting")]);
    assert_eq!(
        found(&hw(&["indicator I0 = 7;"])),
        [(12, "unknown_setting")]
    );
}

#[test]
fn a_board_reads_its_parts_in_any_order() {
    // Important 4.
    let src = with_board(&|b| {
        let (pins, rest) = b.split_once("  FootprintX").unwrap();
        let (fx, parts) = rest.split_once('\n').unwrap();
        let (mcu, pins) = pins.split_once('\n').unwrap();
        format!("{mcu}\n  FootprintX{fx}\n{pins}{parts}")
    });
    assert_eq!(found(&src), []);
    // A position whose pin is unknown is not also unmapped.
    let src = with_board(&|b| b.replace("p0 = D0;", "p0 = Q0;"));
    assert_eq!(found(&src), [(7, "unknown_pin")]);
}

#[test]
fn a_setting_given_twice() {
    // Important 5.
    let src = hw(&["keys { K0 = direct(D2, active: Low); };", "host: usb();"]);
    // The second `host:` is the one after `debounce:`.
    assert_eq!(found(&src), [(15, "duplicate_setting")]);
    let src = with_board(&|b| b.replace("D1 = P1;", "D1 = P1; D0 = P3;"));
    assert_eq!(found(&src), [(6, "duplicate_name")]);
}

#[test]
fn a_misspelled_required_setting_is_one_error() {
    // Important 6.
    let src = hw(&["keys { K0 = direct(D2, active: Low); };"])
        .replace("  board: VirtualBoard;", "  bord: VirtualBoard;");
    assert_eq!(found(&src), [(11, "unknown_setting")]);
}

#[test]
fn a_constant_without_a_value_is_not_reported_again() {
    // Important 7.
    let deb = "  debounce: debounce(press: deferred(Deb), release: eager(5ms));\n";
    let mut src = with_parts(&|b| b, &["keys { K0 = direct(D2, active: Low); };"], deb);
    src.push_str("const Deb = 5ms + true;\n");
    assert_eq!(found(&src), [(16, "bad_operands")]);
}

#[test]
fn a_matrix_pin_on_an_on_board_part() {
    // Important 8: matrix pins serve only keys.
    let src = hw(&["matrix Mx = matrix(rows: [P21, D3], cols: [D4], diodes: ColToRow);"]);
    assert_eq!(found(&src), [(12, "on_board_part")]);
}

// ---- Plan 3c's deferred minors ----

fn messages(src: &str) -> Vec<String> {
    check(src)
        .lines(src)
        .into_iter()
        .map(|l| l.message)
        .collect()
}

#[test]
fn a_matrix_without_a_value() {
    assert_eq!(found(&hw(&["matrix Mx;"])), [(12, "not_a")]);
}

#[test]
fn an_open_board_naming_nothing() {
    let src = hw(&["keys { K0 = direct(FootprintX.p0, active: Low); };"])
        .replace("board: VirtualBoard;", "board: AnyBoardWith(Nope);");
    assert_eq!(found(&src), [(11, "unknown_name")]);
}

#[test]
fn a_key_named_twice_cites_rule_4_4() {
    let src = hw(&["keys { K0 = direct(D2, active: Low); K0 = direct(D3, active: Low); };"]);
    assert_eq!(found(&src), [(12, "duplicate_name")]);
    assert!(
        messages(&src)[0].contains("Rule 4.4"),
        "{:?}",
        messages(&src)
    );
}

#[test]
fn a_printed_name_that_is_an_mcu_pin() {
    let src = with_board(&|b| b.replace("D1 = P1;", "D1 = P1; P3 = P8;"));
    assert_eq!(found(&src), [(6, "shadows_pin")]);
}

#[test]
fn a_matrix_without_rows_or_columns() {
    let src = hw(&["matrix Mx = matrix(rows: [], cols: [D2], diodes: ColToRow);"]);
    assert_eq!(found(&src), [(12, "empty_matrix")]);
}

#[test]
fn a_wrong_level_does_not_hide_an_unknown_pin() {
    let src = hw(&["keys { K0 = direct(Q1, active: Middle); };"]);
    assert_eq!(found(&src), [(12, "unknown_pin"), (12, "not_a")]);
}

/// `main`'s hardware reaches the IR: the timing, each key's debounce
/// settings and each encoder's (plan 4, Task 1).
#[test]
fn the_hardware_reaches_the_ir() {
    use jobo_ir::{Debounce, EncoderSetting, KeySetting, Mode, Timing};
    let program = |latency: &str| {
        format!(
            "import intrinsic.mcu;\n\
             board Bd {{ mcu: mcu.Virtual; pins {{ D0 = P0; D1 = P1; D2 = P2; D3 = P3; }}; }}\n\
             hardware Pad {{\n\
               board: Bd;\n\
               keys {{ K0 = direct(D0, active: Low); K1 = direct(D1, active: Low, debounce: debounce(press: deferred(5ms), release: eager(3ms))); }};\n\
               encoder E0 = encoder(a: D2, b: D3, resolution: 2, reversed: true);\n\
               debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
               {latency}\n\
               host: usb();\n\
             }}\n\
             keymap keys {{ _ => A; }}\n\
             main = Firmware {{ hardware: Pad, keymap: keys }};\n"
        )
    };
    let hardware = |src: &str| {
        let a = check(src);
        assert!(a.is_accepted(), "{:?}", a.lines(src));
        a.ir.expect("lowered").hardware
    };
    let eager = |duration| Debounce {
        mode: Mode::Eager,
        duration,
    };
    let h = hardware(&program(""));
    assert_eq!(
        h.keys,
        [
            KeySetting {
                press: eager(5000),
                release: eager(5000)
            },
            KeySetting {
                press: Debounce {
                    mode: Mode::Deferred,
                    duration: 5000
                },
                release: eager(3000)
            },
        ]
    );
    assert_eq!(
        h.encoders,
        [EncoderSetting {
            resolution: 2,
            reversed: true
        }]
    );
    assert_eq!(
        h.timing,
        Timing {
            scan_period: 1000,
            latency: 6000
        }
    );
    let h = hardware(&program("latency: 20ms;"));
    assert_eq!(h.timing.latency, 20000);
}

/// The host connection's settings reach the IR (plan 5b, Task 1).
#[test]
fn the_host_connection_reaches_the_ir() {
    use jobo_ir::HostSetting;
    let program = |host: &str| {
        format!(
            "import intrinsic.mcu;\n\
             board Bd {{ mcu: mcu.Virtual; pins {{ D0 = P0; }}; }}\n\
             hardware Pad {{ board: Bd; keys {{ K0 = direct(D0, active: Low); }}; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: {host}; }}\n\
             keymap keys {{ _ => A; }}\n\
             main = Firmware {{ hardware: Pad, keymap: keys }};\n"
        )
    };
    let host = |src: &str| {
        let a = check(src);
        assert!(a.is_accepted(), "{:?}", a.lines(src));
        a.ir.expect("lowered").hardware.host
    };
    assert_eq!(
        host(&program("usb(remote_wakeup: true, capacity: 6)")),
        HostSetting {
            remote_wakeup: true,
            capacity: Some(6)
        }
    );
    assert_eq!(host(&program("usb()")), HostSetting::default());
}
