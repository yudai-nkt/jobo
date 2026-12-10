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
