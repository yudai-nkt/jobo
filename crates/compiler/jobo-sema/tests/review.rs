//! Findings of the final review of plan 3a, each pinned.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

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

/// Keys K0, K1, an indicator CapsInd; `rest` from line 11.
fn with_hardware(rest: &str) -> String {
    let mut s = String::from(
        "import intrinsic.mcu;\n\
         board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; D9 = P9; }; }\n\
         hardware Pad {\n\
           board: Bd;\n\
           keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); };\n\
           indicator CapsInd = led(D9, lit: High);\n\
           layout { K0 K1; };\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();\n\
         }\n\
         main = Firmware { hardware: Pad, keymap: keys };\n",
    );
    s.push_str(rest);
    s
}

#[test]
fn every_written_type_is_checked() {
    // Critical 1: annotated `let`s anywhere in a body.
    let g = "fn g(x: Int) -> Int { x; }\n";
    assert_eq!(
        found(&format!(
            "{g}fn f() -> Int {{ g({{ let y: Bool = 5; 1; }}); }}"
        )),
        [(2, "type_mismatch")]
    );
    assert_eq!(
        found("fn f() -> Int { return { let y: Nope = 5; 1; }; }"),
        [(1, "unknown_name")]
    );
    let src = with_hardware(
        "keymap keys { K0 => { let q: Bool = 2; A; }; _ => A; }\nbind CapsInd = { let q: Int = true; true; };",
    );
    assert_eq!(found(&src), [(11, "type_mismatch"), (12, "type_mismatch")]);
}

#[test]
fn undetermined_constants_results_and_locals_are_reported_where_they_are() {
    // Critical 2: at the declaration, whatever the order of its uses.
    let uses = "fn f() -> Option<Int> { N; }\nfn g() -> Option<Bool> { N; }\n";
    assert_eq!(
        found(&format!("const N = None;\n{uses}")),
        [(1, "undetermined_type")]
    );
    assert_eq!(
        found(&format!("{uses}const N = None;")),
        [(3, "undetermined_type")]
    );
    assert_eq!(
        found(
            "fn mk() { None; }\nfn f() -> Option<Int> { mk(); }\nfn g() -> Option<Bool> { mk(); }"
        ),
        [(1, "undetermined_type")]
    );
    assert_eq!(found("const S = #{};"), [(1, "undetermined_type")]);
    assert_eq!(
        found("fn f() { let x = None; }"),
        [(1, "undetermined_type")]
    );
    assert_eq!(
        found("fn f() { var a = None; }"),
        [(1, "undetermined_type")]
    );
}

#[test]
fn keymap_and_base_parameters_are_input_sources() {
    // Important 3 (Rules 8.1, 8.5).
    assert_eq!(
        found(&with_hardware(
            "keymap keys(src) = A;\nbind CapsInd = host.caps_lock;"
        )),
        []
    );
    let src = with_hardware(
        "base main_keys { K0 => A; _ => Mute; }\nkeymap keys(src) = main_keys(src);\nbind CapsInd = host.caps_lock;",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn coercion_sites_decide_before_fields_are_guessed() {
    // Important 4.
    let types = "type R1 = { count: Int };\ntype R2 = { count: Int };\nfn g(r: R2) -> Int { 1; }\n";
    assert_eq!(
        found(&format!("{types}fn f(s) -> Int {{ g(s); s.count; }}")),
        []
    );
    assert_eq!(
        found("fn g(k: KeyIntent) -> Int { 1; }\nfn f(x) -> Option<HostKey> { g(x); x.key; }"),
        []
    );
}

#[test]
fn the_right_operand_of_plus_is_a_coercion_site() {
    // Important 5 (Rule 7.7).
    assert_eq!(found("fn shifted(k) -> KeyIntent { LShift + k; }"), []);
    assert_eq!(found("const X = LShift + Mute;"), [(1, "type_mismatch")]);
}

#[test]
fn grids_in_an_expression_match_are_typed() {
    // Important 6.
    let src = with_hardware(
        "keymap keys { _ => A; }\nbind CapsInd = host.caps_lock;\ntype Hand = L | R;\nfn hand(k: PhysicalKey) -> Hand { match k { grid { L 7; }; }; }",
    );
    assert_eq!(found(&src), [(14, "type_mismatch")]);
}

#[test]
fn inferred_sets_are_of_enumerable_types() {
    // Important 7 (Rule 7.11).
    assert_eq!(
        found("fn f(x: Int) -> Bool { x in #{1, 2}; }"),
        [(1, "not_enumerable")]
    );
}

#[test]
fn bootloader_and_reset_are_not_values() {
    // Important 8 (Rule 7.7).
    assert_eq!(found("fn f() { let x = bootloader(); }"), [(1, "no_type")]);
    assert_eq!(
        found("const X = bootloader() == reset();"),
        [(1, "no_type"), (1, "no_type")]
    );
    let src = with_hardware(
        "fn f() { bootloader(); }\nkeymap keys { K0 => f(); _ => A; }\nbind CapsInd = host.caps_lock;",
    );
    assert_eq!(found(&src), [(11, "no_type")]);
    // As a statement of a behavior, and at a `Behavior` site, they are fine.
    let src = with_hardware(
        "behavior b() {\n  match await { release(self) => bootloader(); };\n  reset();\n}\nkeymap keys { K0 => bootloader(); _ => b(); }\nbind CapsInd = host.caps_lock;",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn more_features_of_later_steps() {
    // Important 9 (Rule 7.26): claim-change outcomes, standalone keysets.
    let src = with_hardware(
        "behavior b() {\n  match await { began(c) => (); release(self) => (); };\n}\nkeymap keys { _ => A; }\nbind CapsInd = host.caps_lock;",
    );
    assert_eq!(found(&src), [(12, "left_out")]);
    assert_eq!(found("keyset KS { keys { X0 X1; }; }"), [(1, "left_out")]);
    // Connectors are step 1 (Rules 4.2, 10.10).
    assert_eq!(
        found("connector Footprint { positions { p0: Io; p1: Io; }; }"),
        []
    );
}

#[test]
fn a_board_is_not_a_value() {
    // A board, hardware or MCU name used as a value is an error, not a
    // silent error type (found by plan 5a: `_ => B` with a board `B`).
    let src = "import intrinsic.mcu;\n\
        board B { mcu: mcu.Virtual; pins { D2 = P2; }; }\n\
        hardware Pad { board: B; keys { K0 = direct(D2, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\n\
        main = Firmware { hardware: Pad, keymap: keys };\n\
        keymap keys { _ => B; }\n\
        const H = Pad;";
    assert_eq!(found(src), [(5, "not_a_value"), (6, "not_a_value")]);
}

#[test]
fn a_keymap_is_not_a_value() {
    // Final review of plan 5a, Important 5: like a behavior used as a
    // value, it is no value (Rule 7.13 makes only function names values),
    // not silently typed.
    let src = "import intrinsic.mcu;\n\
        board Bd { mcu: mcu.Virtual; pins { D2 = P2; }; }\n\
        hardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\n\
        main = Firmware { hardware: Pad, keymap: keys };\n\
        keymap keys { K0 => k2; }\n\
        keymap k2 { _ => C; }";
    assert_eq!(found(src), [(5, "not_a_value")]);
}
