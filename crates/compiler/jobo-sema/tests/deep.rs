//! Deep and wide legal programs: the evaluator neither overflows the
//! stack nor takes exponential or long time (plan 3b, Review Focus 1).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

use std::time::{Duration, Instant};

/// Checks `src` on a main thread's stack (8 MiB), where `jobo check`
/// runs: plan 3a's typing of a long call chain already needs it, and the
/// passes after it must need no more.
fn quick(src: &str) -> Vec<&'static str> {
    let src = src.to_owned();
    std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(move || {
            let started = Instant::now();
            let a = check(&src);
            let took = started.elapsed();
            assert!(took < Duration::from_secs(3), "took {took:?}");
            a.lines(&src).into_iter().map(|l| l.code).collect()
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn compile_time_arguments_through_a_doubling_call_chain() {
    let mut src = String::new();
    for i in 0..22 {
        src.push_str(&format!(
            "fn f{i}(const n: Int) -> Int {{ f{}(n) + f{}(n); }}\n",
            i + 1,
            i + 1
        ));
    }
    src.push_str("fn f22(const n: Int) -> Int { 10 % n; }\nfn g() -> Int { f0(3); }\n");
    assert_eq!(quick(&src), Vec::<&str>::new());
}

#[test]
fn nested_expressions_in_a_call_chain() {
    let mut src = String::new();
    for i in 0..16 {
        src.push_str(&format!("fn f{i}() -> Int {{ f{}()", i + 1));
        for _ in 0..240 {
            src.push_str(" + 1");
        }
        src.push_str("; }\n");
    }
    src.push_str("fn f16() -> Int { 0; }\nconst Top = f0();\n");
    assert_eq!(quick(&src), Vec::<&str>::new());
}

#[test]
fn many_functions_calling_twice() {
    let mut src = String::from("fn h0() -> Int { 1; }\n");
    for i in 1..60 {
        src.push_str(&format!(
            "fn h{i}() -> Int {{ h{}() - h{}(); }}\n",
            i - 1,
            i - 1
        ));
    }
    assert_eq!(quick(&src), Vec::<&str>::new());
}
