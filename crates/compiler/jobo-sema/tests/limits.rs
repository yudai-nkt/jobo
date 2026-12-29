//! Sema lists every structure up to its own limit, past the bytecode's
//! (plan 3, Task 1).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::{check, keyboard};

use jobo_bytecode::Limit;

/// `n` behaviors `b0`…, a function that picks one by a state variable,
/// and a keymap entry that passes three picks to `f`: `n`³ structures
/// made at one place.
fn many(n: u32) -> String {
    let mut src = keyboard(2);
    for i in 0..n {
        src.push_str(&format!("behavior b{i}() {{ }}\n"));
    }
    src.push_str("fn pick(i: Int) -> Behavior {\n  match i {\n");
    for i in 0..n - 1 {
        src.push_str(&format!("    {i} => b{i}();\n"));
    }
    src.push_str(&format!("    _ => b{}();\n  }};\n}}\n", n - 1));
    src.push_str(
        "state which: Int = 0;\n\
         behavior f(a: Behavior, b: Behavior, c: Behavior) { become a; }\n\
         keymap keys {\n\
           K0 => f(a: pick(i: which), b: pick(i: which), c: pick(i: which));\n\
           _ => A;\n\
         }\n\
         main = Firmware { hardware: Pad, keymap: keys };\n",
    );
    src
}

#[test]
fn many_structures_are_accepted_by_check() {
    let src = many(17);
    let a = check(&src);
    assert!(a.is_accepted(), "{:?}", a.lines(&src));
    let ir = a.ir.expect("lowered");
    // The three base structures, each `b`, and each `f(…)`.
    assert_eq!(ir.structures.len(), 3 + 17 + 17 * 17 * 17);
    assert_eq!(jobo_ir::to_bytecode(&ir), Err(Limit::Structures));
}

#[test]
fn too_many_to_list_is_an_error() {
    let src = many(41);
    let a = check(&src);
    let codes: Vec<&str> = a.lines(&src).into_iter().map(|l| l.code).collect();
    assert_eq!(codes, ["implementation_limit"]);
}

/// A behavior that claims `n` keys in a loop, made with `arg`.
fn claim_loop(arg: &str) -> String {
    claim_loop_with(
        "0..n",
        "release(self) => ();",
        "",
        &format!("burst(n: {arg})"),
    )
}

/// `burst(n)` claiming `A` for each of `range`, waiting with `arms`;
/// `extra` declarations, and `entry` for `K0`.
fn claim_loop_with(range: &str, arms: &str, extra: &str, entry: &str) -> String {
    let mut src = keyboard(2);
    src.push_str(&format!(
        "{extra}behavior burst(n: Int) {{\n\
           for i in {range} {{ claim A; }};\n\
           match await {{ {arms} }};\n\
         }}\n\
         keymap keys {{ K0 => {entry}; _ => A; }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    ));
    src
}

fn claims_of(src: &str) -> u32 {
    let a = check(src);
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    jobo_ir::bounds(&a.ir.expect("lowered"))
        .map(|b| b.claims)
        .expect("counted")
}

#[test]
fn a_claim_loop_sized_through_a_function_is_counted() {
    let src = claim_loop_with(
        "0..halve(n: n)",
        "release(self) => ();",
        "fn halve(n: Int) -> Int { n / 2; }\n",
        "burst(n: 6)",
    );
    assert_eq!(claims_of(&src), 4);
}

#[test]
fn a_claim_loop_handed_on_is_counted() {
    let src = claim_loop_with(
        "0..n",
        "release(self) => ();",
        "behavior via(n: Int) { become burst(n: n); }\n",
        "via(n: 3)",
    );
    assert_eq!(claims_of(&src), 4);
}

#[test]
fn a_growing_bound_is_reported_at_the_loop() {
    let src = claim_loop_with(
        "0..n",
        "release(self) => (); press(other) => { take; become burst(n: n + 1); };",
        "",
        "burst(n: 1)",
    );
    let a = check(&src);
    let index = jobo_syntax::LineIndex::new(&src);
    let found: Vec<(u32, &str)> = a
        .lines(&src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect();
    let line = src.lines().position(|l| l.contains("for i in")).unwrap() as u32 + 1;
    assert_eq!(found, [(line, "left_out")]);
}

#[test]
fn a_claim_loop_is_sized_by_its_construction() {
    let src = claim_loop("3");
    let a = check(&src);
    assert!(a.is_accepted(), "{:?}", a.lines(&src));
    let ir = a.ir.expect("lowered");
    assert_eq!(jobo_ir::bounds(&ir).map(|b| b.claims), Ok(4));
}

#[test]
fn a_claim_loop_sized_by_size_is_counted() {
    // `size(…)` is compile-time evaluable (Rule 7.10), so the count
    // evaluates it.
    let src = claim_loop("size(#{A, B})");
    let a = check(&src);
    assert!(a.is_accepted(), "{:?}", a.lines(&src));
    let ir = a.ir.expect("lowered");
    assert_eq!(jobo_ir::bounds(&ir).map(|b| b.claims), Ok(3));
}

/// `rest` on a keyboard of two keys, with `main`.
fn program(rest: &str) -> String {
    let mut src = keyboard(2);
    src.push_str(rest);
    src.push_str("main = Firmware { hardware: Pad, keymap: keys };\n");
    src
}

#[test]
fn a_behavior_never_made_is_not_counted() {
    let src = program(
        "behavior nothing() { }\n\
         behavior hold(n: Int) { for i in 0..n { claim A; }; match await { release(self) => (); }; }\n\
         keymap keys { K0 => nothing(); _ => nothing(); }\n",
    );
    // The least count: one held item, and one for a tap's instant.
    assert_eq!(claims_of(&src), 2);
}

#[test]
fn a_call_through_a_function_value_counts_what_it_calls() {
    // `claims` is called by name with 2; `f(3)` calls `twice`, which
    // claims nothing.
    let src = program(
        "behavior nothing() { }\n\
         fn claims(n: Int) -> () { for i in 0..n { claim A; }; }\n\
         fn twice(x: Int) -> Int { x * 2; }\n\
         behavior user() {\n\
           claims(n: 2);\n\
           let f = twice;\n\
           let m = f(3);\n\
           match await { release(self) => (); };\n\
         }\n\
         keymap keys { K0 => user(); _ => nothing(); }\n",
    );
    assert_eq!(claims_of(&src), 3);
}

/// `grab(s)` claims each host key of `s`, made by `entry` for `K0`.
fn set_loop(extra: &str, element: &str, entry: &str) -> String {
    program(&format!(
        "{extra}behavior grab(s: Set<{element}>) {{\n\
           for k in s {{ claim k; }};\n\
           match await {{ release(self) => (); }};\n\
         }}\n\
         keymap keys {{ K0 => {entry}; _ => A; }}\n"
    ))
}

#[test]
fn a_claim_loop_over_a_set_is_sized_by_the_set() {
    // Known when the behavior is made: its size, and one for a tap's
    // instant (https://github.com/yudai-nkt/jobo/issues/110).
    let src = set_loop("", "HostKey", "grab(s: #{A, B, C})");
    assert_eq!(claims_of(&src), 4);
}

#[test]
fn a_claim_loop_over_an_unknown_set_is_sized_by_its_element_type() {
    // A set read from shared state is not known: every modifier.
    let src = set_loop(
        "state held: Set<Modifier> = #{};\n",
        "Modifier",
        "grab(s: held)",
    );
    assert_eq!(claims_of(&src), 8 + 1);
}
