//! Rule 5.17: a loop not bounded at compile time cannot go round with a
//! total timeout of zero (plan 5a, Task 1).

#![allow(clippy::disallowed_macros)]

use jobo_ir::{
    Behavior, BehaviorValue, Block, Expr, ExprKind, Function, Outcome, Program, Spin, Subject,
    Term, Timeout, Type, TypeId, Value, WaitArm, spinning,
};

fn e(ty: TypeId, kind: ExprKind) -> Expr {
    Expr { ty, kind }
}

/// Types: 0 Unit, 1 Duration, 2 Behavior, 3 Source, 4 Bool.
const DURATION: TypeId = 1;
const BEHAVIOR: TypeId = 2;

fn us(n: u64) -> Expr {
    e(DURATION, ExprKind::Const(Value::Duration(n)))
}

fn make(site: u32, arg: Expr) -> Expr {
    e(
        BEHAVIOR,
        ExprKind::Behavior {
            id: 0,
            args: vec![arg],
            site,
        },
    )
}

/// A program whose keymap is `body`, and whose behavior 0 has a
/// parameter `d` and waits, for its own release or `after(timeout)`:
/// the timeout goes back to the wait if `timeout_loops`, else the
/// release does.
fn program(body: Expr, timeout: Expr, timeout_loops: bool) -> Program {
    let mut p = Program::default();
    for t in [
        Type::Unit,
        Type::Duration,
        Type::Behavior,
        Type::Source,
        Type::Bool,
    ] {
        p.types.intern(t);
    }
    p.functions.push(Function {
        params: 1,
        locals: 1,
        local_types: vec![3],
        result: BEHAVIOR,
        body,
    });
    // Block 1 goes back to the wait; block 2 ends.
    let (again, out) = (1, 2);
    p.behaviors.push(Behavior {
        params: 1,
        locals: 1,
        local_types: vec![DURATION],
        blocks: vec![
            Block {
                stmts: vec![],
                term: Term::Wait {
                    outcomes: vec![WaitArm {
                        outcome: Outcome::Release(Subject::SelfSource),
                        guard: None,
                        block: if timeout_loops { out } else { again },
                    }],
                    timeout: Some(Timeout {
                        duration: timeout,
                        guard: None,
                        block: if timeout_loops { again } else { out },
                    }),
                    deferring: false,
                },
            },
            Block {
                stmts: vec![],
                term: Term::Goto(0),
            },
            Block {
                stmts: vec![],
                term: Term::Finish,
            },
        ],
        entry: 0,
    });
    p.keys = 1;
    p
}

fn param() -> Expr {
    e(DURATION, ExprKind::Local(0))
}

#[test]
fn a_zero_timeout_loop_spins() {
    let p = program(make(0, us(0)), us(0), true);
    assert_eq!(spinning(&p), [Spin::Site(0)]);
}

#[test]
fn a_positive_timeout_does_not_spin() {
    let p = program(make(0, us(1000)), us(1000), true);
    assert_eq!(spinning(&p), []);
}

#[test]
fn an_input_outcome_does_not_count() {
    let p = program(make(0, us(0)), us(0), false);
    assert_eq!(spinning(&p), []);
}

#[test]
fn an_unknown_duration_counts_as_zero() {
    let mut p = program(make(0, e(DURATION, ExprKind::State(0))), param(), true);
    p.states.push(Value::Duration(5000));
    p.state_types.push(DURATION);
    assert_eq!(spinning(&p), [Spin::Site(0)]);
}

#[test]
fn the_arguments_of_each_use_count() {
    let body = e(
        BEHAVIOR,
        ExprKind::If(
            Box::new(e(4, ExprKind::Const(Value::Bool(true)))),
            Box::new(make(0, us(0))),
            Box::new(make(1, us(5000))),
        ),
    );
    let p = program(body, param(), true);
    assert_eq!(spinning(&p), [Spin::Site(0)]);
}

#[test]
fn a_duration_computed_from_the_arguments_counts() {
    // `after(d + d)` and `after(d * 2)` with `d = 1ms`: positive.
    use jobo_ir::BinOp;
    for (op, r) in [
        (BinOp::Add, param()),
        (BinOp::Mul, e(5, ExprKind::Const(Value::Int(2)))),
    ] {
        let sum = e(
            DURATION,
            ExprKind::Binary(op, Box::new(param()), Box::new(r)),
        );
        let mut p = program(make(0, us(1000)), sum, true);
        p.types.intern(Type::Int);
        assert_eq!(spinning(&p), [], "{op:?}");
    }
}

#[test]
fn a_constant_value_is_reported_without_a_site() {
    // The keymap gives an output item; the behavior is made only in a
    // state's initial value.
    let hold = e(
        BEHAVIOR,
        ExprKind::Const(Value::Behavior(BehaviorValue::Bootloader)),
    );
    let mut p = program(hold, param(), true);
    p.states.push(Value::Behavior(BehaviorValue::Decl {
        id: 0,
        args: vec![Value::Duration(0)],
    }));
    p.state_types.push(BEHAVIOR);
    assert_eq!(spinning(&p), [Spin::Constant]);
}

/// Makes behavior 1 with `arg`, at `site`.
fn make_1(site: u32, arg: Expr) -> Expr {
    e(
        BEHAVIOR,
        ExprKind::Behavior {
            id: 1,
            args: vec![arg],
            site,
        },
    )
}

/// Behavior 1: hands its parameter on to behavior 0, made at `site`.
fn hand_on(p: &mut Program, site: u32) {
    p.behaviors.push(Behavior {
        params: 1,
        locals: 1,
        local_types: vec![DURATION],
        blocks: vec![Block {
            stmts: vec![],
            term: Term::Become {
                tap: false,
                target: make(site, param()),
            },
        }],
        entry: 0,
    });
}

#[test]
fn a_duration_handed_on_is_known() {
    let mut p = program(make_1(0, us(1000)), param(), true);
    hand_on(&mut p, 1);
    assert_eq!(spinning(&p), []);
}

#[test]
fn each_use_is_followed_on_its_own() {
    let body = e(
        BEHAVIOR,
        ExprKind::If(
            Box::new(e(4, ExprKind::Const(Value::Bool(true)))),
            Box::new(make_1(0, us(1000))),
            Box::new(make_1(1, us(0))),
        ),
    );
    let mut p = program(body, param(), true);
    hand_on(&mut p, 2);
    assert_eq!(spinning(&p), [Spin::Site(2)]);
}

#[test]
fn a_function_is_followed_from_its_calls() {
    for (d, expected) in [(1000, vec![]), (0, vec![Spin::Site(1)])] {
        let call = e(
            BEHAVIOR,
            ExprKind::Call {
                func: 1,
                args: vec![us(d)],
            },
        );
        let mut p = program(call, param(), true);
        p.functions.push(Function {
            params: 1,
            locals: 1,
            local_types: vec![DURATION],
            result: BEHAVIOR,
            body: make(1, param()),
        });
        assert_eq!(spinning(&p), expected, "{d}");
    }
}

#[test]
fn a_growing_argument_ends_unknown() {
    // Behavior 1 waits for `after(d)`, going round, or for its release,
    // making itself again with `d + 1us`; the keymap makes it with 1 ms.
    // Its sets of arguments are merged past the cap: `d` is unknown.
    let mut p = program(make_1(0, us(1000)), us(1000), true);
    let grown = e(
        DURATION,
        ExprKind::Binary(jobo_ir::BinOp::Add, Box::new(param()), Box::new(us(1))),
    );
    p.behaviors.push(Behavior {
        params: 1,
        locals: 1,
        local_types: vec![DURATION],
        blocks: vec![
            Block {
                stmts: vec![],
                term: Term::Wait {
                    outcomes: vec![WaitArm {
                        outcome: Outcome::Release(Subject::SelfSource),
                        guard: None,
                        block: 1,
                    }],
                    timeout: Some(Timeout {
                        duration: param(),
                        guard: None,
                        block: 0,
                    }),
                    deferring: false,
                },
            },
            Block {
                stmts: vec![],
                term: Term::Become {
                    tap: false,
                    target: make_1(1, grown),
                },
            },
        ],
        entry: 0,
    });
    assert_eq!(spinning(&p), [Spin::Site(1)]);
}
