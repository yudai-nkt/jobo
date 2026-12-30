//! Compile-time evaluation has the meaning run-time evaluation has (Rule
//! 7.10). The two are implemented apart: the checker's evaluator and the
//! interpreter with `jobo_ir::arith`. Each case computes one function
//! once at compile time, in a constant, and once at run time, in a test
//! block's assertion (which is not a compile-time context), and the test
//! block compares them.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::STD;
use jobo_scenario::{TestResult, run_test};
use jobo_sema::Modules;

/// A case: a name, the function's parameters and result type, its body,
/// and the arguments of the call.
struct Case {
    name: &'static str,
    params: &'static str,
    ret: &'static str,
    body: &'static str,
    args: &'static str,
}

const fn case(
    name: &'static str,
    params: &'static str,
    ret: &'static str,
    body: &'static str,
    args: &'static str,
) -> Case {
    Case {
        name,
        params,
        ret,
        body,
        args,
    }
}

const CASES: &[Case] = &[
    // Rule 7.8: saturation, left to right, truncation, sign of `%`.
    case("add_max", "x: Int", "Int", "x + 1", "Int.MAX"),
    case("sub_min", "x: Int", "Int", "x - 1", "Int.MIN"),
    case("mul_over", "x: Int", "Int", "x * 2", "Int.MAX"),
    case("mul_under", "x: Int", "Int", "x * 2", "Int.MIN"),
    case("neg_min", "x: Int", "Int", "-x", "Int.MIN"),
    case("div_truncates", "x: Int", "Int", "x / 2", "-7"),
    case("div_min_by_minus_one", "x: Int", "Int", "x / -1", "Int.MIN"),
    case("rem_negative_left", "x: Int", "Int", "x % 3", "-5"),
    case("rem_negative_right", "x: Int", "Int", "x % -3", "5"),
    case("left_to_right", "x: Int", "Int", "x + 1 - 1", "Int.MAX"),
    case("precedence", "x: Int", "Int", "x * 3 + 1", "1000000000"),
    case("compare_min", "x: Int", "Bool", "x < 0", "Int.MIN"),
    // Rule 7.9: durations saturate at 0us and Duration.MAX.
    case(
        "dur_below_zero",
        "d: Duration",
        "Duration",
        "d - 200ms",
        "100ms",
    ),
    case(
        "dur_add_max",
        "d: Duration",
        "Duration",
        "d + 1us",
        "Duration.MAX",
    ),
    case(
        "dur_times_negative",
        "k: Int",
        "Duration",
        "200ms * k",
        "-1",
    ),
    case(
        "dur_times_over",
        "d: Duration",
        "Duration",
        "d * 2",
        "Duration.MAX",
    ),
    case("dur_compare", "d: Duration", "Bool", "d >= 1s", "999ms"),
    // Rule 3.12: key intents formed by addition.
    case("intent_add", "x: HostKey", "KeyIntent", "LShift + x", "A"),
    case(
        "intent_two_mods",
        "x: HostKey",
        "KeyIntent",
        "LShift + LCtrl + x",
        "A",
    ),
    case(
        "intent_written",
        "x: HostKey",
        "KeyIntent",
        "intent(x, add: #{LShift}, suppress: #{RShift})",
        "A",
    ),
    // Sets, options, records and enumerations.
    case(
        "set_union",
        "m: Modifier",
        "Set<Modifier>",
        "#{LShift} | #{m}",
        "LCtrl",
    ),
    case(
        "set_member",
        "m: Modifier",
        "Bool",
        "m in #{LShift, LCtrl}",
        "LCtrl",
    ),
    case(
        "option",
        "x: HostKey",
        "Option<HostKey>",
        "if x == A { Some(x); } else { None; }",
        "A",
    ),
    case(
        "record_field",
        "x: Int",
        "P",
        "var p = P { a: x, b: 0 }; p.b := x + 1; p",
        "Int.MAX",
    ),
    case("enum", "x: Int", "E", "if x > 0 { Hi; } else { Lo; }", "-1"),
    // Rule 7.11: a loop over a set, in the order of Rule 7.3's table.
    case(
        "set_loop",
        "s: Set<HostKey>",
        "Int",
        "var n = 0; for k in s { n := n * 10 + match k { A => 1; Z => 2; Home => 3; _ => 9; }; }; n",
        "#{Home, A, Z}",
    ),
];

/// The module of every case: a function, a constant that calls it, and
/// a test block that calls it again and compares.
fn module() -> String {
    let mut s = String::from("type P = { a: Int, b: Int };\ntype E = Lo | Hi;\n");
    for (i, c) in CASES.iter().enumerate() {
        s.push_str(&format!(
            "fn f{i}({}) -> {} {{ {}; }}\nconst Cmp{i} = f{i}({});\ntest {} {{ assert f{i}({}) == Cmp{i}; }}\n",
            c.params, c.ret, c.body, c.args, c.name, c.args
        ));
    }
    s
}

#[test]
fn compile_time_and_run_time_agree() {
    let src = module();
    let a = jobo_sema::check(&src, &Modules(STD));
    let errors: Vec<String> = a
        .lines(&src)
        .into_iter()
        .filter(|l| l.severity == jobo_sema::Severity::Error)
        .map(|l| {
            format!(
                "{}: {} at {:?}",
                l.code,
                l.message,
                &src[l.span.start as usize..l.span.end as usize]
            )
        })
        .collect();
    assert!(a.is_accepted(), "{errors:#?}");
    let tests = a.tests.expect("tests");
    assert_eq!(tests.tests.len(), CASES.len());
    let failed: Vec<&str> = tests
        .tests
        .iter()
        .filter(|t| run_test(&tests, t).expect("well-formed IR") != TestResult::Passed)
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(failed, Vec::<&str>::new());
}
