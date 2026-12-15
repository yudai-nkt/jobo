//! Lowering the declarations of imported modules that a program reaches
//! (plan 6).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use jobo_sema::{Modules, check};

const MAIN: &str = "main = Firmware { hardware: Pad, keymap: keys };\n";

const NOOP: (&str, &str) = (
    "std.behaviors",
    "export behavior noop() { }\nexport behavior other() { claim A; }\n",
);

const M: (&str, &str) = (
    "std.m",
    "export fn twice(k: HostKey) -> KeyIntent { shifted(k); }\n\
     fn shifted(k: HostKey) -> KeyIntent { LShift + k; }\n",
);

fn accepted(
    imports: &str,
    body: &str,
    modules: &[(&str, &str)],
) -> (jobo_ir::Program, jobo_ir::Symbols) {
    let pre = common::keyboard(2);
    let src = format!("{imports}{pre}{body}{MAIN}");
    let a = check(&src, &Modules(modules));
    assert!(a.is_accepted(), "{:?}", a.lines(&src));
    (a.ir.expect("an IR"), a.symbols.expect("symbols"))
}

#[test]
fn noop_is_lowered() {
    let (_, symbols) = accepted(
        "import std.behaviors.{noop};\n",
        "keymap keys { K0 => noop(); K1 => A; }\n",
        &[NOOP],
    );
    assert_eq!(symbols.behaviors, vec!["std.behaviors.noop".to_string()]);
}

#[test]
fn only_what_is_reached_is_lowered() {
    let (ir, _) = accepted(
        "import std.behaviors.{noop};\n",
        "keymap keys { K0 => noop(); K1 => A; }\n",
        &[NOOP],
    );
    assert_eq!(ir.behaviors.len(), 1);
}

#[test]
fn a_helper_is_reached() {
    let (_, symbols) = accepted(
        "import std.m;\n",
        "keymap keys { K0 => m.twice(A); K1 => B; }\n",
        &[M],
    );
    let n = symbols.functions.len();
    assert!(n >= 2, "{:?}", symbols.functions);
    assert_eq!(
        symbols.functions[n - 2..],
        ["std.m.twice".to_string(), "std.m.shifted".to_string()]
    );
}

#[test]
fn one_module_is_one_unit() {
    let (ir, _) = accepted(
        "import std.behaviors;\nimport std.behaviors.{noop};\n",
        "keymap keys { K0 => noop(); K1 => behaviors.noop(); }\n",
        &[NOOP],
    );
    assert_eq!(ir.behaviors.len(), 1);
}

#[test]
fn the_entry_modules_numbers_do_not_move() {
    let (_, symbols) = accepted(
        "import std.m;\n",
        "fn mine() -> HostKey { C; }\nkeymap keys { K0 => m.twice(mine()); K1 => B; }\n",
        &[M],
    );
    assert_eq!(symbols.functions[0], "mine");
}

const BROKEN: (&str, &str) = (
    "std.m",
    "export fn f() -> HostKey { g(); }\nfn g() -> HostKey { 1; }\n",
);

#[test]
fn a_gap_in_the_library_is_reported_at_the_use() {
    let body = "keymap keys { K0 => m.f(); K1 => A; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.m;\n{pre}{body}{MAIN}");
    let a = check(&src, &Modules(&[BROKEN]));
    assert!(!a.is_accepted());
    let lines = a.lines(&src);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].code, "left_out");
    let at = src.find("m.f()").unwrap() as u32;
    assert!(
        lines[0].span.start >= at && lines[0].span.start < at + 5,
        "{lines:?}"
    );
    assert!(a.ir.is_none());
}

#[test]
fn an_unused_library_error_is_not_reported() {
    let (ir, _) = accepted(
        "import std.m;\n",
        "keymap keys { K0 => B; K1 => A; }\n",
        &[BROKEN],
    );
    assert!(ir.functions.len() == 1);
}

#[test]
fn a_library_warning_is_no_error() {
    // Final review, Important 2.
    let (ir, _) = accepted(
        "import std.m;\n",
        "keymap keys { K0 => if m.big() > 0 { A; } else { B; }; K1 => C; }\n",
        &[("std.m", "export fn big() -> Int { 2_000_000_000 * 2; }\n")],
    );
    assert_eq!(ir.functions.len(), 2);
}

#[test]
fn a_library_constant_with_an_error_is_reported_at_the_use() {
    // Final review, Important 3.
    let body = "keymap keys { K0 => m.Bad; K1 => A; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.m;\n{pre}{body}{MAIN}");
    let a = check(
        &src,
        &Modules(&[("std.m", "export const Bad: HostKey = 1;\n")]),
    );
    assert!(!a.is_accepted());
    let lines = a.lines(&src);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].code, "left_out");
    assert!(lines[0].message.contains("import"), "{lines:?}");
    let at = src.find("m.Bad").unwrap() as u32;
    assert_eq!(lines[0].span.start, at, "{lines:?}");
    assert!(a.ir.is_none());
}

/// The diagnostics' codes of `src` against the modules `modules`.
fn codes(src: &str, modules: &[(&str, &str)]) -> Vec<&'static str> {
    check(src, &Modules(modules))
        .lines(src)
        .into_iter()
        .map(|l| l.code)
        .collect()
}

#[test]
fn an_import_whose_signature_names_a_library_type_is_usable() {
    let m = (
        "std.m",
        "export type V = X | Y;\nexport fn f(v: V) -> Bool { true; }\n",
    );
    assert_eq!(codes("import std.m.{f};\n", &[m]), Vec::<&str>::new());
}

#[test]
fn an_import_whose_signature_names_input_source_is_usable() {
    let m = ("std.m", "export fn g(s: InputSource) -> Bool { true; }\n");
    assert_eq!(codes("import std.m.{g};\n", &[m]), Vec::<&str>::new());
}

#[test]
fn an_import_with_a_function_type_of_built_in_types_is_usable() {
    let m = (
        "std.m",
        "export fn apply(f: (Int) -> Int, x: Int) -> Int involves f { f(x); }\n",
    );
    assert_eq!(codes("import std.m.{apply};\n", &[m]), Vec::<&str>::new());
}

#[test]
fn an_imported_behaviors_guard_is_checked_at_the_use() {
    // Final review of plan 3c, Critical 3: the shape of `tap_or_hold`.
    let g = (
        "std.g",
        "export behavior gate(test p: (HostKey) -> Bool) involves await, p { match await { release(self) if p(A) => (); release(self) => (); }; }\n",
    );
    let body = "state flag: Bool = false;\nfn wr(k: HostKey) -> Bool involves writes { flag := true; true; }\nkeymap keys { K0 => gate(test: wr); K1 => A; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.g.{{gate}};\n{pre}{body}{MAIN}");
    assert_eq!(codes(&src, &[g]), ["effect_not_allowed_here"]);
}

#[test]
fn a_failing_library_declaration_is_left_out_at_its_use() {
    // Review Focus 4 of plan 3d: a library match on the program's input
    // source needs a branch for any value (Rule 10.8).
    let m = (
        "std.m",
        "export fn k(s: InputSource) -> Bool { match s { Key(_) => true; }; }\n\
         export behavior b() involves await, claim { if k(self) { claim A; }; match await { release(self) => (); }; }\n",
    );
    let body = "keymap keys { K0 => m.b(); K1 => A; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.m;\n{pre}{body}{MAIN}");
    assert_eq!(codes(&src, &[m]), ["left_out"]);
}

#[test]
fn guards_pass_through_two_libraries() {
    let b = (
        "std.b",
        "export behavior g(test p: (HostKey) -> Bool) involves await, p { match await { press(other _) if p(A) => (); release(self) => (); }; }\n",
    );
    let a = (
        "std.a",
        "import std.b.{g};\nexport behavior f(test p: (HostKey) -> Bool) involves p { become g(test: p); }\n",
    );
    let body = "state flag: Bool = false;\nfn wr(k: HostKey) -> Bool involves writes { flag := true; true; }\nkeymap keys { K0 => f(test: wr); K1 => A; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.a.{{f}};\n{pre}{body}{MAIN}");
    assert_eq!(codes(&src, &[a, b]), ["effect_not_allowed_here"]);
}

#[test]
fn a_library_may_pass_a_claiming_function_to_an_unguarded_parameter() {
    // Plan 3c counted every function-typed parameter of another library
    // as guarded, which rejected this.
    let b = (
        "std.b",
        "export fn apply(f: (Int) -> Int, x: Int) -> Int involves f { f(x); }\n",
    );
    let a = (
        "std.a",
        "import std.b.{apply};\nfn inc(x: Int) -> Int involves claim { claim C; x + 1; }\nexport fn two() -> Int involves claim { apply(inc, 1); }\nexport behavior t() involves claim { if two() == 2 { claim A; } else { claim B; }; }\n",
    );
    let (_, symbols) = accepted(
        "import std.a.{t};\n",
        "keymap keys { K0 => t(); K1 => A; }\n",
        &[a, b],
    );
    assert!(
        symbols.functions.iter().any(|f| f == "std.a.two"),
        "{:?}",
        symbols.functions
    );
}

#[test]
fn a_library_grid_fails_where_it_is_used() {
    let m = (
        "std.m",
        "export fn k(s: PhysicalKey) -> Int { match s { grid { 1 2; }; _ => 0; }; }\n\
         export behavior b() involves claim { match self { Key(j) => if k(j) == 1 { claim A; }; _ => (); }; }\n",
    );
    let body = "keymap keys { K0 => m.b(); K1 => A; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.m;\n{pre}{body}{MAIN}");
    assert_eq!(codes(&src, &[m]), ["left_out"]);
}

// The library's names avoid built-in constants' (`V`, `W`, `D` are host
// keys), which could not be imported by name (Rule 7.17).
const V: (&str, &str) = (
    "std.m",
    "export type Vt = Vx | Vy;\n\
     export type Wt = Wz;\n\
     export fn f(v: Vt) -> Bool { v == Vx; }\n\
     export const Dv: Vt = Vy;\n\
     export type Verdict = Tapped | Held | Undecided;\n\
     export fn first_decided(a: Verdict, b: Verdict) -> Verdict { if a == Undecided { b; } else { a; }; }\n",
);

fn program_codes(imports: &str, body: &str) -> Vec<&'static str> {
    let pre = common::keyboard(2);
    let src = format!("{imports}{pre}{body}{MAIN}");
    codes(&src, &[V])
}

const KEYS: &str = "keymap keys { K0 => A; K1 => B; }\n";

#[test]
fn an_imported_type_and_its_variants() {
    let body = format!("const R = f(Vy);\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{Vt, f};\n", &body),
        Vec::<&str>::new()
    );
}

#[test]
fn a_type_reached_two_ways_is_one() {
    // Review Focus 1 of plan 3d.
    let body = format!("fn v() -> Verdict {{ first_decided(Tapped, Undecided); }}\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{Verdict, first_decided};\n", &body),
        Vec::<&str>::new()
    );
}

#[test]
fn a_variant_needs_its_type_in_scope() {
    let body = format!("const R = f(Vy);\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{f};\n", &body),
        ["unknown_name"]
    );
}

#[test]
fn a_variant_through_a_module() {
    let body = format!("const R = m.f(m.Vt.Vy);\n{KEYS}");
    assert_eq!(program_codes("import std.m;\n", &body), Vec::<&str>::new());
}

#[test]
fn an_imported_type_mismatch() {
    let body = format!("const R = f(Wz);\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{Wt, f};\n", &body),
        ["type_mismatch"]
    );
}

#[test]
fn an_imported_enum_must_be_covered() {
    let body = format!("fn n(v: Vt) -> Int {{ match v {{ Vx => 1; }}; }}\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{Vt};\n", &body),
        ["not_exhaustive"]
    );
}

#[test]
fn an_imported_constant_of_a_library_type() {
    let body = format!("const R = f(Dv);\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{f, Dv};\n", &body),
        Vec::<&str>::new()
    );
}

#[test]
fn an_imported_constant_is_a_compile_time_value() {
    // Its value is the one its module computed: a divisor of 2, not 0.
    let body =
        format!("fn g(x: Int) -> Int {{ x / (if Dv == Vy {{ 2; }} else {{ 0; }}); }}\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{Vt, Dv};\n", &body),
        Vec::<&str>::new()
    );
    let body =
        format!("fn g(x: Int) -> Int {{ x / (if Dv == Vx {{ 2; }} else {{ 0; }}); }}\n{KEYS}");
    assert_eq!(
        program_codes("import std.m.{Vt, Dv};\n", &body),
        ["division_by_zero"]
    );
}

#[test]
fn an_imported_function_with_compile_time_parameters_is_not_a_value() {
    let m = (
        "std.m",
        "export fn scale(const n: Int, x: Int) -> Int { x * n; }\n",
    );
    let body = "const F: (Int, Int) -> Int = scale;\nkeymap keys { K0 => A; K1 => B; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.m.{{scale}};\n{pre}{body}{MAIN}");
    assert_eq!(codes(&src, &[m]), ["compile_time_function_value"]);
}

#[test]
fn a_type_through_a_module_in_a_signature() {
    // Final review of plan 3d, Important 1: `m.T` names the export `T`
    // (Rule 10.5), in a written type too.
    let body = format!("fn g(v: m.Vt) -> Bool {{ m.f(v); }}\n{KEYS}");
    assert_eq!(program_codes("import std.m;\n", &body), Vec::<&str>::new());
}

#[test]
fn a_library_signature_through_a_module() {
    let b = (
        "std.b",
        "export type T = Tx | Ty;\nexport fn is_x(t: T) -> Bool { t == Tx; }\n",
    );
    let c = (
        "std.c",
        "import std.b;\nexport fn mk() -> b.T { b.T.Ty; }\nexport fn yes() -> Bool { b.is_x(mk()); }\n",
    );
    let (_, symbols) = accepted(
        "import std.c.{yes};\n",
        "keymap keys { K0 => if yes() { A; } else { B; }; K1 => A; }\n",
        &[b, c],
    );
    assert!(
        symbols.functions.iter().any(|f| f == "std.c.yes"),
        "{:?}",
        symbols.functions
    );
}

/// `body` with module `m` and the standard keymap, as codes.
fn codes_with(imports: &str, body: &str, m: (&str, &str)) -> Vec<&'static str> {
    let pre = common::keyboard(2);
    let src = format!("{imports}{pre}{body}{KEYS}{MAIN}");
    codes(&src, &[m])
}

#[test]
fn a_constant_calling_a_library_function_is_compile_time() {
    // #69: a divisor must be compile-time (Rule 7.8).
    let imports = "import std.m.{Verdict, first_decided};\n";
    let held = "const W: Verdict = first_decided(Undecided, Held);\n\
                fn g(x: Int) -> Int { x / (if W == Held { 2; } else { 0; }); }\n";
    assert_eq!(codes_with(imports, held, V), Vec::<&str>::new());
    let tapped = held.replace("W == Held", "W == Tapped");
    assert_eq!(codes_with(imports, &tapped, V), ["division_by_zero"]);
}

#[test]
fn a_key_crosses_into_a_library_function() {
    // Review Focus 1.
    let k = (
        "std.k",
        "export fn same(a: PhysicalKey, b: PhysicalKey) -> Bool { a == b; }\n",
    );
    let imports = "import std.k.{same};\n";
    let differ = "fn g(x: Int) -> Int { x / (if same(K0, K1) { 0; } else { 2; }); }\n";
    assert_eq!(codes_with(imports, differ, k), Vec::<&str>::new());
    let equal = "fn g(x: Int) -> Int { x / (if same(K0, K0) { 0; } else { 2; }); }\n";
    assert_eq!(codes_with(imports, equal, k), ["division_by_zero"]);
}

#[test]
fn a_library_function_through_a_constant() {
    let imports = "import std.m.{Verdict, first_decided};\n";
    let body = "const F: (Verdict, Verdict) -> Verdict = first_decided;\n\
                fn g(x: Int) -> Int { x / (if F(Undecided, Held) == Held { 2; } else { 0; }); }\n";
    assert_eq!(codes_with(imports, body, V), Vec::<&str>::new());
    let zero = body.replace("== Held {", "== Tapped {");
    assert_eq!(codes_with(imports, &zero, V), ["division_by_zero"]);
}

#[test]
fn a_function_value_comes_back() {
    // Review Focus 3: the entry's function, kept by a library function,
    // is the entry's when called.
    let s = (
        "std.s",
        "export fn keep(f: (Int) -> Int) -> (Int) -> Int { f; }\n",
    );
    // Through a constant: a call of a call's result is run-time, in one
    // module too (plan 3c).
    let body = "fn inc(x: Int) -> Int { x + 1; }\n\
                const K: (Int) -> Int = keep(inc);\n\
                fn g(x: Int) -> Int { x / (K(1) - 2); }\n";
    assert_eq!(
        codes_with("import std.s.{keep};\n", body, s),
        ["division_by_zero"]
    );
}

#[test]
fn a_library_problem_is_reported_at_the_call() {
    // Review Focus 4.
    let p = (
        "std.p",
        "export fn bad() -> KeyIntent { intent(A, add: #{LShift}, suppress: #{LShift}); }\n",
    );
    let imports = "import std.p.{bad};\n";
    let body = "const I = bad();\n";
    let pre = common::keyboard(2);
    let src = format!("{imports}{pre}{body}{KEYS}{MAIN}");
    let lines = check(&src, &Modules(&[p])).lines(&src);
    let codes: Vec<&str> = lines.iter().map(|l| l.code).collect();
    assert_eq!(codes, ["intent_conflict"]);
    let at = src.find(body).unwrap() as u32;
    assert!(
        lines[0].span.start >= at && lines[0].span.end <= at + body.len() as u32,
        "{lines:?}"
    );
}

#[test]
fn a_broken_library_constant_fails_every_use() {
    // A library constant with an error fails every declaration that
    // refers to it, where the program uses them (Rule 9.1).
    let m = (
        "std.m",
        "const F: (Int) -> Int = fn(x: Int) -> Int { x / 0; };\n\
         export fn a(x: Int) -> Int { F(x); }\n\
         export fn b(x: Int) -> Int { F(x) + 1; }\n",
    );
    let body = "keymap keys { K0 => if m.a(1) == 1 { A; } else { B; }; K1 => if m.b(1) == 1 { A; } else { B; }; }\n";
    let pre = common::keyboard(2);
    let src = format!("import std.m;\n{pre}{body}{MAIN}");
    assert_eq!(codes(&src, &[m]), ["left_out", "left_out"]);
}

#[test]
fn a_problem_in_a_library_anonymous_function_is_reported_at_the_call() {
    // Final review, Important 1: through a function value. The library
    // is padded so that its own offset of the conflict falls on the
    // entry's other, sound `intent`, inside the same constant.
    let body = "const G: () -> KeyIntent = MK;\n\
                const I: Bool = G() == intent(B, add: #{LCtrl}, suppress: #{LAlt});\n";
    let imports = "import std.p.{MK};\n";
    let pre = common::keyboard(2);
    let src = format!("{imports}{pre}{body}{KEYS}{MAIN}");
    let target = src.find("intent(B").unwrap();
    let core = "export const MK: () -> KeyIntent = fn() -> KeyIntent { intent(A, add: #{LShift}, suppress: #{LShift}); };\n";
    let at = core.find("intent(A").unwrap();
    assert!(target > at + 4);
    let lib = format!("//{}\n{core}", "x".repeat(target - at - 3));
    assert_eq!(lib.find("intent(A").unwrap(), target);
    let lines = check(&src, &Modules(&[("std.p", lib.as_str())])).lines(&src);
    let codes: Vec<&str> = lines.iter().map(|l| l.code).collect();
    assert_eq!(codes, ["intent_conflict"], "{lines:?}");
    let call = src.find("G() ==").unwrap() as u32;
    assert_eq!(lines[0].span.start, call, "{lines:?}");
}

#[test]
fn an_imported_type_is_named_with_its_module() {
    // #71's deferred minor: an entry type named like a library type gave
    // "expected `Verdict`, found `Verdict`".
    let pre = common::keyboard(2);
    let src = format!(
        "import std.m;\n{pre}type Verdict = Yes | No;\n\
         const R: Verdict = m.first_decided(m.Verdict.Tapped, m.Verdict.Held);\n\
         keymap keys {{ K0 => A; K1 => B; }}\n{MAIN}"
    );
    let lines = check(&src, &Modules(&[V])).lines(&src);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].code, "type_mismatch");
    assert!(
        lines[0].message.contains("`std.m.Verdict`"),
        "{}",
        lines[0].message
    );
}

#[test]
fn a_match_on_a_library_result_is_compile_time() {
    // #72's test gap: a library function's result, matched, is a
    // compile-time value (Rule 7.10), here as a divisor.
    let pre = common::keyboard(2);
    let src = format!(
        "import std.m.{{Verdict, first_decided}};\n{pre}\
         const R = match first_decided(Undecided, Held) {{ Held => 2; _ => 0; }};\n\
         fn g(x: Int) -> Int {{ x / R; }}\n\
         keymap keys {{ K0 => A; K1 => B; }}\n{MAIN}"
    );
    assert_eq!(codes(&src, &[V]), Vec::<&str>::new());
    let zero = src.replace("Held => 2", "Held => 0");
    assert_eq!(codes(&zero, &[V]), ["division_by_zero"]);
}
