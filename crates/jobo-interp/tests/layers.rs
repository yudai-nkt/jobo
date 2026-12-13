//! Layers run on the runtime: scoped adds (Rule 8.8) and what a keymap
//! reads of a held layer.
#![allow(clippy::disallowed_macros)]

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

mod from_source {
    use super::common::run::{Row, run};
    use super::common::{compile, program};
    use jobo_runtime::{Input, Key, KeyboardReport, Output, Time};

    const MS: Time = 1_000;

    /// The number of a host key (Rule 7.3).
    fn key(name: &str) -> u8 {
        jobo_ir::builtin_constants::HOST_KEYS
            .iter()
            .position(|k| *k == name)
            .expect("a host key") as u8
    }

    fn kb(keys: &[&str]) -> Output {
        let mut r = KeyboardReport::default();
        for k in keys {
            let k = key(k);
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

    /// ch. 8's layers and `momentary` (Examples).
    const LAYERS: &str = "type Layer = Nav | Sym | Game | Numpad;\n\
        state layers: Set<Layer> = #{};\n\
        behavior momentary(l: Layer) involves await, writes {\n\
          scoped layers |= #{l};\n\
          match await { release(self) => (); };\n\
        }\n";

    #[test]
    fn momentary_holds_a_layer() {
        let keymap = "keymap keys {\n\
            K0 => momentary(Nav);\n\
            _ => if Nav in layers { B; } else { A; };\n\
            }";
        let ir = compile(&program(keymap, LAYERS));
        let got = run(
            &ir,
            &rows(&[(0, p(0)), (10, p(1)), (20, r(1)), (30, r(0)), (40, p(1))]),
        );
        assert_eq!(
            got,
            [
                (10 * MS, kb(&["B"])),
                (20 * MS, kb(&[])),
                (40 * MS, kb(&["A"])),
            ]
        );
    }

    #[test]
    fn tv_8_41_a_second_add_replaces_the_first() {
        let shift = "behavior shift_layer() involves await, writes {\n\
              scoped layers |= #{Nav};\n\
              match await {\n\
                release(self) => ();\n\
                after(100ms)  => { scoped layers |= #{Numpad}; match await { release(self) => (); }; };\n\
              };\n\
            }\n";
        let keymap = "keymap keys {\n\
            K3 => shift_layer();\n\
            K2 => if Nav in layers { Left; } else { if Numpad in layers { N7; } else { A; }; };\n\
            _ => A;\n\
            }";
        let ir = compile(&program(keymap, &format!("{LAYERS}{shift}")));
        let got = run(
            &ir,
            &rows(&[
                (0, p(3)),
                (50, p(2)),
                (60, r(2)),
                (150, p(2)),
                (160, r(2)),
                (200, r(3)),
            ]),
        );
        assert_eq!(
            got,
            [
                (50 * MS, kb(&["Left"])),
                (60 * MS, kb(&[])),
                (150 * MS, kb(&["N7"])),
                (160 * MS, kb(&[])),
            ]
        );
    }
}
