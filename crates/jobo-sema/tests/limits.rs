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
