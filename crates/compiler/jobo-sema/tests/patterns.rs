//! Exhaustive matches and unreachable branches (Rule 7.15).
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

fn messages(src: &str) -> Vec<String> {
    check(src)
        .lines(src)
        .into_iter()
        .map(|l| l.message)
        .collect()
}

/// Keys L0, L1, R0, R1 (layout `L0 L1; R0 R1;`), an encoder E0, a keymap
/// `keys` given whole as `keymap` (line 11), then `rest` from line 12.
fn program(keymap: &str, rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6; D7 = P7; }}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ L0 = direct(D2, active: Low); L1 = direct(D3, active: Low); R0 = direct(D4, active: Low); R1 = direct(D5, active: Low); }};\n\
           encoder E0 = encoder(a: D6, b: D7, resolution: 4);\n\
           layout {{ L0 L1; R0 R1; }};\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();\n\
         }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n\
         {keymap}\n\
         {rest}"
    )
}

const LAYER: &str = "type Layer = Base | Nav | Sym;\n";

#[test]
fn tv_7_24_a_non_exhaustive_match() {
    let src = format!("{LAYER}fn color(l: Layer) -> Int {{ match l {{ Base => 0; Nav => 1; }}; }}");
    assert_eq!(found(&src), [(2, "not_exhaustive")]);
    assert!(messages(&src)[0].contains("`Sym`"), "{:?}", messages(&src));
}

#[test]
fn tv_7_25_waits_and_unreachable_branches() {
    let src = format!(
        "{LAYER}behavior hold_b() {{ match await {{ release(self) => (); after(200ms) => (); }}; }}\n\
         fn f(l: Layer) -> Int {{ match l {{ _ => 0; Nav => 1; }}; }}"
    );
    assert_eq!(found(&src), [(3, "unreachable")]);
    assert!(check(&src).is_accepted());
}

#[test]
fn review_focus_3_physical_keys_and_encoder_directions() {
    let keymap = "keymap keys { _ => A; }";
    let hand = "type Hand = LeftHand | RightHand;\n\
                fn hand(k: PhysicalKey) -> Hand { match k { L0 | L1 => LeftHand; R0 => RightHand; }; }";
    let f = found(&program(keymap, hand));
    assert_eq!(f, [(13, "not_exhaustive")]);
    assert!(
        messages(&program(keymap, hand))
            .iter()
            .any(|m| m.contains("`R1`"))
    );
    let source = "fn f(s: InputSource) -> Int { match s { Key(_) => 0; E0.cw => 1; }; }";
    assert_eq!(found(&program(keymap, source)), [(12, "not_exhaustive")]);
    assert!(
        messages(&program(keymap, source))
            .iter()
            .any(|m| m.contains("`E0.ccw`"))
    );
    let all = "fn f(s: InputSource) -> Int { match s { L0 | L1 | R0 | R1 => 0; E0.cw => 1; E0.ccw => 2; }; }";
    assert_eq!(found(&program(keymap, all)), []);
}

#[test]
fn a_keymap_must_cover_every_input_source() {
    let partial = "keymap keys { L0 => A; L1 => B; R0 => C; R1 => D; E0.cw => E; }";
    assert_eq!(found(&program(partial, "")), [(11, "not_exhaustive")]);
    let total = "keymap keys { L0 => A; L1 => B; R0 => C; R1 => D; E0.cw => E; E0.ccw => F; }";
    assert_eq!(found(&program(total, "")), []);
}

#[test]
fn a_grid_covers_the_keys_of_its_layout() {
    let grid = "keymap keys { grid { A B; C D; }; E0.cw => E; E0.ccw => F; }";
    assert_eq!(found(&program(grid, "")), []);
    // A gap where the layout has a key is a shape error (Rule 8.3).
    let gap = "keymap keys { grid { A B; C _; }; E0.cw => E; E0.ccw => F; }";
    assert_eq!(found(&program(gap, "")), [(11, "grid_shape")]);
    // In a keymap, a key in the grid and in an entry has two entries
    // (TV 8.5), which is the only error there; in a function, the entry
    // is unreachable (TV 8.6).
    let after = "keymap keys { grid { A B; C D; }; L0 => E; _ => F; }";
    assert_eq!(found(&program(after, "")), [(11, "duplicate_entry")]);
}

#[test]
fn nested_patterns() {
    let src = format!(
        "{LAYER}fn g(o: Option<Layer>) -> Int {{ match o {{ None => 0; Some(Base) => 1; Some(Nav) => 2; }}; }}"
    );
    assert_eq!(found(&src), [(2, "not_exhaustive")]);
    assert!(
        messages(&src)[0].contains("`Some(Sym)`"),
        "{:?}",
        messages(&src)
    );
    let src = format!(
        "{LAYER}fn g(o: Option<Layer>) -> Int {{\n  match o {{\n    Some(_) => 0;\n    None => 1;\n    Some(Base) => 2;\n  }};\n}}"
    );
    assert_eq!(found(&src), [(6, "unreachable")]);
}

#[test]
fn alternative_patterns() {
    let ok =
        format!("{LAYER}fn g(l: Layer) -> Int {{ match l {{ Base | Nav => 0; Sym => 1; }}; }}");
    assert_eq!(found(&ok), []);
    let dead = format!(
        "{LAYER}fn g(l: Layer) -> Int {{\n  match l {{\n    Base | Nav | Sym => 0;\n    Nav => 1;\n  }};\n}}"
    );
    assert_eq!(found(&dead), [(5, "unreachable")]);
}

#[test]
fn guards_do_not_count() {
    let src = format!(
        "{LAYER}fn g(l: Layer, c: Bool) -> Int {{ match l {{ Base => 0; Nav if c => 1; Sym => 2; }}; }}"
    );
    assert_eq!(found(&src), [(2, "not_exhaustive")]);
}

#[test]
fn booleans_integers_and_records() {
    assert_eq!(
        found("fn g(b: Bool) -> Int { match b { true => 0; }; }"),
        [(1, "not_exhaustive")]
    );
    assert_eq!(
        found("fn g(b: Bool) -> Int { match b { true => 0; false => 1; }; }"),
        []
    );
    assert_eq!(
        found("fn g(n: Int) -> Int { match n { 0 => 1; }; }"),
        [(1, "not_exhaustive")]
    );
    assert_eq!(
        found("fn g(n: Int) -> Int { match n { 0 => 1; 0 => 2; _ => 3; }; }"),
        [(1, "unreachable")]
    );
    let rec = "type P = { a: Bool, b: Bool };\n\
               fn g(p: P) -> Int { match p { P { a: true } => 0; P { b: false } => 1; }; }";
    assert_eq!(found(rec), [(2, "not_exhaustive")]);
    let rec_ok = "type P = { a: Bool, b: Bool };\n\
               fn g(p: P) -> Int { match p { P { a: true } => 0; P { a: false, b } => 1; }; }";
    assert_eq!(found(rec_ok), []);
}

#[test]
fn host_keys_need_a_catch_all() {
    assert_eq!(
        found("fn g(k: HostKey) -> Int { match k { A => 0; B => 1; }; }"),
        [(1, "not_exhaustive")]
    );
    assert_eq!(
        found("fn g(k: HostKey) -> Int { match k { A => 0; _ => 1; }; }"),
        []
    );
}

/// `program`, with the layout `L0 L1 _; R0 R1 _;` (a gap at the end of
/// each row).
fn gapped(keymap: &str, rest: &str) -> String {
    program(keymap, rest).replace("layout { L0 L1; R0 R1; }", "layout { L0 L1 _; R0 R1 _; }")
}

const ENC: &str = "E0.cw => E; E0.ccw => F;";

#[test]
fn tv_8_3_a_grid_row_of_the_wrong_length() {
    let src = program(
        &format!(
            "keymap keys {{
  grid {{
    A B;
    C;
  }};
  {ENC}
}}"
        ),
        "",
    );
    assert_eq!(found(&src), [(14, "grid_shape")]);
    assert!(messages(&src)[0].contains("row 2"), "{:?}", messages(&src));
    // A row too few.
    let src = program(&format!("keymap keys {{ grid {{ A B; }}; {ENC} }}"), "");
    assert_eq!(found(&src), [(11, "grid_shape")]);
}

#[test]
fn tv_8_4_a_cell_where_the_layout_has_a_gap() {
    let src = gapped(
        &format!(
            "keymap keys {{
  grid {{
    A B _;
    C D Tab;
  }};
  {ENC}
}}"
        ),
        "",
    );
    assert_eq!(found(&src), [(14, "grid_shape")]);
    assert!(messages(&src)[0].contains("row 2"), "{:?}", messages(&src));
    let ok = gapped(
        &format!("keymap keys {{ grid {{ A B _; C D _; }}; {ENC} }}"),
        "",
    );
    assert_eq!(found(&ok), []);
}

#[test]
fn tv_8_6_a_grid_and_a_later_branch_in_a_function() {
    let src = program(
        "keymap keys { _ => A; }",
        "fn hand(k: PhysicalKey) -> Int { match k { grid { 1 1; 2 2; }; L0 => 3; }; }",
    );
    assert_eq!(found(&src), [(12, "unreachable")]);
}

#[test]
fn a_grid_naming_no_layout() {
    let src = program(
        &format!("keymap keys {{ grid wide {{ A B; C D; }}; {ENC} }}"),
        "",
    );
    assert_eq!(found(&src), [(11, "unknown_name")]);
}

#[test]
fn a_guarded_entry_and_a_grid_on_one_key() {
    // Final review, Important 1: grid entries are checked as branches
    // written one by one (Rule 8.3).
    let src = program(
        "keymap keys { L0 if true => C; grid { A B; C D; }; E0.cw => E; E0.ccw => F; }",
        "",
    );
    assert_eq!(found(&src), [(11, "duplicate_entry")]);
}

// ---- Plan 3c's deferred minors ----

#[test]
fn a_grid_duplicate_names_the_key() {
    let src = program(
        "keymap keys { L0 => C; grid { A B; C D; }; E0.cw => E; E0.ccw => F; }",
        "",
    );
    assert_eq!(found(&src), [(11, "duplicate_entry")]);
    assert!(messages(&src)[0].contains("`L0`"), "{:?}", messages(&src));
}

#[test]
fn a_grid_on_a_keyboard_without_layouts() {
    let src = program(
        "keymap keys { grid { A B; C D; }; E0.cw => E; E0.ccw => F; }",
        "",
    )
    .replace("layout { L0 L1; R0 R1; };", "// no layout");
    assert_eq!(found(&src), [(11, "no_layout")]);
}

#[test]
fn a_grid_naming_a_layout_declared_twice() {
    let src = program(
        "keymap keys { grid ab { A B; C D; }; E0.cw => E; E0.ccw => F; }",
        "",
    )
    .replace(
        "layout { L0 L1; R0 R1; };",
        "layout ab { L0 L1; R0 R1; }; layout ab { L0 L1; R0 R1; };",
    );
    assert_eq!(found(&src), [(7, "duplicate_name")]);
}
