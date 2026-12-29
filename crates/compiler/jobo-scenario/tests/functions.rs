//! Lowering expressions and functions, and evaluating them.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::{compile, func, program};
use jobo_ir::Value;
use jobo_scenario::call;

/// An expression whose type the interpreter does not read.
fn x(kind: jobo_ir::ExprKind) -> jobo_ir::Expr {
    jobo_ir::Expr { ty: 0, kind }
}

const KEYS: &str = "keymap keys { _ => A; }";

fn run(rest: &str, name: &str, args: Vec<Value>) -> Value {
    let src = program(KEYS, rest);
    call(&compile(&src), func(&src, name), args).expect("well-formed IR")
}

#[test]
fn run_time_arithmetic_saturates() {
    // Review Focus 4.
    let v = run(
        "fn f(x: Int) -> Int { x + 1; }",
        "f",
        vec![Value::Int(i32::MAX)],
    );
    assert_eq!(v, Value::Int(i32::MAX));
}

#[test]
fn a_match_with_a_guard() {
    let src = "type L = Base | Nav | Sym;\nfn f(l: L, n: Int) -> Int { match l { Base => 0; Nav if n > 2 => 1; _ => 2; }; }";
    let src = program(KEYS, src);
    let ir = compile(&src);
    let f = func(&src, "f");
    assert_eq!(
        call(&ir, f, vec![Value::Variant(0, 1, vec![]), Value::Int(3)]),
        Ok(Value::Int(1))
    );
    assert_eq!(
        call(&ir, f, vec![Value::Variant(0, 1, vec![]), Value::Int(1)]),
        Ok(Value::Int(2))
    );
    assert_eq!(
        call(&ir, f, vec![Value::Variant(0, 0, vec![]), Value::Int(9)]),
        Ok(Value::Int(0))
    );
}

#[test]
fn if_as_an_expression() {
    let v = run(
        "fn f(b: Bool) -> Int { if b { 1; } else { 2; }; }",
        "f",
        vec![Value::Bool(false)],
    );
    assert_eq!(v, Value::Int(2));
}

#[test]
fn a_for_loop() {
    let v = run(
        "fn f() -> Int { var s = 0; for i in 0..4 { s := s + i; }; s; }",
        "f",
        vec![],
    );
    assert_eq!(v, Value::Int(6));
}

/// `f(s)` writes the elements its loop visits as digits, in visit order.
fn visits(element: &str, digit: &str, set: Vec<Value>) -> Value {
    run(
        &format!(
            "type L = Base | Nav | Sym;\n\
             fn f(s: Set<{element}>) -> Int {{ var n = 0; for x in s {{ n := n * 10 + {digit}; }}; n; }}"
        ),
        "f",
        vec![Value::Set(set)],
    )
}

#[test]
fn a_for_loop_over_a_set_visits_each_element_once_in_order() {
    // Rule 7.11: in the order the element type lists them, here the
    // declaration's (https://github.com/yudai-nkt/jobo/issues/110).
    let l = |i| Value::Variant(0, i, vec![]);
    let digit = "match x { Base => 1; Nav => 2; Sym => 3; }";
    assert_eq!(visits("L", digit, vec![l(0), l(2)]), Value::Int(13));
    assert_eq!(visits("L", digit, vec![l(0), l(1), l(2)]), Value::Int(123));
    assert_eq!(visits("L", digit, vec![]), Value::Int(0));
}

#[test]
fn a_for_loop_over_a_set_of_several_words() {
    // Host keys in Rule 7.3's order: `A` is 0, `Z` 25, `Home` 70, in
    // the set's first and third words.
    let digit = "match x { A => 1; Z => 2; Home => 3; _ => 9; }";
    let keys = vec![Value::HostKey(0), Value::HostKey(25), Value::HostKey(70)];
    assert_eq!(visits("HostKey", digit, keys), Value::Int(123));
    let digit = "if x { 2; } else { 1; }";
    let both = vec![Value::Bool(false), Value::Bool(true)];
    assert_eq!(visits("Bool", digit, both), Value::Int(12));
}

#[test]
fn a_for_loop_over_a_set_literal() {
    let v = run(
        "fn f() -> Int { var n = 0; for k in #{C, A, B} { n := n + 1; }; n; }",
        "f",
        vec![],
    );
    assert_eq!(v, Value::Int(3));
}

#[test]
fn a_key_intent() {
    // `LCtrl + C`: `C` with `LCtrl` added (Rule 3.12). Host keys are
    // indices into Rule 7.3's table: `C` is 2.
    let v = run("fn f() -> KeyIntent { LCtrl + C; }", "f", vec![]);
    assert_eq!(
        v,
        Value::Intent {
            key: Some(2),
            add: 1,
            suppress: 0
        }
    );
}

#[test]
fn an_option_by_coercion() {
    // Rule 8.4. `Home` is host key 70 in Rule 7.3's table.
    let v = run("fn home() -> Option<HostKey> { Home; }", "home", vec![]);
    assert_eq!(v, Value::Option(Some(Box::new(Value::HostKey(70)))));
}

#[test]
fn a_constant_comes_from_the_evaluator() {
    let v = run(
        "const Term = 200ms;\nfn f() -> Duration { Term + 10ms; }",
        "f",
        vec![],
    );
    assert_eq!(v, Value::Duration(210_000));
}

#[test]
fn a_call_of_another_function() {
    let v = run(
        "fn g(x: Int) -> Int { x * 2; }\nfn f() -> Int { g(21); }",
        "f",
        vec![],
    );
    assert_eq!(v, Value::Int(42));
}

// ---- The final review's findings ----

#[test]
fn a_return_is_a_coercion_site() {
    // Critical 1 (Rule 7.7).
    let v = run(
        "fn g(n: Int) -> Option<Int> { if n > 0 { return n; }; None; }",
        "g",
        vec![Value::Int(3)],
    );
    assert_eq!(v, Value::Option(Some(Box::new(Value::Int(3)))));
}

#[test]
fn the_component_of_some_is_a_coercion_site() {
    let v = run("fn g() -> Option<KeyIntent> { Some(A); }", "g", vec![]);
    assert_eq!(
        v,
        Value::Option(Some(Box::new(Value::Intent {
            key: Some(0),
            add: 0,
            suppress: 0
        })))
    );
}

#[test]
fn a_typed_constant_has_its_type() {
    let v = run(
        "const X: KeyIntent = A;\nfn f() -> KeyIntent { X; }",
        "f",
        vec![],
    );
    assert_eq!(
        v,
        Value::Intent {
            key: Some(0),
            add: 0,
            suppress: 0
        }
    );
    let v = run(
        "const Y: Option<Int> = 3;\nfn f() -> Option<Int> { Y; }",
        "f",
        vec![],
    );
    assert_eq!(v, Value::Option(Some(Box::new(Value::Int(3)))));
}

#[test]
fn behavior_arguments_by_label() {
    // Important 6: the keymap gives the behavior with its arguments in
    // parameter order, each a behavior by Rule 3.7. A quick tap of K0
    // gives `tap`, a long hold `hold`: the labels decide, not the order
    // written.
    use common::run::{Row, run};
    use jobo_runtime::{Input, Key};
    let src = "behavior toh(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
      match await { release(self) => become tap t; after(d) => become h; };\n\
    }";
    let outputs = |entry: &str| {
        let ir = compile(&program(
            &format!("keymap keys {{ K0 => {entry}; _ => B; }}"),
            src,
        ));
        run(
            &ir,
            &[
                Row::At(0, vec![Input::Press(Key(0))]),
                Row::At(10_000, vec![Input::Release(Key(0))]),
                Row::At(1_000_000, vec![Input::Press(Key(0))]),
                Row::At(1_500_000, vec![Input::Release(Key(0))]),
            ],
        )
    };
    let labelled = outputs("toh(hold: LShift, tap: A, term: 200ms)");
    assert!(!labelled.is_empty());
    assert_eq!(labelled, outputs("toh(tap: A, hold: LShift, term: 200ms)"));
    assert_ne!(labelled, outputs("toh(tap: LShift, hold: A, term: 200ms)"));
}

#[test]
fn the_intent_constructor() {
    // Rule 3.12's `intent(k, add:, suppress:)`; found by TV 3.7.
    let v = run(
        "fn f() -> KeyIntent { intent(Delete, suppress: #{LShift, RShift}); }",
        "f",
        vec![],
    );
    assert_eq!(
        v,
        Value::Intent {
            key: Some(72),
            add: 0,
            suppress: (1 << 1) | (1 << 5)
        }
    );
    let v = run(
        "fn f() -> KeyIntent { intent(None, add: #{LCtrl}); }",
        "f",
        vec![],
    );
    assert_eq!(
        v,
        Value::Intent {
            key: None,
            add: 1,
            suppress: 0
        }
    );
}

/// Function values in the IR (Rule 7.13), without the front end.
mod ir_level {
    use jobo_ir::{BinOp, Function, Program, Value};
    use jobo_scenario::call;

    use super::x;

    /// The types below, by id.
    const INT: u32 = 0;
    const FUNC: u32 = 1;

    fn e(ty: u32, kind: jobo_ir::ExprKind) -> jobo_ir::Expr {
        jobo_ir::Expr { ty, kind }
    }

    /// Function 1 doubles its parameter.
    fn double() -> Function {
        Function {
            local_types: vec![INT],
            result: INT,
            params: 1,
            locals: 1,
            body: x(jobo_ir::ExprKind::Binary(
                BinOp::Add,
                Box::new(x(jobo_ir::ExprKind::Local(0))),
                Box::new(x(jobo_ir::ExprKind::Local(0))),
            )),
        }
    }

    fn program(functions: Vec<Function>) -> Program {
        let mut types = jobo_ir::Types::default();
        types.intern(jobo_ir::Type::Int);
        types.intern(jobo_ir::Type::Function);
        Program {
            functions,
            types,
            ..Program::default()
        }
    }

    #[test]
    fn a_call_through_a_value() {
        let main = Function {
            local_types: vec![],
            result: INT,
            params: 0,
            locals: 0,
            body: x(jobo_ir::ExprKind::CallValue {
                callee: Box::new(e(FUNC, jobo_ir::ExprKind::Const(Value::Function(1)))),
                args: vec![x(jobo_ir::ExprKind::Const(Value::Int(21)))],
            }),
        };
        let p = program(vec![main, double()]);
        assert_eq!(call(&p, 0, Vec::new()), Ok(Value::Int(42)));
    }

    #[test]
    fn a_value_passed_as_an_argument() {
        // Function 2 calls its parameter 0 on its parameter 1.
        let apply = Function {
            local_types: vec![FUNC, INT],
            result: INT,
            params: 2,
            locals: 2,
            body: x(jobo_ir::ExprKind::CallValue {
                callee: Box::new(e(FUNC, jobo_ir::ExprKind::Local(0))),
                args: vec![x(jobo_ir::ExprKind::Local(1))],
            }),
        };
        let main = Function {
            local_types: vec![],
            result: INT,
            params: 0,
            locals: 0,
            body: x(jobo_ir::ExprKind::Call {
                func: 2,
                args: vec![
                    e(FUNC, jobo_ir::ExprKind::Const(Value::Function(1))),
                    x(jobo_ir::ExprKind::Const(Value::Int(5))),
                ],
            }),
        };
        let p = program(vec![main, double(), apply]);
        assert_eq!(call(&p, 0, Vec::new()), Ok(Value::Int(10)));
    }
}

/// Programs with function values, from source, run on the runtime.
mod from_source {
    use super::common::run::{Row, run};
    use super::common::{compile, program};
    use jobo_runtime::{Input, Key, KeyboardReport, Output, Time};

    const MS: Time = 1_000;
    const A: u8 = 0;
    const B: u8 = 1;

    fn kb(keys: &[u8]) -> Output {
        let mut r = KeyboardReport::default();
        for &k in keys {
            r.keys[k as usize / 64] |= 1 << (k % 64);
        }
        Output::Keyboard(r)
    }

    fn rows(inputs: &[(Time, Input)]) -> Vec<Row> {
        inputs
            .iter()
            .map(|(t, i)| Row::At(t * MS, vec![*i]))
            .collect()
    }

    fn p(n: u16) -> Input {
        Input::Press(Key(n))
    }

    fn r(n: u16) -> Input {
        Input::Release(Key(n))
    }

    /// TV 7.18's `when_key`, not exported (Rule 10.4 is a later item):
    /// `then` if the test holds for `key`, else a tap of `key`.
    const WHEN_KEY: &str = "fn is_letter(k: HostKey) -> Bool { k == A || k == B; }\n\
        behavior when_key(test p: (HostKey) -> Bool, key k: HostKey, then t: Behavior) involves claim, p, t {\n\
          if p(k) { become t; } else { tap k; };\n\
        }\n";

    /// Press K0 at 0 and release it at 10.
    fn press_k0(rest: &str, entry: &str) -> Vec<(Time, Output)> {
        let keymap = format!("keymap keys {{ K0 => {entry}; _ => A; }}");
        let ir = compile(&program(&keymap, &format!("{WHEN_KEY}{rest}")));
        run(&ir, &rows(&[(0, p(0)), (10, r(0))]))
    }

    /// Becoming `B`: held from the press to the release.
    fn became_b() -> Vec<(Time, Output)> {
        vec![(0, kb(&[B])), (10 * MS, kb(&[]))]
    }

    /// A tap of `A` at the press.
    fn tapped_a() -> Vec<(Time, Output)> {
        vec![(0, kb(&[A])), (0, kb(&[]))]
    }

    #[test]
    fn a_named_function_decides() {
        let got = press_k0("", "when_key(test: is_letter, key: A, then: B)");
        assert_eq!(got, became_b());
    }

    #[test]
    fn an_anonymous_function_decides() {
        let got = press_k0("", "when_key(test: fn(x) { x == C; }, key: A, then: B)");
        assert_eq!(got, tapped_a());
    }

    #[test]
    fn a_candidate_chosen_at_run_time() {
        // Review Focus 1: `flag` picks the candidate.
        let rest = "state flag: Bool = false;\n\
            fn yes(k: HostKey) -> Bool { true; }\n\
            fn no(k: HostKey) -> Bool { false; }\n\
            fn pick(k: HostKey) -> Bool { let g = if flag { yes; } else { no; }; g(k); }\n\
            behavior set_flag() involves writes { flag := true; }\n";
        let keymap = "keymap keys { K0 => when_key(test: pick, key: A, then: B); K1 => set_flag(); _ => A; }";
        let ir = compile(&program(keymap, &format!("{WHEN_KEY}{rest}")));
        let first = run(&ir, &rows(&[(0, p(0)), (10, r(0))]));
        assert_eq!(first, tapped_a());
        let second = run(&ir, &rows(&[(0, p(1)), (5, r(1)), (20, p(0)), (30, r(0))]));
        assert_eq!(second, [(20 * MS, kb(&[B])), (30 * MS, kb(&[]))]);
    }

    #[test]
    fn a_function_in_a_record_field() {
        // Review Focus 4.
        let rest = "type Rules = { check: (HostKey) -> Bool };\n\
            const R = Rules { check: is_letter };\n\
            fn by_rules(k: HostKey) -> Bool { R.check(k); }\n";
        let got = press_k0(rest, "when_key(test: by_rules, key: A, then: B)");
        assert_eq!(got, became_b());
    }

    #[test]
    fn a_constant_holding_a_function() {
        let rest = "const F: (HostKey) -> Bool = is_letter;\n";
        let got = press_k0(rest, "when_key(test: F, key: A, then: B)");
        assert_eq!(got, became_b());
    }
}
