//! Shared state in the IR, run on the runtime (Rules 3.6, 6.7).

mod common;

use common::run::{Row, run};
use jobo_ir::{
    Arm, Behavior, BehaviorValue, Block, Expr, Function, Outcome, OutputItem, Pattern, Program,
    Stmt, Subject, Term, Value, WaitArm,
};
use jobo_runtime::{Input, Key, KeyboardReport, Output};

/// The types of the programs below, by id.
const BOOL: u32 = 0;
const BEH: u32 = 1;
const SOURCE: u32 = 2;
const UNIT: u32 = 3;

fn e(ty: u32, kind: jobo_ir::ExprKind) -> jobo_ir::Expr {
    jobo_ir::Expr { ty, kind }
}

/// A `Bool` expression.
fn x(kind: jobo_ir::ExprKind) -> jobo_ir::Expr {
    e(BOOL, kind)
}

const A: u8 = 4;
const B: u8 = 5;

fn hold(key: u8) -> Expr {
    e(
        BEH,
        jobo_ir::ExprKind::Const(Value::Behavior(BehaviorValue::Hold(OutputItem::Intent {
            key: Some(key),
            add: 0,
            suppress: 0,
        }))),
    )
}

fn kb(keys: &[u8]) -> Output {
    let mut r = KeyboardReport::default();
    for &k in keys {
        r.keys[k as usize / 64] |= 1 << (k % 64);
    }
    Output::Keyboard(r)
}

fn yes() -> Expr {
    x(jobo_ir::ExprKind::Const(Value::Bool(true)))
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
                deferring: false,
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
        local_types: vec![],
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
        local_types: vec![SOURCE],
        result: BEH,
        params: 1,
        locals: 1,
        body: e(
            BEH,
            jobo_ir::ExprKind::Match(
                Box::new(e(SOURCE, jobo_ir::ExprKind::Local(0))),
                vec![
                    Arm {
                        pattern: Pattern::SourceKey(0),
                        guard: None,
                        body: e(
                            BEH,
                            jobo_ir::ExprKind::Behavior {
                                site: 0,
                                id: 0,
                                args: Vec::new(),
                            },
                        ),
                    },
                    Arm {
                        pattern: Pattern::Wild,
                        guard: None,
                        body: e(
                            BEH,
                            jobo_ir::ExprKind::If(
                                Box::new(x(jobo_ir::ExprKind::State(0))),
                                Box::new(hold(B)),
                                Box::new(hold(A)),
                            ),
                        ),
                    },
                ],
            ),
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
        state_types: vec![BOOL],
        types: {
            let mut types = jobo_ir::Types::default();
            types.intern(jobo_ir::Type::Bool);
            types.intern(jobo_ir::Type::Behavior);
            types.intern(jobo_ir::Type::Source);
            types.intern(jobo_ir::Type::Unit);
            types
        },
        // Behavior 0, with no arguments, is one more structure.
        structures: {
            let mut s = jobo_ir::Structure::base();
            s.push(jobo_ir::Structure {
                shape: jobo_ir::Shape::Decl {
                    id: 0,
                    children: vec![],
                },
                data: 0,
            });
            s
        },
        behavior_data: 2,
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
        local_types: vec![],
        result: BOOL,
        params: 0,
        locals: 0,
        body: x(jobo_ir::ExprKind::State(0)),
    }];
    let got = run(&p, &rows(&[(0, P0)]));
    assert_eq!(got, [(0, Output::Indicator { index: 0, on: true })]);
}

#[test]
fn a_function_called_by_a_behavior_writes() {
    let writes = Function {
        local_types: vec![],
        result: UNIT,
        params: 0,
        locals: 0,
        body: e(
            UNIT,
            jobo_ir::ExprKind::Block(vec![Stmt::Write(0, yes())], None),
        ),
    };
    let call = e(
        UNIT,
        jobo_ir::ExprKind::Call {
            func: 1,
            args: Vec::new(),
        },
    );
    let p = program(behavior(vec![Stmt::Eval(call)], false), vec![writes]);
    let got = run(&p, &rows(&[(0, P0), (10, R0), (20, P1), (30, R1)]));
    assert_eq!(got, [(20, kb(&[B])), (30, kb(&[]))]);
}

#[test]
fn base_value_ignores_live_scoped_writes() {
    let mut p = program(behavior(vec![Stmt::Scoped(0, yes())], true), Vec::new());
    p.indicators = 2;
    let binding = |body| Function {
        local_types: vec![],
        result: BOOL,
        params: 0,
        locals: 0,
        body,
    };
    p.bindings = vec![
        binding(x(jobo_ir::ExprKind::State(0))),
        binding(x(jobo_ir::ExprKind::BaseValue(0))),
    ];
    let got = run(&p, &rows(&[(0, P0)]));
    assert_eq!(got, [(0, Output::Indicator { index: 0, on: true })]);
}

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

    const STATE: &str = "state lower: Bool = false;\n\
        behavior hold_lower() involves await, writes {\n\
          scoped lower := true;\n\
          match await { release(self) => (); };\n\
        }\n\
        behavior gate() involves await, claim, reads {\n\
          match await { release(self) if lower => { tap B; }; release(self) => (); };\n\
        }\n\
        behavior lock_lower() involves writes, reads { lower := !base_value(lower); }\n";

    const KEYMAP: &str = "keymap keys {\n\
        K0 => if lower { B; } else { A; };\n\
        K1 => hold_lower();\n\
        K2 => gate();\n\
        K3 => lock_lower();\n\
        _ => A;\n\
        }";

    #[test]
    fn tv_3_1_one_key_two_outputs_by_state() {
        let ir = compile(&program(KEYMAP, STATE));
        let got = run(
            &ir,
            &rows(&[
                (0, p(0)),
                (50, r(0)),
                (100, p(1)),
                (150, p(0)),
                (200, r(0)),
                (250, r(1)),
            ]),
        );
        assert_eq!(
            got,
            [
                (0, kb(&[A])),
                (50 * MS, kb(&[])),
                (150 * MS, kb(&[B])),
                (200 * MS, kb(&[])),
            ]
        );
    }

    #[test]
    fn a_guard_reads_state() {
        let ir = compile(&program(KEYMAP, STATE));
        let got = run(
            &ir,
            &rows(&[
                (0, p(1)),
                (10, p(2)),
                (20, r(2)),
                (30, r(1)),
                (40, p(2)),
                (50, r(2)),
            ]),
        );
        assert_eq!(got, [(20 * MS, kb(&[B])), (20 * MS, kb(&[]))]);
    }

    #[test]
    fn lock_reads_the_base_value() {
        // As TV 6.26: under the scoped write, `lower` reads true but its
        // base value is false, so the lock sets the base value to true.
        let ir = compile(&program(KEYMAP, STATE));
        let got = run(
            &ir,
            &rows(&[(0, p(1)), (10, p(3)), (20, r(1)), (30, p(0)), (40, r(0))]),
        );
        assert_eq!(got, [(30 * MS, kb(&[B])), (40 * MS, kb(&[]))]);
    }
}
