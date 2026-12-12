//! Shared state in the IR, run on the runtime (Rules 3.6, 6.7).

mod common;

use common::run::{Row, run};
use jobo_ir::{
    Arm, Behavior, BehaviorValue, Block, Expr, Function, Outcome, OutputItem, Pattern, Program,
    Stmt, Subject, Term, Value, WaitArm,
};
use jobo_runtime::{Input, Key, KeyboardReport, Output};

const A: u8 = 4;
const B: u8 = 5;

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

fn yes() -> Expr {
    Expr::Const(Value::Bool(true))
}

/// A behavior: `stmts`, then, if `wait`, a wait for its own release.
fn behavior(stmts: Vec<Stmt>, wait: bool) -> Behavior {
    let first = Block {
        stmts,
        term: if wait {
            Term::Wait {
                outcomes: vec![WaitArm {
                    outcome: Outcome::Release(Subject::SelfSource),
                    guard: None,
                    block: 1,
                }],
                timeout: None,
            }
        } else {
            Term::Finish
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

/// A program of keys K0 and K1 and one `Bool` variable, initially
/// false: K0 runs behavior 0; K1 is `B` while the variable reads true,
/// else `A`.
fn program(b: Behavior, functions: Vec<Function>) -> Program {
    let keymap = Function {
        params: 1,
        locals: 1,
        body: Expr::Match(
            Box::new(Expr::Local(0)),
            vec![
                Arm {
                    pattern: Pattern::SourceKey(0),
                    guard: None,
                    body: Expr::Behavior {
                        id: 0,
                        args: Vec::new(),
                    },
                },
                Arm {
                    pattern: Pattern::Wild,
                    guard: None,
                    body: Expr::If(
                        Box::new(Expr::State(0)),
                        Box::new(hold(B)),
                        Box::new(hold(A)),
                    ),
                },
            ],
        ),
    };
    let mut fs = vec![keymap];
    fs.extend(functions);
    Program {
        functions: fs,
        behaviors: vec![b],
        keymap: 0,
        keys: 2,
        states: vec![Value::Bool(false)],
        ..Program::default()
    }
}

fn rows(inputs: &[(u64, Input)]) -> Vec<Row> {
    inputs.iter().map(|(t, i)| Row::At(*t, vec![*i])).collect()
}

const P0: Input = Input::Press(Key(0));
const R0: Input = Input::Release(Key(0));
const P1: Input = Input::Press(Key(1));
const R1: Input = Input::Release(Key(1));

#[test]
fn a_behavior_writes_and_the_keymap_reads() {
    let p = program(behavior(vec![Stmt::Write(0, yes())], false), Vec::new());
    let got = run(&p, &rows(&[(0, P0), (10, R0), (20, P1), (30, R1)]));
    assert_eq!(got, [(20, kb(&[B])), (30, kb(&[]))]);
}

#[test]
fn a_scoped_write_ends_with_its_activation() {
    let p = program(behavior(vec![Stmt::Scoped(0, yes())], true), Vec::new());
    let got = run(
        &p,
        &rows(&[(0, P0), (10, P1), (20, R1), (30, R0), (40, P1), (50, R1)]),
    );
    assert_eq!(
        got,
        [(10, kb(&[B])), (20, kb(&[])), (40, kb(&[A])), (50, kb(&[]))]
    );
}

#[test]
fn a_binding_reads_state() {
    let mut p = program(behavior(vec![Stmt::Write(0, yes())], false), Vec::new());
    p.indicators = 1;
    p.bindings = vec![Function {
        params: 0,
        locals: 0,
        body: Expr::State(0),
    }];
    let got = run(&p, &rows(&[(0, P0)]));
    assert_eq!(got, [(0, Output::Indicator { index: 0, on: true })]);
}

#[test]
fn a_function_called_by_a_behavior_writes() {
    let writes = Function {
        params: 0,
        locals: 0,
        body: Expr::Block(vec![Stmt::Write(0, yes())], None),
    };
    let call = Expr::Call {
        func: 1,
        args: Vec::new(),
    };
    let p = program(behavior(vec![Stmt::Eval(call)], false), vec![writes]);
    let got = run(&p, &rows(&[(0, P0), (10, R0), (20, P1), (30, R1)]));
    assert_eq!(got, [(20, kb(&[B])), (30, kb(&[]))]);
}

#[test]
fn base_value_ignores_live_scoped_writes() {
    let mut p = program(behavior(vec![Stmt::Scoped(0, yes())], true), Vec::new());
    p.indicators = 2;
    let binding = |body| Function {
        params: 0,
        locals: 0,
        body,
    };
    p.bindings = vec![binding(Expr::State(0)), binding(Expr::BaseValue(0))];
    let got = run(&p, &rows(&[(0, P0)]));
    assert_eq!(got, [(0, Output::Indicator { index: 0, on: true })]);
}
