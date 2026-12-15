//! Names and scopes (Rules 7.5, 7.17, 10.3, 10.5, 10.14, 8.2, 11.16).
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

/// A program with a keyset of keys K0 and K1, an encoder E0 and an
/// indicator I0, followed by `rest`; its lines start at line 13.
fn with_hardware(rest: &str) -> String {
    let head = "import intrinsic.mcu;\n\
        board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; D6 = P6; D7 = P7; D9 = P9; }; }\n\
        hardware Pad {\n\
          board: Bd;\n\
          keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); };\n\
          encoder E0 = encoder(a: D6, b: D7, resolution: 4);\n\
          indicator I0 = led(D9, lit: High);\n\
          layout { K0 K1; };\n\
          debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();\n\
        }\n\
        main = Firmware { hardware: Pad, keymap: keys };\n\
        // ----\n";
    let mut s = String::from(head);
    s.push_str(rest);
    // Every indicator has one binding (Rule 4.25); at the end, so line
    // numbers stay.
    if !rest.contains("bind I0") {
        s.push_str("\nbind I0 = host.caps_lock;");
    }
    s
}

#[test]
fn tv_7_26_shadowing_and_assignment() {
    let src = "fn f(x: Int) -> Int { let y = x + 1; y; }\n\
               fn g(x: Int) -> Int { let x = 2; x; }\n\
               fn h(x: Int) -> Int { x := 2; x; }\n\
               fn k(x: Int) -> Int { let y = x; y := 2; y; }\n\
               fn ok(x: Int) -> Int { var y = x; y := 2; y; }";
    assert_eq!(
        found(src),
        [
            (2, "shadowing"),
            (3, "assign_to_immutable"),
            (4, "assign_to_immutable")
        ]
    );
}

#[test]
fn tv_7_27_ambiguous_variant() {
    let src = "type Layer = Base | Nav;\ntype Mode = Base | Game;\nconst L: Layer = Base;\nconst M: Layer = Layer.Base;";
    assert_eq!(found(src), [(3, "ambiguous_variant")]);
}

#[test]
fn tv_7_28_a_key_declared_twice() {
    let src = with_hardware(
        "keymap keys {\n  K0 => bootloader();\n  K0 => bootloader();\n  K1 => bootloader();\n  _ => A;\n}",
    );
    assert_eq!(found(&src), [(15, "duplicate_entry")]);
}

#[test]
fn tv_11_10_let_and_var() {
    let var = "fn sum_to_eight() -> Int {\n  var total = 0;\n  let step = 1;\n  for i in 0..8 { total := total + i * step; };\n  total;\n}";
    assert_eq!(found(var), []);
    let with_let = var.replace("var total", "let total");
    assert_eq!(found(&with_let), [(4, "assign_to_immutable")]);
}

#[test]
fn tv_11_14_unknown_key_in_a_pattern() {
    let src = with_hardware(
        "fn f(s: InputSource) -> Int {\n  match s { K0 => 0; K9 => 9; _ => 1; };\n}\nkeymap keys { K0 => bootloader(); _ => A; }",
    );
    assert_eq!(found(&src), [(14, "unknown_name")]);
}

#[test]
fn tv_11_17_misspelled_variant() {
    let src = "type Verdict = Tapped | Held | Undecided;\nfn f(v: Verdict) -> Int {\n  match v { Tapped => 0; Helld => 1; _ => 2; };\n}";
    assert_eq!(found(src), [(3, "unknown_name")]);
}

#[test]
fn duplicate_declarations() {
    assert_eq!(found("const A = 1;\nconst A = 2;"), [(2, "duplicate_name")]);
    let src = with_hardware("const K0 = 1;\nkeymap keys { K0 => bootloader(); _ => A; }");
    assert_eq!(found(&src), [(13, "duplicate_name")]);
}

#[test]
fn built_in_types_and_vocabulary_cannot_be_shadowed() {
    assert_eq!(found("type Bool = Yes | No;"), [(1, "shadows_builtin")]);
    assert_eq!(found("fn host() -> Int { 1; }"), [(1, "shadows_builtin")]);
}

#[test]
fn a_module_shadows_a_prelude_constant() {
    // Review Focus 3: the module's own `A`, and the key as `HostKey.A`.
    assert_eq!(
        found("const A = B;\nconst X = HostKey.A;\nconst Y = A;"),
        []
    );
}

#[test]
fn standard_library_imports() {
    assert_eq!(found("import std.behaviors.{noop};\nconst B = noop();"), []);
    assert_eq!(found("const B = noop();"), [(1, "unknown_name")]);
    assert_eq!(found("import std.nope;"), [(1, "unknown_module")]);
    assert_eq!(found("import std.behaviors.{nope};"), [(1, "unknown_name")]);
    assert_eq!(
        found("import std.behaviors.{noop};\nbehavior noop() { }"),
        [(1, "duplicate_name")]
    );
    assert_eq!(
        found("import std.behaviors.{noop};\nimport std.behaviors.{noop};"),
        [(2, "duplicate_name")]
    );
}

#[test]
fn key_names_need_a_program_keyset() {
    // Both the type `InputSource` and the key `K0` are unknown.
    assert_eq!(
        found("fn f(s: InputSource) -> Bool { s == Key(K0); }"),
        [(1, "unknown_name"), (1, "unknown_name")]
    );
    let src = with_hardware(
        "fn f(s: InputSource) -> Bool { s == Key(K0); }\nkeymap keys { E0.cw => bootloader(); _ => A; }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn an_unknown_name_is_reported_once() {
    // Review Focus 5, for names.
    assert_eq!(found("const X = Nope + 1;"), [(1, "unknown_name")]);
}

#[test]
fn locals_are_scoped() {
    let src = "fn f(b: Bool) -> Int {\n  if b { let y = 1; y; } else { let y = 2; y; };\n}\nfn g() -> Int { y; }";
    assert_eq!(found(src), [(4, "unknown_name")]);
}

#[test]
fn a_state_can_be_assigned() {
    let src = "state x: Bool = false;\nfn f() involves writes { x := true; }";
    assert_eq!(found(src), []);
}

#[test]
fn a_scoped_place_must_be_a_state() {
    let src = "behavior b() involves writes {\n  var v = 1;\n  scoped v := 2;\n}";
    assert_eq!(found(src), [(3, "not_state")]);
}

#[test]
fn base_value_of_a_local_is_an_error() {
    let src = "fn g() -> Int involves reads {\n  var v = 1;\n  base_value(v);\n}";
    assert_eq!(found(src), [(3, "not_state")]);
}

#[test]
fn a_state_initializer_is_resolved() {
    assert_eq!(found("state k: Bool = nope;"), [(1, "unknown_name")]);
}

/// The (code, text at the span) of every diagnostic of `src`.
fn at_text(src: &str) -> Vec<(&'static str, String)> {
    check(src)
        .lines(src)
        .into_iter()
        .map(|l| {
            (
                l.code,
                src[l.span.start as usize..l.span.end as usize].to_string(),
            )
        })
        .collect()
}

#[test]
fn a_shadowing_constant_is_not_imported_by_name() {
    // TV 7.57 (Rule 7.17): `us.Comma` shadows the built-in `Comma` in its
    // own module, so it is used qualified elsewhere.
    assert_eq!(
        at_text("import std.us.{Comma};\n"),
        [("shadowing_import", "Comma".to_string())]
    );
    // The name is not brought in: `Comma` stays the host key.
    assert_eq!(
        at_text("import std.us.{Comma, Plus};\nconst X = Plus;\nconst Y: HostKey = Comma;\n"),
        [("shadowing_import", "Comma".to_string())]
    );
}

#[test]
fn a_qualified_use_or_another_name_is_fine() {
    for src in [
        "import std.us;\nconst X = us.Comma;\n",
        "import std.us.{Exclamation};\nconst X = Exclamation;\n",
        "import std.jis.{Colon};\nconst X = Colon;\n",
    ] {
        assert_eq!(at_text(src), [], "{src}");
    }
}

#[test]
fn self_only_in_a_behavior() {
    // #67: only a behavior has an input source of its own (ch. 11, Rule
    // 7.19), wherever else `self` is written.
    let cases = [
        "fn me() -> InputSource { self; }\nkeymap keys { _ => A; }\n",
        "keymap keys { _ => if self == Key(K0) { A; } else { B; }; }\n",
        "base b { _ => if self == Key(K0) { A; } else { B; }; }\nkeymap keys(src) = b(src);\n",
        "keymap keys { _ => A; }\ntest t { assert self == Key(K0); }\n",
    ];
    for rest in cases {
        let src = with_hardware(rest);
        assert_eq!(
            at_text(&src),
            [("self_outside_behavior", "self".to_string())],
            "{rest}"
        );
    }
    // In a behavior, and in a constant (not compile-time, as before).
    let ok = with_hardware(
        "behavior mine() involves claim { if self == Key(K0) { claim A; }; }\nkeymap keys { _ => mine(); }\n",
    );
    assert_eq!(at_text(&ok), []);
    let constant = with_hardware("const X = self;\nkeymap keys { _ => A; }\n");
    assert_eq!(
        at_text(&constant),
        [("not_compile_time", "self".to_string())]
    );
}

#[test]
fn a_shadowing_import_is_reported_once() {
    // #79's deferred minor: a name listed twice was reported twice.
    let src = "import std.us.{Comma, Comma};\n";
    assert_eq!(at_text(src), [("shadowing_import", "Comma".to_string())]);
    assert_eq!(check(src).lines(src)[0].span.start, 15);
}

#[test]
fn every_built_in_table_is_shadowed() {
    // #79's deferred minor: a modifier, a consumer control and a host LED
    // name, as well as host keys.
    let m = (
        "std.m",
        "export const LShift: Int = 1;\nexport const Mute: Int = 2;\nexport const Num: Int = 3;\n",
    );
    for name in ["LShift", "Mute", "Num"] {
        let src = format!("import std.m.{{{name}}};\n");
        let lines = jobo_sema::check(&src, &jobo_sema::Modules(&[m])).lines(&src);
        let got: Vec<&str> = lines.iter().map(|l| l.code).collect();
        assert_eq!(got, ["shadowing_import"], "{name}");
    }
}
