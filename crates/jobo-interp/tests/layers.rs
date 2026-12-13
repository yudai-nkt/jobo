//! Layers run on the runtime: scoped adds (Rule 8.8) and what a keymap
//! reads of a held layer.

mod common;

use common::run::{Row, run};
use jobo_ir::{
    Arm, Behavior, BehaviorValue, BinOp, Block, Expr, Function, Outcome, OutputItem, Pattern,
    Program, Stmt, Subject, Term, Value, WaitArm,
};
use jobo_runtime::{Input, Key, KeyboardReport, Output};

const A: u8 = 4;
const B: u8 = 5;

/// The layer `Nav`: variant 0 of user type 0.
fn nav() -> Value {
    Value::Variant(0, 0, Vec::new())
}

fn hold(key: u8) -> Expr {
    Expr::Const(Value::Behavior(BehaviorValue::Hold(OutputItem::Intent {
        key: Some(key),
        add: 0,
        suppress: 0,
    })))
}

fn kb(keys: &[u8]) -> Output {
    let mut r = KeyboardReport::default();
    for &k in keys {
        r.keys[k as usize / 64] |= 1 << (k % 64);
    }
    Output::Keyboard(r)
}

/// `scoped layers |= #{Nav}`, then a wait for its own release.
fn momentary() -> Behavior {
    let first = Block {
        stmts: vec![Stmt::ScopedAdd(0, Expr::Const(Value::Set(vec![nav()])))],
        term: Term::Wait {
            outcomes: vec![WaitArm {
                outcome: Outcome::Release(Subject::SelfSource),
                guard: None,
                block: 1,
            }],
            timeout: None,
        },
    };
    let end = Block {
        stmts: Vec::new(),
        term: Term::Finish,
    };
    Behavior {
        params: 0,
        locals: 0,
        blocks: vec![first, end],
        entry: 0,
    }
}

/// Keys K0 to K2, one variable `layers`, initially empty: K0 and K1 hold
/// `Nav`; K2 is `B` while `Nav` is in `layers`, else `A`.
fn program() -> Program {
    let held = |k| Arm {
        pattern: Pattern::SourceKey(k),
        guard: None,
        body: Expr::Behavior {
            id: 0,
            args: Vec::new(),
        },
    };
    let keymap = Function {
        params: 1,
        locals: 1,
        body: Expr::Match(
            Box::new(Expr::Local(0)),
            vec![
                held(0),
                held(1),
                Arm {
                    pattern: Pattern::Wild,
                    guard: None,
                    body: Expr::If(
                        Box::new(Expr::Binary(
                            BinOp::In,
                            Box::new(Expr::Const(nav())),
                            Box::new(Expr::State(0)),
                        )),
                        Box::new(hold(B)),
                        Box::new(hold(A)),
                    ),
                },
            ],
        ),
    };
    Program {
        functions: vec![keymap],
        behaviors: vec![momentary()],
        keymap: 0,
        keys: 3,
        states: vec![Value::Set(Vec::new())],
        ..Program::default()
    }
}

fn rows(inputs: &[(u64, Input)]) -> Vec<Row> {
    inputs.iter().map(|(t, i)| Row::At(*t, vec![*i])).collect()
}

const fn p(k: u16) -> Input {
    Input::Press(Key(k))
}

const fn r(k: u16) -> Input {
    Input::Release(Key(k))
}

#[test]
fn a_held_layer_selects_its_entry() {
    let got = run(
        &program(),
        &rows(&[(0, p(0)), (10, p(2)), (20, r(2)), (30, r(0)), (40, p(2))]),
    );
    assert_eq!(got, [(10, kb(&[B])), (20, kb(&[])), (40, kb(&[A]))]);
}

#[test]
fn two_holds_of_one_layer() {
    // TV 8.27: the layer stays active until both holds end.
    let got = run(
        &program(),
        &rows(&[
            (0, p(0)),
            (10, p(1)),
            (20, r(0)),
            (30, p(2)),
            (40, r(2)),
            (50, r(1)),
            (60, p(2)),
        ]),
    );
    assert_eq!(got, [(30, kb(&[B])), (40, kb(&[])), (60, kb(&[A]))]);
}
