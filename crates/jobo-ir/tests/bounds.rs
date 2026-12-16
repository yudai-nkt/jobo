//! The bounds the IR gives on claims per activation (plan 3, Task 3).
//! The stack and depth bounds are checked by running the interpreter
//! with exactly them (`jobo-scenario`).

use jobo_ir::{
    Behavior, Block, Expr, ExprKind, ForBound, Function, Outcome, Program, Stmt, Subject, Term,
    Type, TypeId, Value, WaitArm, bounds,
};

fn e(ty: TypeId, kind: ExprKind) -> Expr {
    Expr { ty, kind }
}

/// Types: 0 Unit, 1 Int, 2 HostKey, 3 Behavior, 4 Source.
fn program() -> Program {
    let mut p = Program::default();
    for t in [
        Type::Unit,
        Type::Int,
        Type::HostKey,
        Type::Behavior,
        Type::Source,
    ] {
        p.types.intern(t);
    }
    // The keymap: `_ => b0()`.
    p.functions.push(Function {
        params: 1,
        locals: 1,
        local_types: vec![4],
        result: 3,
        body: e(
            3,
            ExprKind::Behavior {
                id: 0,
                args: vec![],
                site: 0,
            },
        ),
    });
    p.keys = 1;
    p
}

const UNIT: TypeId = 0;
const INT: TypeId = 1;

fn key(k: u8) -> Expr {
    e(2, ExprKind::Const(Value::HostKey(k)))
}

fn int(i: i32) -> Expr {
    e(INT, ExprKind::Const(Value::Int(i)))
}

/// A wait for the activation's own release, going on to `block`.
fn wait(block: u32) -> Term {
    Term::Wait {
        outcomes: vec![WaitArm {
            outcome: Outcome::Release(Subject::SelfSource),
            guard: None,
            block,
        }],
        timeout: None,
        deferring: false,
    }
}

fn behavior(local_types: Vec<TypeId>, blocks: Vec<Block>) -> Behavior {
    Behavior {
        params: 0,
        locals: local_types.len() as u32,
        local_types,
        blocks,
        entry: 0,
    }
}

/// `for i in start..end { claim A; }`, `i` in slot `var`.
fn claim_loop(var: u32, start: Expr, end: Expr) -> Expr {
    e(
        UNIT,
        ExprKind::For {
            var,
            start: Box::new(start),
            end: Box::new(end),
            body: Box::new(e(UNIT, ExprKind::Block(vec![Stmt::Claim(key(4))], None))),
        },
    )
}

/// A function of the given parameters whose body is `body`, as unit.
fn function(local_types: Vec<TypeId>, params: u32, body: Expr) -> Function {
    Function {
        params,
        locals: local_types.len() as u32,
        local_types,
        result: UNIT,
        body,
    }
}

/// A behavior that calls function 1 with `args`, then waits.
fn calls(p: &mut Program, args: Vec<Expr>) {
    p.behaviors.push(behavior(
        vec![],
        vec![
            Block {
                stmts: vec![Stmt::Eval(e(UNIT, ExprKind::Call { func: 1, args }))],
                term: wait(1),
            },
            Block {
                stmts: vec![],
                term: Term::Finish,
            },
        ],
    ));
}

#[test]
fn claims_count_each_claim_once() {
    let mut p = program();
    p.behaviors.push(behavior(
        vec![],
        vec![
            Block {
                stmts: vec![Stmt::Claim(key(4))],
                term: wait(1),
            },
            Block {
                stmts: vec![Stmt::Claim(key(5))],
                term: wait(2),
            },
            Block {
                stmts: vec![],
                term: Term::Finish,
            },
        ],
    ));
    // Two claims, and one for a tap's instant.
    assert_eq!(bounds(&p).map(|b| b.claims), Ok(3));
}

#[test]
fn claims_in_a_called_loop_multiply() {
    let mut p = program();
    p.functions
        .push(function(vec![INT], 0, claim_loop(0, int(0), int(8))));
    calls(&mut p, vec![]);
    assert_eq!(bounds(&p).map(|b| b.claims), Ok(9));
}

#[test]
fn claims_follow_a_bound_the_caller_gives() {
    let mut p = program();
    // `fn f(n: Int) { for i in 0..n { claim A; } }`, called with 8.
    p.functions.push(function(
        vec![INT, INT],
        1,
        claim_loop(1, int(0), e(INT, ExprKind::Local(0))),
    ));
    calls(&mut p, vec![int(8)]);
    assert_eq!(bounds(&p).map(|b| b.claims), Ok(9));
}

#[test]
fn a_bound_the_analysis_cannot_see_is_refused() {
    let mut p = program();
    // The bound is a shared state variable: not compile-time, which the
    // front end never lowers, but the analysis must not guess.
    p.state_types.push(INT);
    p.states.push(Value::Int(3));
    p.functions.push(function(
        vec![INT],
        0,
        claim_loop(0, int(0), e(INT, ExprKind::State(0))),
    ));
    calls(&mut p, vec![]);
    assert_eq!(bounds(&p).map(|b| b.claims), Err(ForBound));
}

#[test]
fn a_loop_of_blocks_counts_once() {
    let mut p = program();
    p.behaviors.push(behavior(
        vec![],
        vec![Block {
            stmts: vec![Stmt::Claim(key(4)), Stmt::End(key(4))],
            term: wait(0),
        }],
    ));
    assert_eq!(bounds(&p).map(|b| b.claims), Ok(2));
}

#[test]
fn a_held_item_needs_one_claim() {
    let mut p = program();
    p.behaviors.push(behavior(
        vec![],
        vec![Block {
            stmts: vec![],
            term: wait(0),
        }],
    ));
    assert_eq!(bounds(&p).map(|b| b.claims), Ok(2));
}

#[test]
fn a_bound_held_by_a_let_is_seen() {
    let mut p = program();
    // `fn f() { let n = 4; for i in 0..n { claim A; } }`
    p.functions.push(function(
        vec![INT, INT],
        0,
        e(
            UNIT,
            ExprKind::Block(
                vec![
                    Stmt::Let(0, int(4)),
                    Stmt::Eval(claim_loop(1, int(0), e(INT, ExprKind::Local(0)))),
                ],
                None,
            ),
        ),
    ));
    calls(&mut p, vec![]);
    assert_eq!(bounds(&p).map(|b| b.claims), Ok(5));
}

#[test]
fn a_bound_given_where_a_behavior_is_made_is_seen() {
    let mut p = program();
    // `behavior b(n: Int) { for i in 0..n { claim A; } wait }`, made as
    // `b(n: 3)` by the keymap and `b(n: 6)` in a constant.
    p.functions[0].body = e(
        3,
        ExprKind::Behavior {
            id: 0,
            args: vec![int(3)],
            site: 0,
        },
    );
    p.functions.push(function(
        vec![],
        0,
        e(
            3,
            ExprKind::Const(Value::Behavior(jobo_ir::BehaviorValue::Decl {
                id: 0,
                args: vec![Value::Int(6)],
            })),
        ),
    ));
    p.functions[1].result = 3;
    p.behaviors.push(Behavior {
        params: 1,
        locals: 2,
        local_types: vec![INT, INT],
        blocks: vec![Block {
            stmts: vec![Stmt::Eval(claim_loop(
                1,
                int(0),
                e(INT, ExprKind::Local(0)),
            ))],
            term: wait(0),
        }],
        entry: 0,
    });
    assert_eq!(bounds(&p).map(|b| b.claims), Ok(7));
}
