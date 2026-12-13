//! What joins the parts into a program: `main` (Rules 8.1, 10.10,
//! 10.11), keymap declarations (Rule 10.12) and indicator bindings
//! (Rules 4.25, 10.13).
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

const DEB: &str = "debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();";

/// Boards `VB` (implements `FootprintX`), `Res` (implements it, and
/// reserves `P0`) and `Other`, then hardware `Pad` on `VB` with key `K0`
/// and indicator `I0` (lines 6–11), then `rest` from line 12.
fn program(rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         connector FootprintX {{ positions {{ p0: Io; p1: Io; vcc: Power; }}; }}\n\
         board VB implements FootprintX {{ mcu: mcu.Virtual; pins {{ D0 = P0; D1 = P1; D2 = P2; D9 = P9; }}; FootprintX {{ p0 = D0; p1 = D1; }}; }}\n\
         board Res implements FootprintX {{ mcu: mcu.Virtual; FootprintX {{ p0 = P0; p1 = P1; }}; reserved: [P0]; }}\n\
         board Other {{ mcu: mcu.Virtual; }}\n\
         hardware Pad {{\n\
           board: VB;\n\
           keys {{ K0 = direct(D2, active: Low); }};\n\
           indicator I0 = led(D9, lit: High);\n\
           {DEB}\n\
         }}\n\
         {rest}"
    )
}

const KEYS: &str = "keymap keys { _ => A; }";
const BIND: &str = "bind I0 = host.caps_lock;";

fn with_main(main: &str) -> String {
    program(&format!("{KEYS}\n{BIND}\n{main}"))
}

#[test]
fn a_complete_program() {
    assert_eq!(
        found(&with_main(
            "main = Firmware { hardware: Pad, keymap: keys };"
        )),
        []
    );
}

#[test]
fn main_needs_its_hardware_and_keymap() {
    // Rules 8.1, 10.11.
    let with_main = |main: &str| program(&format!("{KEYS}\n{BIND}\n{main}"));
    let without_hw = |main: &str| program(&format!("{KEYS}\n// no binding\n{main}"));
    assert_eq!(
        found(&without_hw("main = Firmware { keymap: keys };")),
        [(14, "missing_field")]
    );
    assert_eq!(
        found(&with_main("main = Firmware { hardware: Pad };")),
        [(14, "missing_field")]
    );
    assert_eq!(
        found(&with_main(
            "main = Firmware { hardware: Pad, keymap: keys, color: 1 };"
        )),
        [(14, "unknown_field")]
    );
    // A second `main`.
    let src = with_main(
        "main = Firmware { hardware: Pad, keymap: keys };\nmain = Firmware { hardware: Pad, keymap: keys };",
    );
    assert_eq!(found(&src), [(15, "duplicate_name")]);
}

#[test]
fn a_broken_main_is_one_error() {
    // Review Focus 3. Without the program's hardware there is no
    // program keyset, so a binding naming its indicator would also be
    // an unknown name; the keymap here names no key.
    let src = program(&format!(
        "{KEYS}\n// no binding\nmain = Firmware {{ hardware: keys, keymap: keys }};"
    ));
    assert_eq!(found(&src), [(14, "not_a")]);
    let src = program(&format!(
        "{KEYS}\n{BIND}\nmain = Firmware {{ hardware: Pad, keymap: Pad }};"
    ));
    assert_eq!(found(&src), [(14, "not_a")]);
}

#[test]
fn the_deferral_capacity_is_a_positive_int() {
    // Rules 5.13, 10.11.
    let src = with_main("main = Firmware { hardware: Pad, keymap: keys, deferral_capacity: 8 };");
    assert_eq!(found(&src), []);
    let src = with_main("main = Firmware { hardware: Pad, keymap: keys, deferral_capacity: 0 };");
    assert_eq!(found(&src), [(14, "bad_capacity")]);
    let src =
        with_main("main = Firmware { hardware: Pad, keymap: keys, deferral_capacity: true };");
    assert_eq!(found(&src), [(14, "not_a")]);
}

#[test]
fn tv_4_35_an_indicator_without_a_binding_or_with_two() {
    let src = program(
        "keymap keys { _ => A; }\nbind I1 = host.caps_lock;\nbind I1 = host.num_lock;\nmain = Firmware { hardware: Pad, keymap: keys };",
    )
    .replace(
        "indicator I0 = led(D9, lit: High);",
        "indicator I0 = led(D9, lit: High); indicator I1 = led(D1, lit: High);",
    );
    assert_eq!(found(&src), [(9, "no_binding"), (14, "second_binding")]);
}

#[test]
fn tv_4_16_a_binding_calls_a_behavior() {
    let src = program(&format!(
        "{KEYS}\nbehavior signal() {{ }}\nbind I0 = signal();\nmain = Firmware {{ hardware: Pad, keymap: keys }};"
    ));
    let f = found(&src);
    assert_eq!(f.first().map(|d| d.0), Some(14), "{f:?}");
}

#[test]
fn tv_8_47_two_keymaps_of_one_name() {
    let src = with_main("keymap keys(src) = A;\nmain = Firmware { hardware: Pad, keymap: keys };");
    assert_eq!(found(&src), [(14, "duplicate_name")]);
}

#[test]
fn keymaps_call_keymaps() {
    // Rule 10.12.
    let src = program(&format!(
        "keymap keys(src) = inner(src);\nkeymap inner(src) = A;\n{BIND}\nmain = Firmware {{ hardware: Pad, keymap: keys }};"
    ));
    assert_eq!(found(&src), []);
    let src = program(&format!(
        "keymap keys(src) = f(src);\nkeymap inner(src) = A;\nfn f(s: InputSource) -> Behavior {{ inner(s); }}\n{BIND}\nmain = Firmware {{ hardware: Pad, keymap: keys }};"
    ));
    assert_eq!(found(&src), [(14, "keymap_call")]);
    let src = program(&format!(
        "keymap keys(src) = other(src);\nkeymap other(src) = keys(src);\n{BIND}\nmain = Firmware {{ hardware: Pad, keymap: keys }};"
    ));
    assert_eq!(found(&src), [(12, "call_cycle"), (13, "call_cycle")]);
}

#[test]
fn tv_10_24_main_names_a_keymap_with_a_further_parameter() {
    let src = program(&format!(
        "keymap keys(src, n: Int) = A;\n{BIND}\nmain = Firmware {{ hardware: Pad, keymap: keys }};"
    ));
    assert_eq!(found(&src), [(14, "keymap_params")]);
}

/// Hardware `HwF` written against `FootprintX` (line 12), and `main`
/// (line 16) with `board`.
fn open(board: &str) -> String {
    program(&format!(
        "hardware HwF {{ board: AnyBoardWith(FootprintX); keys {{ K0 = direct(FootprintX.p0, active: Low); }}; {DEB} }}\n\
         keymap keys {{ _ => A; }}\n\
         // no indicators\n\
         // ----\n\
         main = Firmware {{ hardware: HwF, {board}keymap: keys }};"
    ))
}

#[test]
fn tv_10_20_a_board_left_open_but_not_chosen() {
    assert_eq!(found(&open("")), [(16, "board_not_chosen")]);
    assert_eq!(found(&open("board: VB, ")), []);
    assert_eq!(
        found(&open("board: Other, ")),
        [(16, "board_lacks_connector")]
    );
    // The checks of ch. 4 run on the board `main` names (Rule 10.10).
    assert_eq!(found(&open("board: Res, ")), [(12, "reserved_pin")]);
}

#[test]
fn tv_10_21_a_board_given_for_a_fixed_one() {
    let src = with_main("main = Firmware { hardware: Pad, board: Other, keymap: keys };");
    assert_eq!(found(&src), [(14, "board_not_open")]);
}

// ---- The final review's findings ----

#[test]
fn main_is_a_firmware_record() {
    // Critical 2 (Rule 10.11).
    assert_eq!(
        found(&program(&format!("{KEYS}\n// no binding\nmain = 3;"))),
        [(14, "not_a")]
    );
    assert_eq!(
        found(&program(&format!("{KEYS}\n// no binding\nmain = Pad;"))),
        [(14, "not_a")]
    );
}

#[test]
fn an_unknown_name_in_main_is_one_error() {
    // Important 2.
    let src = with_main_bound("main = Firmware { hardware: Nope, keymap: keys };");
    assert_eq!(found(&src), [(14, "unknown_name")]);
}

/// With a keymap and a binding that name the program's keys.
fn with_main_bound(main: &str) -> String {
    program(&format!(
        "keymap keys {{ K0 => B; _ => A; }}\n{BIND}\n{main}"
    ))
}

#[test]
fn a_broken_main_does_not_cascade_into_key_names() {
    // Important 3: no program keyset, so its names are not reported.
    let src = with_main_bound("main = Firmware { keymap: keys };");
    assert_eq!(found(&src), [(14, "missing_field")]);
}

#[test]
fn a_main_field_given_twice() {
    // Important 5.
    let src = with_main("main = Firmware { hardware: Pad, hardware: Pad, keymap: keys };");
    assert_eq!(found(&src), [(14, "duplicate_setting")]);
}

#[test]
fn the_program_keymap_takes_the_programs_input_source() {
    // Important 9 (Rule 10.11).
    let src = program(&format!(
        "keymap keys(src: Int) {{ _ => A; }}\n{BIND}\nmain = Firmware {{ hardware: Pad, keymap: keys }};"
    ));
    assert_eq!(found(&src), [(14, "keymap_source")]);
}

// ---- Plan 3c's deferred minors ----

#[test]
fn a_second_main_says_so() {
    let src = with_main(
        "main = Firmware { hardware: Pad, keymap: keys };\nmain = Firmware { hardware: Pad, keymap: keys };",
    );
    let a = check(&src);
    let lines = a.lines(&src);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].message.contains("at most once"), "{lines:?}");
}
