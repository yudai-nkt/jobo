//! Coercions at their sites (Rules 7.7, 7.19, 3.7).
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

/// A program with keys K0, K1 and an indicator I0; `rest` from line 11.
fn with_hardware(rest: &str) -> String {
    let mut s = String::from(
        "import intrinsic.mcu;\n\
         board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; D9 = P9; }; }\n\
         hardware Pad {\n\
           board: Bd;\n\
           keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); };\n\
           indicator I0 = led(D9, lit: High);\n\
           layout { K0 K1; };\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();\n\
         }\n\
         main = Firmware { hardware: Pad, keymap: keys };\n",
    );
    s.push_str(rest);
    s
}

#[test]
fn tv_3_22_a_physical_key_is_not_an_output() {
    let src = with_hardware("keymap keys {\n  K0 => K1;\n  K1 => A;\n}\nbind I0 = host.caps_lock;");
    assert_eq!(found(&src), [(12, "type_mismatch")]);
}

#[test]
fn keymap_entries_coerce_to_behavior() {
    let src = with_hardware(
        "keymap keys {\n  K0 => LCtrl + C;\n  K1 => Mute;\n}\nbind I0 = host.caps_lock;",
    );
    assert_eq!(found(&src), []);
    let src = with_hardware(
        "keymap keys {\n  K0 => bootloader();\n  K1 => Kb(A);\n}\nbind I0 = host.caps_lock;",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn tv_7_9_no_coercion_inside_a_type() {
    let f = "fn first_or_esc(o: Option<Output>) -> Output { match o { Some(x) => x; None => Escape; }; }\n";
    assert_eq!(
        found(&format!(
            "{f}const MaybeA = Some(A);\nconst First = first_or_esc(MaybeA);"
        )),
        [(3, "type_mismatch")]
    );
    assert_eq!(
        found(&format!("{f}const First = first_or_esc(Some(A));")),
        []
    );
}

#[test]
fn tv_7_43_branches_at_a_coercion_site() {
    assert_eq!(
        found("fn pick(shifted: Bool) -> KeyIntent { if shifted { LShift + A; } else { A; }; }"),
        []
    );
    assert_eq!(
        found("const Picked = if true { A; } else { LShift; };"),
        [(1, "type_mismatch")]
    );
}

#[test]
fn tv_7_60_coercion_at_a_typed_initializer() {
    let src = with_hardware(
        "const Esc: Behavior = Escape;\nconst Plain = Escape;\nkeymap keys { K0 => Esc; K1 => Plain; }\nbind I0 = host.caps_lock;",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn tv_7_8_coercions_at_sites() {
    let src = with_hardware(
        "fn tap_of(k: HostKey) -> Behavior { k; }\n\
         fn either(t: Behavior, h: Behavior) -> Behavior { t; }\n\
         const Shifted = LShift + A;\n\
         keymap keys {\n  K0 => tap_of(B);\n  K1 => either(t: Shifted, h: Mute);\n}\n\
         bind I0 = host.caps_lock;",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn tv_7_45_a_binding_is_a_bool() {
    let src =
        with_hardware("const Level = 3;\nkeymap keys { K0 => A; K1 => B; }\nbind I0 = Level;");
    assert_eq!(found(&src), [(13, "type_mismatch")]);
    let src =
        with_hardware("const Level = 3;\nkeymap keys { K0 => A; K1 => B; }\nbind I0 = Level > 0;");
    assert_eq!(found(&src), []);
}

#[test]
fn the_order_of_sites_does_not_matter() {
    // Review Focus 2: `x` is a `HostKey` whichever call comes first.
    let decls = "fn key(k: HostKey) -> Int { 1; }\nfn act(b: Behavior) -> Int { 2; }\n";
    assert_eq!(
        found(&format!("{decls}fn f(x) -> Int {{ key(x) + act(x); }}")),
        []
    );
    assert_eq!(
        found(&format!("{decls}fn g(x) -> Int {{ act(x) + key(x); }}")),
        []
    );
}

#[test]
fn a_parameter_used_only_as_a_behavior_is_one() {
    let src = "fn act(b: Behavior) -> Int { 2; }\nfn f(x) -> Int { act(x); }\nconst N = f(A);";
    assert_eq!(found(src), []);
}

#[test]
fn constructions_pass_the_site_inward() {
    assert_eq!(found("const O: Option<Output> = Some(A);"), []);
    assert_eq!(found("const S: Set<Modifier> = #{LShift, RShift};"), []);
    assert_eq!(found("const O: Option<KeyIntent> = None;"), []);
}

#[test]
fn equality_does_not_coerce() {
    // TV 7.52, without the mapping (Rule 5.16 is left out).
    let src = "fn wrong(c: Output) -> Bool { c == Backspace; }\nfn right(c: Output) -> Bool { c == Kb(Backspace); }";
    assert_eq!(found(src), [(1, "type_mismatch")]);
}

#[test]
fn a_consumer_control_takes_no_modifier() {
    // The type part of TV 7.41: `+` coerces its right operand to
    // `KeyIntent`, and a consumer control does not coerce to one.
    assert_eq!(found("const X = LShift + Mute;"), [(1, "type_mismatch")]);
}

#[test]
fn a_branch_that_returns_takes_the_type_of_the_whole() {
    // `return` leaves the behavior: the branch it ends has no value, and
    // the `if` and `match` have the type of their site (the claim's
    // `Output`), so the lowered program is completely typed.
    let src = format!(
        "{}behavior c(x: Bool) involves claim, await {{\n\
           claim if x {{ return; }} else {{ B; }};\n\
           claim match x {{ true => {{ return; }}; false => C; }};\n\
           match await {{ release(self) => (); }};\n\
         }}\n\
         keymap keys {{ _ => c(true); }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n",
        common::keyboard(1)
    );
    let a = common::check(&src);
    assert!(a.is_accepted(), "{:?}", a.lines(&src));
    assert_eq!(jobo_ir::validate(&a.ir.unwrap()), Ok(()));
}
