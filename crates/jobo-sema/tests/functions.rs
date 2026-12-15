//! Function types and function values (Rule 7.13), within one module.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;
use jobo_sema::{DiagKind, Feature};

/// The (line, code) of every diagnostic of `src` that the checker
/// gives: the lowering's `left_out` for what it cannot run yet is left
/// aside (the tests of `jobo-scenario` run these programs).
fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(a.syntax.is_empty(), "syntax errors in {src:?}");
    let mut out: Vec<(u32, &'static str)> = a
        .semantic
        .iter()
        .filter(|d| {
            !matches!(
                d.kind,
                DiagKind::LeftOut {
                    feature: Feature::NotRun
                }
            )
        })
        .map(|d| (index.line_col(d.span.start).0, d.code()))
        .collect();
    out.sort();
    out
}

/// The keys K0, K1, with `rest` from line 4 and `main` after it.
fn program(rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D2 = P2; D3 = P3; }}; }}\n\
         hardware Pad {{ board: Bd; keys {{ K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); }}; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }}\n\
         {rest}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    )
}

/// TV 7.18's `when_key`, not exported (Rule 10.4 is a later item).
const WHEN_KEY: &str = "behavior when_key(test p: (HostKey) -> Bool, key k: HostKey, then t: Behavior) involves claim, p, t {\n  if p(k) { become t; } else { tap k; };\n}";

#[test]
fn a_closure_is_an_error() {
    // TV 7.54.
    let src = "state k: HostKey = Escape;\nfn equals(k: HostKey) -> (HostKey) -> Bool { fn(x) { x == k; }; }";
    assert_eq!(found(src), [(2, "closure")]);
}

#[test]
fn closures_and_function_values_in_state() {
    // TV 7.21.
    let src = program(&format!(
        "{WHEN_KEY}\n\
         fn is_letter(k: HostKey) -> Bool {{ k == A; }}\n\
         fn equals(k: HostKey) -> (HostKey) -> Bool {{ fn(x) {{ x == k; }}; }}\n\
         state check: (HostKey) -> Bool = is_letter;\n\
         keymap keys {{ K0 => when_key(test: fn(x) {{ x == A; }}, key: A, then: B); _ => A; }}"
    ));
    assert_eq!(found(&src), [(8, "closure"), (9, "compile_time_state")]);
}

#[test]
fn self_in_an_anonymous_function_is_a_closure() {
    let src = program(
        "behavior b() involves await {\n  let f = fn(s: InputSource) -> Bool { s == self; };\n  match await { release(self) => (); };\n}\nkeymap keys { _ => b(); }",
    );
    assert_eq!(found(&src), [(5, "closure")]);
}

#[test]
fn a_wait_bound_name_is_a_closure() {
    let src = program(
        "behavior b() involves await {\n  match await {\n    press(other s) => { let f = fn(x: InputSource) -> Bool { x == s; }; };\n    release(self) => ();\n  };\n}\nkeymap keys { _ => b(); }",
    );
    assert_eq!(found(&src), [(6, "closure")]);
}

#[test]
fn an_anonymous_parameter_may_not_shadow() {
    let src = "fn g(x: Int) -> Int {\n  let f = fn(x: Int) -> Int { x; };\n  x;\n}";
    assert_eq!(found(src), [(2, "shadowing")]);
}

#[test]
fn an_anonymous_function_of_its_own_names_is_fine() {
    let src = "const N = 3;\nfn g(y: Int) -> Int {\n  let f = fn(x: Int) -> Int { let z = x + N; z; };\n  y;\n}";
    assert_eq!(found(src), []);
}

/// TV 7.18's two functions.
const LETTERS: &str = "state caps: Bool = false;\nfn is_letter(k: HostKey) -> Bool { k == A || k == B; }\nfn letter_when_caps(k: HostKey) -> Bool { caps && is_letter(k); }";

#[test]
fn a_function_passed_to_a_behavior() {
    // TV 7.18, without `export`.
    let src = program(&format!(
        "{LETTERS}\n{WHEN_KEY}\nkeymap keys {{ K0 => when_key(test: is_letter, key: A, then: B); K1 => when_key(test: letter_when_caps, key: A, then: B); }}"
    ));
    assert_eq!(found(&src), []);
}

#[test]
fn a_function_of_the_wrong_type() {
    let src = program(&format!(
        "{WHEN_KEY}\nfn yes(k: HostKey) -> Int {{ 1; }}\nkeymap keys {{ K0 => when_key(test: yes, key: A, then: B); _ => A; }}"
    ));
    assert_eq!(found(&src), [(8, "type_mismatch")]);
}

#[test]
fn an_anonymous_function_takes_its_types_from_the_site() {
    let src = program(&format!(
        "{WHEN_KEY}\nkeymap keys {{ K0 => when_key(test: fn(x) {{ x == A; }}, key: A, then: B); _ => A; }}"
    ));
    assert_eq!(found(&src), []);
}

#[test]
fn a_call_through_a_local() {
    let src = "fn is_letter(k: HostKey) -> Bool { k == A; }\nfn is_digit(k: HostKey) -> Bool { k == N1; }\nfn pick(c: Bool, k: HostKey) -> Bool {\n  let g = if c { is_letter; } else { is_digit; };\n  g(k);\n}";
    assert_eq!(found(src), []);
}

#[test]
fn a_call_through_a_field() {
    let src = "type Rules = { check: (HostKey) -> Bool };\nfn apply(r: Rules, k: HostKey) -> Bool { r.check(k); }";
    assert_eq!(found(src), []);
}

#[test]
fn a_named_argument_through_a_value() {
    let src = "fn apply(p: (HostKey) -> Bool) -> Bool {\n  p(k: A);\n}";
    assert_eq!(found(src), [(2, "unknown_argument")]);
}

#[test]
fn a_behavior_name_is_not_a_value() {
    let src = format!("{WHEN_KEY}\nfn f() -> Behavior {{\n  let b = when_key;\n  A;\n}}");
    assert_eq!(found(&src), [(5, "not_a_value")]);
}

#[test]
fn effects_through_a_parameter() {
    // `when_key` calls `p` without naming it in its list.
    let src = program(
        "behavior when_key(test p: (HostKey) -> Bool, key k: HostKey, then t: Behavior) involves claim, t {\n  if p(k) { become t; } else { tap k; };\n}\nkeymap keys { _ => A; }",
    );
    assert_eq!(found(&src), [(5, "effect_not_listed")]);
}

const FLAG: &str = "state flag: Bool = false;\nfn reads_flag(k: HostKey) -> Bool { flag; }\nfn pure(k: HostKey) -> Bool { k == A; }";

#[test]
fn a_call_through_a_local_unites_its_candidates() {
    // Review Focus 1.
    let src = format!(
        "{FLAG}\nfn pick(c: Bool, k: HostKey) -> Bool involves claim {{\n  let g = if c {{ reads_flag; }} else {{ pure; }};\n  g(k);\n}}"
    );
    assert_eq!(found(&src), [(6, "effect_not_listed")]);
    let src = format!(
        "{FLAG}\nfn pick(c: Bool, k: HostKey) -> Bool involves reads {{\n  let g = if c {{ reads_flag; }} else {{ pure; }};\n  g(k);\n}}"
    );
    assert_eq!(found(&src), []);
}

#[test]
fn an_anonymous_function_is_a_function() {
    let src = "fn g() -> Int {\n  let f = fn(x: Int) -> Int { match await { after(1ms) => (); }; x; };\n  1;\n}";
    assert_eq!(found(src), [(2, "effect_not_allowed_here")]);
    // In a behavior, which may wait, its body is still a function's.
    let src = "behavior b() involves await {\n  let f = fn(x: Int) -> Int { match await { after(1ms) => (); }; x; };\n  match await { after(1ms) => (); };\n}";
    assert_eq!(found(src), [(2, "effect_not_allowed_here")]);
    let src = "behavior b() involves await {\n  let f = fn(x: Int) -> Int { become A; x; };\n  match await { after(1ms) => (); };\n}";
    assert_eq!(found(src), [(2, "effect_not_allowed_here")]);
}

#[test]
fn an_anonymous_functions_effects_count_where_it_is_called() {
    let src = "state flag: Bool = false;\nfn g() -> Int involves claim {\n  let f = fn() -> Bool { flag; };\n  tap A;\n  1;\n}";
    assert_eq!(found(src), []);
    let src = "state flag: Bool = false;\nfn h() -> Bool involves claim {\n  let f = fn() -> Bool { flag; };\n  tap A;\n  f();\n}";
    assert_eq!(found(src), [(5, "effect_not_listed")]);
}

/// A behavior that asks `p` in a guard, and a function that writes.
const GATE: &str = "state seen: Bool = false;\nfn noting(k: HostKey) -> Bool { seen := true; true; }\nbehavior gate(test p: (HostKey) -> Bool) involves await, p {\n  match await { release(self) if p(A) => (); release(self) => (); };\n}";

#[test]
fn a_guard_through_a_parameter_is_checked_at_the_use() {
    let src = program(&format!(
        "{GATE}\nkeymap keys {{ K0 => gate(test: noting); _ => A; }}"
    ));
    assert_eq!(found(&src), [(9, "effect_not_allowed_here")]);
}

#[test]
fn a_guarded_parameter_passed_on() {
    // Review Focus 2.
    let src = program(&format!(
        "{GATE}\nbehavior outer(test q: (HostKey) -> Bool) involves await, q {{ become gate(test: q); }}\nkeymap keys {{ K0 => outer(test: noting); _ => A; }}"
    ));
    assert_eq!(found(&src), [(10, "effect_not_allowed_here")]);
}

#[test]
fn a_reading_argument_for_a_guard_is_fine() {
    let src = program(&format!(
        "{GATE}\nfn looks(k: HostKey) -> Bool {{ seen; }}\nkeymap keys {{ K0 => gate(test: looks); _ => A; }}"
    ));
    assert_eq!(found(&src), []);
}

#[test]
fn a_call_through_a_value_may_carry_a_claim_across_iterations() {
    // Rule 5.17: `grab` leaves `A` claimed and is used as a value, so a
    // call through a value may leave a claim begun.
    let b = "behavior b(f: (Int) -> Bool) involves await, claim, f {\n  loop {\n    f(1);\n    match await { release(self) => return; press(other) => (); };\n  };\n}";
    let src = format!(
        "fn grab(n: Int) -> Bool {{ claim A; true; }}\n{b}\nfn use_it() -> Behavior {{ b(f: grab); }}"
    );
    assert_eq!(found(&src), [(4, "claim_across_iterations")]);
    // No function used as a value leaves one.
    let src = format!(
        "fn grab(n: Int) -> Bool {{ claim A; true; }}\nfn calm(n: Int) -> Bool {{ true; }}\n{b}\nfn use_it() -> Behavior {{ grab(1); b(f: calm); }}"
    );
    assert_eq!(found(&src), []);
}

#[test]
fn a_function_with_a_compile_time_parameter_as_a_value() {
    // TV 7.51.
    let src = "fn wrap(i: Int, const n: Int) -> Int { i % n; }\nconst WrapFn = wrap;";
    assert_eq!(found(src), [(2, "compile_time_function_value")]);
    // An implicit one: `n` is a divisor (Rule 7.8).
    let src = "fn wrap(i: Int, n: Int) -> Int { i % n; }\nconst WrapFn = wrap;";
    assert_eq!(found(src), [(2, "compile_time_function_value")]);
}

#[test]
fn an_anonymous_function_with_a_divisor_parameter() {
    // Review Focus 3.
    let src = "fn apply(f: (Int) -> Int) -> Int { f(5); }\nfn g() -> Int { apply(fn(x: Int) -> Int { 10 / x; }); }";
    assert_eq!(found(src), [(2, "compile_time_function_value")]);
}

#[test]
fn a_parameter_returning_a_behavior_is_reported_once() {
    // TV 6.18, as the vector gives it: nothing follows from the excluded
    // parameter, and `A`, an argument, is not a behavior performed.
    let src = "behavior make_then(make m: (HostKey) -> Behavior) involves await { become m(A); }";
    assert_eq!(found(src), [(1, "function_returns_behavior")]);
}

#[test]
fn arguments_of_a_call_through_a_value_are_not_its_effects() {
    let src = "fn apply(f: (HostKey) -> Bool, k: HostKey) -> Bool { f(k); }\nfn g() -> Bool { apply(fn(x) { x == A; }, B); }\nkeymap keys { _ => if g() { A; } else { B; }; }";
    let src = program(src);
    assert_eq!(found(&src), []);
}

// ---- Final review of plan 3c ----

const WR: &str =
    "state flag: Bool = false;\nfn wr(k: HostKey) -> Bool involves writes { flag := true; true; }";

#[test]
fn a_function_in_a_record_argument_through_a_value() {
    // Critical 1: `apply`'s list names `r`, whose argument holds `wr`.
    let src = format!(
        "{WR}\ntype Rules = {{ check: (HostKey) -> Bool }};\nfn apply(r: Rules, k: HostKey) -> Bool involves r {{ r.check(k); }}\nfn via(k: HostKey) -> Bool involves reads {{ let g = apply; g(Rules {{ check: wr }}, k); }}"
    );
    assert_eq!(found(&src), [(5, "effect_not_listed")]);
}

/// `gate` asks its parameter in a guard; `mk` builds one.
const MK: &str = "behavior gate(test p: (HostKey) -> Bool) involves await, p { match await { release(self) if p(A) => (); release(self) => (); }; }\nfn mk(p: (HostKey) -> Bool) -> Behavior { gate(test: p); }";

#[test]
fn a_guard_through_a_value_is_checked_at_the_use() {
    // Critical 2.
    let src = format!(
        "{WR}\n{MK}\nbehavior outer() involves await, writes {{ let m = mk; become m(wr); }}"
    );
    assert_eq!(found(&src), [(5, "effect_not_allowed_here")]);
    // An anonymous function that builds one.
    let src = format!(
        "{WR}\n{MK}\nbehavior outer() involves await, writes {{ let m = fn(q: (HostKey) -> Bool) -> Behavior {{ gate(test: q); }}; become m(wr); }}"
    );
    assert_eq!(found(&src), [(5, "effect_not_allowed_here")]);
}

#[test]
fn a_behavior_returned_through_a_value_is_not_performed_by_the_call() {
    // Important 1: building a behavior performs none of its effects.
    let src = program(&format!(
        "state flag: Bool = false;\nfn rd(k: HostKey) -> Bool involves reads {{ flag; }}\n{MK}\nconst M: ((HostKey) -> Bool) -> Behavior = mk;\nfn f() -> Behavior {{ let m = mk; m(rd); }}\nkeymap keys {{ K0 => M(rd); _ => f(); }}"
    ));
    assert_eq!(found(&src), []);
}

#[test]
fn rule_6_3_for_an_anonymous_functions_parameter() {
    let src = "behavior noop() { }\nfn t(k: HostKey) -> Behavior { let h = fn(b: () -> Behavior) -> Behavior { b(); }; h(fn() -> Behavior { noop(); }); }";
    assert_eq!(found(src), [(2, "function_returns_behavior")]);
}

#[test]
fn a_call_through_a_constant_is_compile_time() {
    let src = "fn ident(x: Int) -> Int { x; }\nconst F: (Int) -> Int = ident;\nfn h() -> Int { 10 / F(2); }\nfn m() -> Int { var s = 0; for i in 0..F(3) { s := s + i; }; s; }";
    assert_eq!(found(src), []);
}
