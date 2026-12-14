//! Lowering expressions and functions, and evaluating them.

mod common;

use common::{compile, func, program};
use jobo_interp::call;
use jobo_ir::Value;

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
    // parameter order, each a behavior by Rule 3.7.
    use jobo_ir::{BehaviorValue, OutputItem};
    let src = "behavior toh(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
      match await { release(self) => (); after(d) => (); };\n\
    }";
    let ir = compile(&program(
        "keymap keys { K0 => toh(hold: LShift, tap: A, term: 200ms); _ => B; }",
        src,
    ));
    let hold = |item| Value::Behavior(BehaviorValue::Hold(item));
    let a = OutputItem::Intent {
        key: Some(0),
        add: 0,
        suppress: 0,
    };
    let lshift = OutputItem::Intent {
        key: None,
        add: 1 << 1,
        suppress: 0,
    };
    assert_eq!(
        call(&ir, ir.keymap, vec![Value::Source(0)]).expect("well-formed IR"),
        Value::Behavior(BehaviorValue::Decl {
            id: 0,
            args: vec![hold(a), hold(lshift), Value::Duration(200_000)]
        })
    );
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
    use jobo_interp::call;
    use jobo_ir::{BinOp, Expr, Function, Program, Value};

    /// Function 1 doubles its parameter.
    fn double() -> Function {
        Function {
            params: 1,
            locals: 1,
            body: Expr::Binary(
                BinOp::Add,
                Box::new(Expr::Local(0)),
                Box::new(Expr::Local(0)),
            ),
        }
    }

    fn program(functions: Vec<Function>) -> Program {
        Program {
            functions,
            ..Program::default()
        }
    }

    #[test]
    fn a_call_through_a_value() {
        let main = Function {
            params: 0,
            locals: 0,
            body: Expr::CallValue {
                callee: Box::new(Expr::Const(Value::Function(1))),
                args: vec![Expr::Const(Value::Int(21))],
            },
        };
        let p = program(vec![main, double()]);
        assert_eq!(call(&p, 0, Vec::new()), Ok(Value::Int(42)));
    }

    #[test]
    fn a_value_passed_as_an_argument() {
        // Function 2 calls its parameter 0 on its parameter 1.
        let apply = Function {
            params: 2,
            locals: 2,
            body: Expr::CallValue {
                callee: Box::new(Expr::Local(0)),
                args: vec![Expr::Local(1)],
            },
        };
        let main = Function {
            params: 0,
            locals: 0,
            body: Expr::Call {
                func: 2,
                args: vec![Expr::Const(Value::Function(1)), Expr::Const(Value::Int(5))],
            },
        };
        let p = program(vec![main, double(), apply]);
        assert_eq!(call(&p, 0, Vec::new()), Ok(Value::Int(10)));
    }
}
