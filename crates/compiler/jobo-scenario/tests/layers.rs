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

/// The types of the program below, by id.
const LAYER: u32 = 0;
const LAYERS: u32 = 1;
const BEH: u32 = 2;
const SOURCE: u32 = 3;
const BOOL: u32 = 4;

fn e(ty: u32, kind: jobo_ir::ExprKind) -> jobo_ir::Expr {
    jobo_ir::Expr { ty, kind }
}

const A: u8 = 4;
const B: u8 = 5;

/// The layer `Nav`: variant 0 of user type 0.
fn nav() -> Value {
    Value::Variant(0, 0, Vec::new())
}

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

/// `scoped layers |= #{Nav}`, then a wait for its own release.
fn momentary() -> Behavior {
    let first = Block {
        stmts: vec![Stmt::ScopedAdd(
            0,
            e(LAYERS, jobo_ir::ExprKind::Const(Value::Set(vec![nav()]))),
        )],
        term: Term::Wait {
            outcomes: vec![WaitArm {
                outcome: Outcome::Release(Subject::SelfSource),
                guard: None,
                block: 1,
            }],
            timeout: None,
            deferring: false,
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

/// Keys K0 to K2, one variable `layers`, initially empty: K0 and K1 hold
/// `Nav`; K2 is `B` while `Nav` is in `layers`, else `A`.
fn program() -> Program {
    let held = |k| Arm {
        pattern: Pattern::SourceKey(k),
        guard: None,
        body: e(
            BEH,
            jobo_ir::ExprKind::Behavior {
                site: 0,
                id: 0,
                args: Vec::new(),
            },
        ),
    };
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
                    held(0),
                    held(1),
                    Arm {
                        pattern: Pattern::Wild,
                        guard: None,
                        body: e(
                            BEH,
                            jobo_ir::ExprKind::If(
                                Box::new(e(
                                    BOOL,
                                    jobo_ir::ExprKind::Binary(
                                        BinOp::In,
                                        Box::new(e(LAYER, jobo_ir::ExprKind::Const(nav()))),
                                        Box::new(e(LAYERS, jobo_ir::ExprKind::State(0))),
                                    ),
                                )),
                                Box::new(hold(B)),
                                Box::new(hold(A)),
                            ),
                        ),
                    },
                ],
            ),
        ),
    };
    // The state's type: a set of the layers (type 0, whose one variant
    // is `Nav`).
    let mut types = jobo_ir::Types::default();
    let layer = types.intern(jobo_ir::Type::Enum {
        id: 0,
        variants: vec![vec![]],
    });
    let layers = types.intern(jobo_ir::Type::Set(layer));
    types.intern(jobo_ir::Type::Behavior);
    types.intern(jobo_ir::Type::Source);
    types.intern(jobo_ir::Type::Bool);
    // `momentary()`, with no arguments, is one more structure.
    let mut structures = jobo_ir::Structure::base();
    structures.push(jobo_ir::Structure {
        shape: jobo_ir::Shape::Decl {
            id: 0,
            children: vec![],
        },
        data: 0,
    });
    Program {
        functions: vec![keymap],
        behaviors: vec![momentary()],
        keymap: 0,
        keys: 3,
        states: vec![Value::Set(Vec::new())],
        state_types: vec![layers],
        types,
        structures,
        behavior_data: 2,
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

    /// The program of ch. 8's dynamic vectors, with `K8 => I` in place
    /// of its tap-hold, which a later step brings.
    const CH8: &str = "import intrinsic.mcu;\n\
\n\
connector FootprintX {\n\
  positions { p0: Io; p1: Io; p2: Io; p3: Io; p4: Io; p5: Io; p6: Io; vcc: Power; gnd: Ground; };\n\
}\n\
\n\
connector FootprintY {\n\
  positions { p0: Io; p1: Io; p2: Io; p3: Io; vcc: Power; gnd: Ground; };\n\
}\n\
\n\
board VirtualBoard implements FootprintX {\n\
  mcu: mcu.Virtual;\n\
  pins {\n\
    D0 = P0; D1 = P1; D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6;\n\
    D7 = P7; D8 = P8; D9 = P9; D10 = P10; D11 = P11; D12 = P12; D13 = P13;\n\
    D14 = P14; D15 = P15; D16 = P16; D17 = P17; D18 = P18; D19 = P19; D20 = P20;\n\
  };\n\
  FootprintX { p0 = D0; p1 = D1; p2 = D2; p3 = D3; p4 = D4; p5 = D5; p6 = D6; };\n\
  parts { Led = P21; };\n\
}\n\
\n\
hardware Pad {\n\
  board: VirtualBoard;\n\
  keys {\n\
    K0 = direct(D0, active: Low);\n\
    K1 = direct(D1, active: Low);\n\
    K2 = direct(D2, active: Low);\n\
    K3 = direct(D3, active: Low);\n\
    K4 = direct(D4, active: Low);\n\
    K5 = direct(D5, active: Low);\n\
    K6 = direct(D6, active: Low);\n\
    K7 = direct(D7, active: Low);\n\
    K8 = direct(D8, active: Low);\n\
    K9 = direct(D9, active: Low);\n\
  };\n\
  encoder E0 = encoder(a: D10, b: D11, resolution: 4);\n\
  layout { K0 K1 K2 K3 K4 K5 K6 K7 K8 K9; };\n\
  debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
  host: usb();\n\
}\n\
\n\
type Layer = Nav | Sym | Numpad;\n\
state layers: Set<Layer> = #{};\n\
\n\
behavior momentary(l: Layer) involves await, writes {\n\
  scoped layers |= #{l};\n\
  match await { release(self) => (); };\n\
}\n\
\n\
behavior toggle(l: Layer) involves reads, writes {\n\
  layers := if l in layers { base_value(layers) - #{l}; }\n\
            else { base_value(layers) | #{l}; };\n\
}\n\
\n\
behavior to(l: Layer) involves writes { layers := #{l}; }\n\
\n\
behavior lock(l: Layer) involves reads, writes {\n\
  layers := if l in base_value(layers) { base_value(layers) - #{l}; }\n\
            else { base_value(layers) | #{l}; };\n\
}\n\
\n\
base main_keys {\n\
  K0 => momentary(Nav);\n\
  K1 => momentary(Sym);\n\
  K2 => A;\n\
  K3 => B;\n\
  K4 => toggle(Numpad);\n\
  K5 => momentary(Nav);\n\
  K6 => toggle(Nav);\n\
  K7 => to(Nav);\n\
  K8 => I;\n\
  K9 => lock(Nav);\n\
  E0.cw  => VolumeUp;\n\
  E0.ccw => VolumeDown;\n\
}\n\
layer nav_keys { K2 => Left; E0.cw => PageDown; _ => None; }\n\
layer sym_keys { K2 => N1; K3 => N2; _ => None; }\n\
layer num_keys { K2 => N7; K3 => N8; _ => None; }\n\
\n\
keymap keys(src) = chain layers {\n\
  Sym => sym_keys(src);\n\
  Nav => nav_keys(src);\n\
  Numpad => num_keys(src);\n\
} over main_keys(src);\n\
\n\
main = Firmware { hardware: Pad, keymap: keys };\n\
";

    fn ch8_rows(inputs: &[(Time, Input)]) -> Vec<(Time, Output)> {
        run(&compile(CH8), &rows(inputs))
    }

    #[test]
    fn tv_8_38_no_input() {
        assert_eq!(ch8_rows(&[]), []);
    }

    #[test]
    fn tv_8_24_transparent_to_the_next_active_layer() {
        let got = ch8_rows(&[
            (0, p(4)),
            (10, r(4)),
            (20, p(0)),
            (30, p(3)),
            (40, r(3)),
            (50, p(2)),
            (60, r(2)),
            (70, r(0)),
        ]);
        assert_eq!(
            got,
            [
                (30 * MS, kb(&["N8"])),
                (40 * MS, kb(&[])),
                (50 * MS, kb(&["Left"])),
                (60 * MS, kb(&[])),
            ]
        );
    }

    #[test]
    fn tv_8_25_priority_by_position() {
        let got = ch8_rows(&[
            (0, p(0)),
            (10, p(1)),
            (20, p(2)),
            (30, r(2)),
            (40, r(0)),
            (50, r(1)),
            (60, p(1)),
            (70, p(0)),
            (80, p(2)),
            (90, r(2)),
            (100, r(0)),
            (110, r(1)),
        ]);
        assert_eq!(
            got,
            [
                (20 * MS, kb(&["N1"])),
                (30 * MS, kb(&[])),
                (80 * MS, kb(&["N1"])),
                (90 * MS, kb(&[])),
            ]
        );
    }

    #[test]
    fn an_entry_that_is_a_behavior_hides_the_rest() {
        // TV 8.42: `Sym => main_keys(src)` is `Some` of a behavior for
        // every key, so `Nav` below it never shows.
        let src = CH8.replace("Sym => sym_keys(src);", "Sym => main_keys(src);");
        assert_ne!(src, CH8);
        let got = run(
            &compile(&src),
            &rows(&[(0, p(1)), (10, p(0)), (20, p(2)), (30, r(2))]),
        );
        assert_eq!(got, [(20 * MS, kb(&["A"])), (30 * MS, kb(&[]))]);
    }
}
