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
    let mut src = keyboard(2);
    src.push_str(&format!(
        "behavior burst(n: Int) {{\n\
           for i in 0..n {{ claim A; }};\n\
           match await {{ release(self) => (); }};\n\
         }}\n\
         keymap keys {{ K0 => burst(n: {arg}); _ => A; }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    ));
    src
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
fn a_claim_loop_the_count_cannot_size_is_left_out() {
    // `size(…)` is compile-time, but the count evaluates only sums and
    // products of integers.
    let src = claim_loop("size(#{A, B})");
    let a = check(&src);
    let codes: Vec<&str> = a.lines(&src).into_iter().map(|l| l.code).collect();
    assert_eq!(codes, ["left_out"], "{:?}", a.lines(&src));
}
