//! The compile-time evaluator over the IR (Rule 7.10; plan 5c, Task 3).

#![allow(clippy::disallowed_macros)]

use jobo_ir::arith::DURATION_MAX;
use jobo_ir::{BinOp, Expr, ExprKind, Function, HostRead, Program, Stmt, UnOp, Value, evaluate};

/// The evaluator does not look at types; one id serves every test.
fn e(kind: ExprKind) -> Expr {
    Expr { ty: 0, kind }
}

fn int(i: i32) -> Expr {
    e(ExprKind::Const(Value::Int(i)))
}

fn local(slot: u32) -> Expr {
    e(ExprKind::Local(slot))
}

fn bin(op: BinOp, l: Expr, r: Expr) -> Expr {
    e(ExprKind::Binary(op, Box::new(l), Box::new(r)))
}

fn eval(e: &Expr) -> Option<Value> {
    evaluate(&Program::default(), e, &[])
}

#[test]
fn arithmetic_saturates() {
    assert_eq!(
        eval(&bin(BinOp::Add, int(i32::MAX), int(1))),
        Some(Value::Int(i32::MAX))
    );
    let d = |n| e(ExprKind::Const(Value::Duration(n)));
    assert_eq!(
        eval(&bin(BinOp::Add, d(DURATION_MAX), d(1))),
        Some(Value::Duration(DURATION_MAX))
    );
    assert_eq!(
        eval(&bin(BinOp::Mul, d(3), int(2))),
        Some(Value::Duration(6))
    );
}

#[test]
fn division_follows_rule_7_8() {
    assert_eq!(eval(&bin(BinOp::Div, int(7), int(2))), Some(Value::Int(3)));
    assert_eq!(
        eval(&bin(BinOp::Rem, int(-7), int(2))),
        Some(Value::Int(-1))
    );
}

#[test]
fn size_of_a_set() {
    let set = e(ExprKind::Set(vec![
        e(ExprKind::Const(Value::HostKey(4))),
        e(ExprKind::Const(Value::HostKey(5))),
    ]));
    assert_eq!(
        eval(&e(ExprKind::Unary(UnOp::Size, Box::new(set)))),
        Some(Value::Int(2))
    );
}

#[test]
fn a_call_of_a_function() {
    let mut p = Program::default();
    p.functions.push(Function {
        params: 1,
        locals: 1,
        local_types: vec![0],
        result: 0,
        body: bin(BinOp::Div, local(0), int(2)),
    });
    let call = e(ExprKind::Call {
        func: 0,
        args: vec![int(6)],
    });
    assert_eq!(evaluate(&p, &call, &[]), Some(Value::Int(3)));
}

#[test]
fn branches_lets_and_ranges() {
    let yes = e(ExprKind::Const(Value::Bool(true)));
    assert_eq!(
        eval(&e(ExprKind::If(
            Box::new(yes),
            Box::new(int(1)),
            Box::new(int(2))
        ))),
        Some(Value::Int(1))
    );
    let block = e(ExprKind::Block(
        vec![Stmt::Let(0, int(4))],
        Some(Box::new(bin(BinOp::Mul, local(0), int(2)))),
    ));
    assert_eq!(
        evaluate(&Program::default(), &block, &[None]),
        Some(Value::Int(8))
    );
    // `var s = 0; for i in 0..4 { s := s + i; }; s`
    let sum = e(ExprKind::Block(
        vec![
            Stmt::Let(0, int(0)),
            Stmt::Eval(e(ExprKind::For {
                var: 1,
                start: Box::new(int(0)),
                end: Box::new(int(4)),
                body: Box::new(e(ExprKind::Block(
                    vec![Stmt::Assign(0, bin(BinOp::Add, local(0), local(1)))],
                    None,
                ))),
                site: 0,
            })),
        ],
        Some(Box::new(local(0))),
    ));
    assert_eq!(
        evaluate(&Program::default(), &sum, &[None, None]),
        Some(Value::Int(6))
    );
}

#[test]
fn run_time_reads_are_unknown() {
    let mut p = Program::default();
    p.states.push(Value::Int(1));
    for x in [
        e(ExprKind::State(0)),
        e(ExprKind::Host(HostRead::Suspended)),
        e(ExprKind::SelfSource),
        local(0),
    ] {
        assert_eq!(evaluate(&p, &x, &[None]), None, "{x:?}");
    }
    assert_eq!(
        evaluate(&p, &local(0), &[Some(Value::Int(5))]),
        Some(Value::Int(5))
    );
}

#[test]
fn a_long_evaluation_gives_up() {
    let long = e(ExprKind::For {
        var: 0,
        start: Box::new(int(0)),
        end: Box::new(int(1_000_000)),
        body: Box::new(e(ExprKind::Block(vec![], None))),
        site: 0,
    });
    assert_eq!(evaluate(&Program::default(), &long, &[None]), None);
}
