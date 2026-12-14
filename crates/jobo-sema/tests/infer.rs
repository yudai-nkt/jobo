//! Typing bodies without coercions (Rules 3.1–3.3, 7.4, 7.6, 7.9, 7.12,
//! 7.19, 11.12, 11.14).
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

/// A program with keys K0, K1, then `rest` from line 12.
fn with_hardware(rest: &str) -> String {
    let mut s = String::from(
        "import intrinsic.mcu;\n\
         board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; }; }\n\
         hardware Pad {\n\
           board: Bd;\n\
           keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); };\n\
           layout { K0 K1; };\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();\n\
         }\n\
         main = Firmware { hardware: Pad, keymap: keys };\n\
         keymap keys { K0 => bootloader(); K1 => reset(); }\n\
         // ----\n",
    );
    s.push_str(rest);
    s
}

#[test]
fn tv_3_23_a_bare_number_is_not_a_duration() {
    assert_eq!(found("const Term: Duration = 200;"), [(1, "type_mismatch")]);
}

#[test]
fn tv_3_29_duration_arithmetic() {
    let src = "const D1 = 200ms * 2;\nconst D2 = 2 * 200ms;\nconst D3 = 1s + 500ms;\nconst D4 = 1s - 200ms;\nconst C = D1 < D2;";
    assert_eq!(found(src), []);
}

#[test]
fn tv_3_30_wrong_duration_arithmetic() {
    let src = "const D5 = 200ms + 5;\nconst D6 = 200ms * 200ms;";
    assert_eq!(found(src), [(1, "bad_operands"), (2, "bad_operands")]);
}

#[test]
fn tv_3_28_an_input_source_has_no_time() {
    let src = with_hardware(
        "behavior b() {\n  let s = match await { press(other k) => k; };\n  let t = s.time;\n}",
    );
    assert_eq!(found(&src), [(14, "unknown_field")]);
}

#[test]
fn tv_7_3_a_parameter_the_body_never_uses() {
    let found = found("fn pick(a, b) { a; }");
    assert!(
        !found.is_empty() && found.iter().all(|f| *f == (1, "undetermined_type")),
        "{found:?}"
    );
    assert_eq!(super_found("fn pick(a: Int, b: Int) { a; }"), []);
}

fn super_found(src: &str) -> Vec<(u32, &'static str)> {
    found(src)
}

#[test]
fn tv_7_4_a_field_two_records_share() {
    let types = "type TapState = { count: Int, last: Option<KeyIntent> };\n\
                 type ComboState = { count: Int, window: Duration };\n";
    assert_eq!(
        found(&format!("{types}fn bump(s) {{ s.count + 1; }}")),
        [(3, "ambiguous_field")]
    );
    assert_eq!(
        found(&format!("{types}fn bump(s: TapState) {{ s.count + 1; }}")),
        []
    );
}

#[test]
fn a_field_one_record_has_determines_the_type() {
    // Review Focus 1.
    let src = "type TapState = { count: Int };\nfn bump(s) { s.count + 1; }";
    assert_eq!(found(src), []);
}

#[test]
fn tv_7_39_half_without_halves() {
    let src = with_hardware(
        "type Hand = LeftHand | RightHand;\nfn hand(k: PhysicalKey) -> Hand { match half(k) { _ => LeftHand; }; }",
    );
    assert_eq!(found(&src), [(13, "no_halves")]);
}

#[test]
fn tv_7_42_comparing_behaviors() {
    let src = "fn same(a: Behavior, b: Behavior) -> Bool { a == b; }";
    assert_eq!(found(src), [(1, "no_equality")]);
}

#[test]
fn tv_7_53_a_physical_key_is_not_an_input_source() {
    let src = with_hardware(
        "behavior after_k1() {\n  match await { press(K1) => (); release(self) => (); };\n}\nfn is_k1(s: InputSource) -> Bool { s == K1; }\nfn is_k1_too(s: InputSource) -> Bool { s == Key(K1); }",
    );
    assert_eq!(found(&src), [(15, "type_mismatch")]);
}

#[test]
fn tv_11_11_bar_takes_sets() {
    assert_eq!(
        found("fn either(a: Bool, b: Bool) -> Bool { a | b; }"),
        [(1, "bad_operands")]
    );
    assert_eq!(found("fn both(a: Bool, b: Bool) -> Bool { a || b; }"), []);
}

#[test]
fn an_unknown_name_is_reported_once() {
    // Review Focus 5.
    assert_eq!(found("const X = Nope + 1;"), [(1, "unknown_name")]);
    assert_eq!(
        found("const X: Duration = Nope * 2;"),
        [(1, "unknown_name")]
    );
}

#[test]
fn arguments_positional_then_named() {
    let f = "fn f(one: Int, two: Int, three: Int) -> Int { one + two + three; }\n";
    assert_eq!(found(&format!("{f}const A = f(1, 2, three: 3);")), []);
    assert_eq!(found(&format!("{f}const A = f(1, three: 3, two: 2);")), []);
    assert_eq!(
        found(&format!("{f}const A = f(one: 1, 2, three: 3);")),
        [(2, "positional_after_named")]
    );
    assert_eq!(
        found(&format!("{f}const A = f(1, 2, 3, one: 4);")),
        [(2, "duplicate_argument")]
    );
    assert_eq!(
        found(&format!("{f}const A = f(1, 2);")),
        [(2, "missing_argument")]
    );
    assert_eq!(
        found(&format!("{f}const A = f(1, 2, 3, nope: 4);")),
        [(2, "unknown_argument")]
    );
    assert_eq!(
        found(&format!("{f}const A = f(1, 2, 3, 4);")),
        [(2, "too_many_arguments")]
    );
}

#[test]
fn limits_and_operators() {
    assert_eq!(
        found(
            "const A = Int.MAX - 1;\nconst B = Duration.MAX;\nconst C = -A;\nconst D = !(A < 3);\nconst E = A / 2 % 3;"
        ),
        []
    );
    assert_eq!(found("const A = 1s / 2;"), [(1, "bad_operands")]);
}

#[test]
fn kinds_are_distinct() {
    // Rule 3.1: no numeric encoding of keys.
    // `+` with a host key coerces both operands to `KeyIntent` (Rule
    // 3.12 after issue #27).
    assert_eq!(found("const A = B + 1;"), [(1, "type_mismatch")]);
    assert_eq!(found("const A: Int = B;"), [(1, "type_mismatch")]);
}

#[test]
fn behaviors_are_not_values() {
    // Rule 7.13 makes a function name a value, not a behavior name.
    assert_eq!(
        found("import std.behaviors.{noop};\nconst B = noop;"),
        [(2, "not_a_value")]
    );
    assert_eq!(found("import std.behaviors.{noop};\nconst B = noop();"), []);
}

// ---- `tap` (Rule 5.11) ----

#[test]
fn tap_takes_an_output_item() {
    assert_eq!(
        found("behavior b() { tap A; tap LCtrl + C; tap VolumeUp; tap LShift; }"),
        []
    );
}

#[test]
fn tap_of_an_int_is_a_type_error() {
    assert_eq!(found("behavior b() { tap 3; }"), [(1, "type_mismatch")]);
}

#[test]
fn tap_of_a_behavior_is_a_type_error_that_names_become_tap() {
    // Rule 5.11: `tap` takes an output item or key intent; a behavior is
    // tapped by `become tap` (Rule 5.10).
    let src = "behavior n() { }\nbehavior b() { tap n(); }";
    assert_eq!(found(src), [(2, "type_mismatch")]);
    let message = check(src).lines(src)[0].message.clone();
    assert!(message.contains("`become tap`"), "{message}");
    // A `Behavior` parameter bound to an item is still a behavior.
    assert_eq!(
        found("behavior pick(b: Behavior) { tap b; }"),
        [(1, "type_mismatch")]
    );
    // One error: no `claim` follows from the tap the type rules out.
    assert_eq!(
        found("behavior pick(b: Behavior) involves b { tap b; }"),
        [(1, "type_mismatch")]
    );
}

#[test]
fn a_become_target_is_a_behavior_coercion_site() {
    // Rule 5.10: `become` takes a behavior; an output item or key intent
    // is one (Rule 7.7).
    assert_eq!(
        found("behavior b() involves await, claim { become tap A; }"),
        []
    );
    assert_eq!(
        found("behavior b() involves await, claim { become LCtrl + C; }"),
        []
    );
    assert_eq!(found("behavior b() { become 3; }"), [(1, "type_mismatch")]);
}

#[test]
fn a_parenthesized_name_has_its_type() {
    // A parenthesized name is the name: `(a)` is an `Int`.
    assert_eq!(
        found("fn f(a: Int) -> Bool { (a); }"),
        [(1, "type_mismatch")]
    );
    assert_eq!(found("behavior b() { tap (A); claim (LShift); }"), []);
}

#[test]
fn a_state_reads_as_its_type() {
    let src = "state lower: Bool = false;\nfn f() involves reads { let y: Int = lower; }";
    assert_eq!(found(src), [(2, "type_mismatch")]);
}

#[test]
fn a_state_initializer_is_a_coercion_site() {
    assert_eq!(found("state k: KeyIntent = A;"), []);
    assert_eq!(found("state k: KeyIntent = 3;"), [(1, "type_mismatch")]);
}

#[test]
fn a_scoped_value_is_a_coercion_site() {
    let src = "state k: KeyIntent = A;\n\
               behavior b() involves writes { scoped k := B; }\n\
               fn f() involves writes { k := C; }";
    assert_eq!(found(src), []);
}

#[test]
fn base_value_has_the_state_type() {
    let src =
        "state lower: Bool = false;\nfn f() involves reads { let y: Int = base_value(lower); }";
    assert_eq!(found(src), [(2, "type_mismatch")]);
}
