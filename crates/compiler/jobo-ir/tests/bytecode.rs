//! A program written as bytecode reads back unchanged (plan 2b, Tasks 2
//! and 3).

use jobo_bytecode::Bytecode;
use jobo_ir::{
    Arm, Behavior, BehaviorValue, BinOp, Block, CoerceKind, Expr, ExprKind, Function, HostRead,
    Outcome, OutputItem, Pattern, Program, Stmt, Subject, Term, Timeout, Type, TypeId, UnOp, Value,
    WaitArm, from_bytecode, to_bytecode,
};

fn e(ty: TypeId, kind: ExprKind) -> Expr {
    Expr { ty, kind }
}

fn b(x: Expr) -> Box<Expr> {
    Box::new(x)
}

fn function(result: TypeId, local_types: Vec<TypeId>, params: u32, body: Expr) -> Function {
    Function {
        params,
        locals: local_types.len() as u32,
        local_types,
        result,
        body,
    }
}

#[track_caller]
fn round_trips(p: &Program) {
    let bytes = to_bytecode(p).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    assert_eq!(from_bytecode(&code).as_ref(), Some(p));
}

fn bootloader() -> Value {
    Value::Behavior(BehaviorValue::Bootloader)
}

/// The keymap alone: `_ => bootloader()`.
fn minimal() -> Program {
    let mut p = Program::default();
    let beh = p.types.intern(Type::Behavior);
    let source = p.types.intern(Type::Source);
    p.functions.push(function(
        beh,
        vec![source],
        1,
        e(beh, ExprKind::Const(bootloader())),
    ));
    p.keys = 2;
    p
}

#[test]
fn a_minimal_program_round_trips() {
    round_trips(&minimal());
}

#[test]
fn the_info_fields_round_trip() {
    let mut p = minimal();
    p.keys = 6;
    p.encoders = 1;
    p.indicators = 2;
    p.halves = 2;
    p.deferral_capacity = 9;
    p.behavior_data = 4;
    p.functions.push(p.functions[0].clone());
    p.keymap = 1;
    round_trips(&p);
}

#[test]
fn hardware_round_trips() {
    use jobo_ir::{Debounce, EncoderSetting, Hardware, KeySetting, Mode, Timing};
    let mut p = minimal();
    p.encoders = 1;
    let eager = Debounce {
        mode: Mode::Eager,
        duration: 5000,
    };
    p.hardware = Hardware {
        timing: Timing {
            scan_period: 1000,
            latency: (1 << 33) + 6000,
        },
        keys: vec![
            KeySetting {
                press: eager,
                release: eager,
            },
            KeySetting {
                press: Debounce {
                    mode: Mode::Deferred,
                    duration: 5000,
                },
                release: Debounce {
                    mode: Mode::Eager,
                    duration: 3000,
                },
            },
        ],
        encoders: vec![EncoderSetting {
            resolution: 2,
            reversed: true,
        }],
        host: jobo_ir::HostSetting {
            remote_wakeup: true,
            capacity: Some(6),
        },
        keys_wiring: vec![jobo_ir::KeyWiring::Other; 2],
        encoder_pins: vec![jobo_ir::EncoderPins::default()],
        indicators: Vec::new(),
    };
    round_trips(&p);
}

#[test]
fn every_expression_round_trips() {
    let mut p = minimal();
    let t = &mut p.types;
    let int = t.intern(Type::Int);
    let bool_ = t.intern(Type::Bool);
    let unit = t.intern(Type::Unit);
    let dur = t.intern(Type::Duration);
    let hk = t.intern(Type::HostKey);
    let modifier = t.intern(Type::Modifier);
    let intent = t.intern(Type::Intent);
    let output = t.intern(Type::Output);
    let beh = t.intern(Type::Behavior);
    let source = t.intern(Type::Source);
    let func = t.intern(Type::Function);
    let ohk = t.intern(Type::Option(hk));
    let mods = t.intern(Type::Set(modifier));
    let pair = t.intern(Type::Record {
        id: 0,
        fields: vec![int, bool_],
    });
    let shape = t.intern(Type::Enum {
        id: 1,
        variants: vec![vec![], vec![int, dur]],
    });
    let one = || e(int, ExprKind::Const(Value::Int(1)));
    let yes = || e(bool_, ExprKind::Const(Value::Bool(true)));
    let x = || e(int, ExprKind::Local(0));
    let mut bodies = vec![
        e(dur, ExprKind::Const(Value::Duration(200_000))),
        e(
            mods,
            ExprKind::Const(Value::Set(vec![Value::Modifier(1), Value::Modifier(5)])),
        ),
        e(
            ohk,
            ExprKind::Const(Value::Option(Some(Box::new(Value::HostKey(4))))),
        ),
        e(ohk, ExprKind::Const(Value::Option(None))),
        e(
            output,
            ExprKind::Const(Value::Output(OutputItem::Consumer(3))),
        ),
        e(unit, ExprKind::Const(Value::Unit)),
        e(func, ExprKind::Const(Value::Function(0))),
        e(source, ExprKind::Const(Value::Source(1))),
        e(
            pair,
            ExprKind::Const(Value::Record(0, vec![Value::Int(-3), Value::Bool(false)])),
        ),
        e(
            shape,
            ExprKind::Const(Value::Variant(
                1,
                1,
                vec![Value::Int(7), Value::Duration(1 << 40)],
            )),
        ),
        e(
            beh,
            ExprKind::Call {
                func: 0,
                args: vec![e(source, ExprKind::Local(0))],
            },
        ),
        e(
            beh,
            ExprKind::CallValue {
                callee: b(e(func, ExprKind::Const(Value::Function(0)))),
                args: vec![e(source, ExprKind::Local(0))],
            },
        ),
        e(
            int,
            ExprKind::Field(b(e(pair, ExprKind::Record(0, vec![one(), yes()]))), 0),
        ),
        e(shape, ExprKind::Variant(1, 0, vec![])),
        e(
            shape,
            ExprKind::Variant(1, 1, vec![one(), e(dur, ExprKind::Local(1))]),
        ),
        e(
            mods,
            ExprKind::Set(vec![
                e(modifier, ExprKind::Const(Value::Modifier(0))),
                e(modifier, ExprKind::Const(Value::Modifier(2))),
            ]),
        ),
        e(int, ExprKind::If(b(yes()), b(one()), b(x()))),
        e(
            int,
            ExprKind::Match(
                b(x()),
                vec![
                    Arm {
                        pattern: Pattern::Value(int, Value::Int(1)),
                        guard: Some(yes()),
                        body: one(),
                    },
                    Arm {
                        pattern: Pattern::Wild,
                        guard: None,
                        body: x(),
                    },
                ],
            ),
        ),
        e(
            int,
            ExprKind::Block(
                vec![
                    Stmt::Let(1, one()),
                    Stmt::Assign(1, x()),
                    Stmt::Eval(yes()),
                    Stmt::Write(0, one()),
                    Stmt::Scoped(0, one()),
                    Stmt::ScopedAdd(1, e(mods, ExprKind::Set(vec![]))),
                ],
                Some(b(x())),
            ),
        ),
        e(unit, ExprKind::Block(vec![Stmt::Eval(one())], None)),
        e(unit, ExprKind::Block(vec![], None)),
        e(
            unit,
            ExprKind::While(b(yes()), b(e(unit, ExprKind::Block(vec![], None)))),
        ),
        e(
            unit,
            ExprKind::For {
                var: 1,
                start: b(one()),
                end: b(x()),
                body: b(e(unit, ExprKind::Block(vec![], None))),
                site: 0,
            },
        ),
        e(
            unit,
            ExprKind::ForIn {
                var: 1,
                set: b(e(mods, ExprKind::Set(vec![]))),
                body: b(e(unit, ExprKind::Block(vec![], None))),
                site: 0,
            },
        ),
        e(bool_, ExprKind::Host(HostRead::Led(2))),
        e(bool_, ExprKind::Host(HostRead::Suspended)),
        e(
            beh,
            ExprKind::Behavior {
                id: 3,
                args: vec![one(), e(beh, ExprKind::Const(bootloader()))],
                site: 9,
            },
        ),
        e(
            intent,
            ExprKind::Intent {
                key: b(e(ohk, ExprKind::Const(Value::Option(None)))),
                add: b(e(mods, ExprKind::Set(vec![]))),
                suppress: b(e(mods, ExprKind::Set(vec![]))),
            },
        ),
        e(int, ExprKind::Return(b(one()))),
        e(source, ExprKind::SelfSource),
        e(int, ExprKind::State(0)),
        e(mods, ExprKind::BaseValue(1)),
    ];
    for op in [UnOp::Neg, UnOp::Not, UnOp::Size, UnOp::SourceOfKey] {
        bodies.push(e(int, ExprKind::Unary(op, b(x()))));
    }
    for op in [
        BinOp::Or,
        BinOp::And,
        BinOp::Eq,
        BinOp::Ne,
        BinOp::Lt,
        BinOp::Le,
        BinOp::Gt,
        BinOp::Ge,
        BinOp::In,
        BinOp::Union,
        BinOp::Inter,
        BinOp::Add,
        BinOp::Sub,
        BinOp::Mul,
        BinOp::Div,
        BinOp::Rem,
    ] {
        bodies.push(e(int, ExprKind::Binary(op, b(x()), b(one()))));
    }
    for kind in [
        CoerceKind::IntentOf,
        CoerceKind::OutputOf,
        CoerceKind::BehaviorOf,
        CoerceKind::SomeOf,
    ] {
        bodies.push(e(int, ExprKind::Coerce(kind, b(x()))));
    }
    for body in bodies {
        p.functions.push(function(body.ty, vec![int, dur], 1, body));
    }
    round_trips(&p);
}

#[test]
fn every_pattern_round_trips() {
    let mut p = minimal();
    let t = &mut p.types;
    let int = t.intern(Type::Int);
    let key = t.intern(Type::Key);
    let source = t.intern(Type::Source);
    let oint = t.intern(Type::Option(int));
    let pair = t.intern(Type::Record {
        id: 0,
        fields: vec![int, oint],
    });
    let shape = t.intern(Type::Enum {
        id: 1,
        variants: vec![vec![], vec![pair, int]],
    });
    let arm = |pattern| Arm {
        pattern,
        guard: None,
        body: e(int, ExprKind::Const(Value::Int(0))),
    };
    let on_shape = vec![
        arm(Pattern::Variant(
            1,
            1,
            vec![
                Pattern::Record(0, vec![Pattern::Value(int, Value::Int(4)), Pattern::None]),
                Pattern::Bind(1),
            ],
        )),
        arm(Pattern::Variant(
            1,
            1,
            vec![
                Pattern::Record(
                    0,
                    vec![
                        Pattern::Wild,
                        Pattern::Some(Box::new(Pattern::Or(vec![
                            Pattern::Value(int, Value::Int(1)),
                            Pattern::Value(int, Value::Int(2)),
                        ]))),
                    ],
                ),
                Pattern::Wild,
            ],
        )),
        arm(Pattern::Value(shape, Value::Variant(1, 0, vec![]))),
    ];
    let on_source = vec![
        arm(Pattern::SourceKey(1)),
        arm(Pattern::SourceOfKey(Box::new(Pattern::Value(
            key,
            Value::Key(0),
        )))),
        arm(Pattern::SourceOfKey(Box::new(Pattern::Bind(1)))),
        arm(Pattern::Wild),
    ];
    p.functions.push(function(
        int,
        vec![shape, int],
        1,
        e(
            int,
            ExprKind::Match(b(e(shape, ExprKind::Local(0))), on_shape),
        ),
    ));
    p.functions.push(function(
        int,
        vec![source, key],
        1,
        e(
            int,
            ExprKind::Match(b(e(source, ExprKind::Local(0))), on_source),
        ),
    ));
    round_trips(&p);
}

#[test]
fn behavior_constants_round_trip() {
    let mut p = minimal();
    let t = &mut p.types;
    let int = t.intern(Type::Int);
    let beh = t.intern(Type::Behavior);
    let obeh = t.intern(Type::Option(beh));
    let holder = t.intern(Type::Record {
        id: 0,
        fields: vec![int, beh],
    });
    let choice = t.intern(Type::Enum {
        id: 1,
        variants: vec![vec![], vec![beh, int]],
    });
    let hold = Value::Behavior(BehaviorValue::Hold(OutputItem::Intent {
        key: Some(4),
        add: 2,
        suppress: 0,
    }));
    let reset = Value::Behavior(BehaviorValue::Reset);
    let consts = [
        (beh, hold.clone()),
        (beh, bootloader()),
        (beh, reset.clone()),
        (obeh, Value::Option(Some(Box::new(reset)))),
        (obeh, Value::Option(None)),
        (holder, Value::Record(0, vec![Value::Int(5), hold.clone()])),
        (choice, Value::Variant(1, 1, vec![hold, Value::Int(6)])),
        (choice, Value::Variant(1, 0, vec![])),
    ];
    for (ty, v) in consts {
        p.functions
            .push(function(ty, vec![], 0, e(ty, ExprKind::Const(v))));
    }
    round_trips(&p);
}

#[test]
fn states_and_bindings_round_trip() {
    let mut p = minimal();
    let t = &mut p.types;
    let modifier = t.intern(Type::Modifier);
    let mods = t.intern(Type::Set(modifier));
    let bool_ = t.intern(Type::Bool);
    let layer = t.intern(Type::Enum {
        id: 0,
        variants: vec![vec![], vec![], vec![]],
    });
    p.states = vec![
        Value::Set(vec![Value::Modifier(0), Value::Modifier(7)]),
        Value::Variant(0, 2, vec![]),
    ];
    p.state_types = vec![mods, layer];
    p.indicators = 1;
    p.bindings.push(function(
        bool_,
        vec![bool_],
        0,
        e(
            bool_,
            ExprKind::Binary(
                BinOp::Eq,
                b(e(layer, ExprKind::State(1))),
                b(e(layer, ExprKind::Const(Value::Variant(0, 1, vec![])))),
            ),
        ),
    ));
    round_trips(&p);
}

/// A behavior `hop(tap t: Behavior, n: Int)` that does nothing.
fn hop(beh: TypeId, int: TypeId) -> Behavior {
    Behavior {
        params: 2,
        locals: 2,
        local_types: vec![beh, int],
        blocks: vec![Block {
            stmts: vec![],
            term: Term::Finish,
        }],
        entry: 0,
    }
}

#[test]
fn every_term_round_trips() {
    let mut p = minimal();
    let t = &mut p.types;
    let int = t.intern(Type::Int);
    let bool_ = t.intern(Type::Bool);
    let dur = t.intern(Type::Duration);
    let beh = t.intern(Type::Behavior);
    let source = t.intern(Type::Source);
    let key = t.intern(Type::Key);
    let output = t.intern(Type::Output);
    let yes = || e(bool_, ExprKind::Const(Value::Bool(true)));
    let out = || {
        e(
            output,
            ExprKind::Const(Value::Output(OutputItem::Consumer(2))),
        )
    };
    let arm = |outcome, guard, block| WaitArm {
        outcome,
        guard,
        block,
    };
    let goto = |b| Block {
        stmts: vec![],
        term: Term::Goto(b),
    };
    let blocks = vec![
        Block {
            stmts: vec![
                Stmt::Claim(out()),
                Stmt::End(out()),
                Stmt::Tap(out()),
                Stmt::Take,
                Stmt::Let(2, e(int, ExprKind::Const(Value::Int(3)))),
            ],
            term: Term::If(yes(), 1, 2),
        },
        Block {
            stmts: vec![],
            term: Term::Match(
                e(source, ExprKind::SelfSource),
                vec![
                    (Pattern::SourceKey(0), Some(yes()), 2),
                    (
                        Pattern::SourceOfKey(Box::new(Pattern::Value(key, Value::Key(1)))),
                        None,
                        3,
                    ),
                    (Pattern::Bind(3), None, 4),
                ],
            ),
        },
        Block {
            stmts: vec![],
            term: Term::Wait {
                outcomes: vec![
                    arm(Outcome::Press(Subject::SelfSource), None, 3),
                    arm(Outcome::Release(Subject::Other(None)), Some(yes()), 4),
                    arm(
                        Outcome::Press(Subject::Other(Some(Pattern::Bind(3)))),
                        None,
                        5,
                    ),
                    arm(
                        Outcome::Press(Subject::Source(Pattern::SourceKey(1))),
                        None,
                        6,
                    ),
                    arm(Outcome::Release(Subject::Deferred(None)), None, 7),
                    arm(
                        Outcome::Release(Subject::Deferred(Some(Pattern::Wild))),
                        None,
                        7,
                    ),
                    arm(Outcome::Led(1, Some(true)), None, 3),
                    arm(Outcome::Led(2, Some(false)), None, 3),
                    arm(Outcome::Led(0, None), None, 3),
                    arm(Outcome::Suspend, None, 4),
                    arm(Outcome::Resume, None, 4),
                    arm(Outcome::Full, None, 4),
                ],
                timeout: Some(Timeout {
                    duration: e(dur, ExprKind::Const(Value::Duration(200_000))),
                    guard: Some(yes()),
                    block: 5,
                }),
                deferring: true,
            },
        },
        Block {
            stmts: vec![],
            term: Term::Wait {
                outcomes: vec![arm(Outcome::Press(Subject::SelfSource), None, 4)],
                timeout: None,
                deferring: false,
            },
        },
        Block {
            stmts: vec![],
            term: Term::Become {
                tap: true,
                target: e(beh, ExprKind::Local(0)),
            },
        },
        Block {
            stmts: vec![],
            term: Term::Become {
                tap: false,
                target: e(beh, ExprKind::Const(bootloader())),
            },
        },
        Block {
            stmts: vec![],
            term: Term::Bootloader,
        },
        Block {
            stmts: vec![],
            term: Term::Reset,
        },
        goto(8),
        Block {
            stmts: vec![],
            term: Term::Finish,
        },
    ];
    p.behaviors.push(Behavior {
        params: 2,
        locals: 4,
        local_types: vec![beh, int, int, source],
        blocks,
        entry: 0,
    });
    round_trips(&p);
}

#[test]
fn declared_behavior_constants_round_trip() {
    let mut p = minimal();
    let int = p.types.intern(Type::Int);
    let beh = p.types.intern(Type::Behavior);
    let holder = p.types.intern(Type::Record {
        id: 0,
        fields: vec![beh],
    });
    p.behaviors.push(hop(beh, int));
    p.behaviors.push(Behavior {
        params: 1,
        locals: 1,
        local_types: vec![holder],
        blocks: vec![Block {
            stmts: vec![],
            term: Term::Finish,
        }],
        entry: 0,
    });
    let hold = Value::Behavior(BehaviorValue::Hold(OutputItem::Intent {
        key: None,
        add: 1,
        suppress: 4,
    }));
    let inner = Value::Behavior(BehaviorValue::Decl {
        id: 0,
        args: vec![hold, Value::Int(-1)],
    });
    let outer = Value::Behavior(BehaviorValue::Decl {
        id: 0,
        args: vec![inner.clone(), Value::Int(200)],
    });
    let boxed = Value::Behavior(BehaviorValue::Decl {
        id: 1,
        args: vec![Value::Record(0, vec![inner])],
    });
    for v in [outer, boxed] {
        p.functions
            .push(function(beh, vec![], 0, e(beh, ExprKind::Const(v))));
    }
    round_trips(&p);
}

/// A bytecode assembled from its sections' words, as `to_bytecode` lays
/// them out: Info, Types, Constants, Exprs, Patterns, Functions,
/// Bindings, Behaviors, States; then the base structures.
fn assemble(sections: [Vec<u32>; 9]) -> Vec<u8> {
    let mut sections = sections.to_vec();
    sections.push(vec![3, 4, 8, 12, 0, 0, 2, 0, 1, 0, 0, 0, 2, 0, 0, 0]);
    let mut w = vec![
        jobo_bytecode::MAGIC,
        jobo_bytecode::VERSION,
        0,
        0,
        0,
        0,
        jobo_bytecode::SECTIONS,
        0,
    ];
    let mut at = jobo_bytecode::HEADER + 2 * jobo_bytecode::SECTIONS;
    for s in &sections {
        w.extend([at, s.len() as u32]);
        at += s.len() as u32;
    }
    // The reserved section and an empty Hardware section.
    w.extend([0, 0, 0, 0]);
    w.extend(sections.into_iter().flatten());
    jobo_bytecode::seal(&mut w);
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// One function, of no parameters, returning `Int` (type 0) with the
/// body at `body` in `exprs`; the constant pool holds an `Int` at 0.
fn one_function(types: Vec<u32>, exprs: Vec<u32>, body: u32) -> Vec<u8> {
    assemble([
        vec![2, 0, 0, 0, 16, 0, 0, 0, 1, 64, 64, 0, 0],
        types,
        vec![5],
        exprs,
        vec![],
        vec![1, 2, 0, 0, 0, body],
        vec![0],
        vec![0],
        vec![0],
    ])
}

#[test]
fn a_crafted_bytecode_reads_back() {
    // The helpers make what `to_bytecode` makes.
    let bytes = one_function(vec![1, 2, 2], vec![0, 0, 0], 0);
    let p = from_bytecode(&Bytecode::new(&bytes).unwrap()).unwrap();
    assert_eq!(p.functions[0].body.kind, ExprKind::Const(Value::Int(5)));
}

#[test]
fn nesting_deeper_than_the_limit_is_rejected() {
    // `return return … 5`, far deeper than any program.
    let mut exprs = vec![0, 0, 0];
    for i in 0..5000 {
        exprs.extend([19, 0, 3 * i]);
    }
    let bytes = one_function(vec![1, 2, 2], exprs, 3 * 5000);
    assert_eq!(from_bytecode(&Bytecode::new(&bytes).unwrap()), None);
    // At the limit, it reads.
    let depth = jobo_bytecode::MAX_DEPTH - 1;
    let mut exprs = vec![0, 0, 0];
    for i in 0..depth {
        exprs.extend([19, 0, 3 * i]);
    }
    let bytes = one_function(vec![1, 2, 2], exprs, 3 * depth);
    assert!(from_bytecode(&Bytecode::new(&bytes).unwrap()).is_some());
}

#[test]
fn a_child_shared_by_two_parents_is_rejected() {
    // Node i adds node i - 1 to itself: 40 levels would expand to 2^40
    // nodes.
    let mut fixed = vec![0, 0, 0];
    for i in 0..40u32 {
        let child = if i == 0 { 0 } else { 3 + 5 * (i - 1) };
        fixed.extend([5, 0, 11, child, child]);
    }
    let body = 3 + 5 * 39;
    let bytes = one_function(vec![1, 2, 2], fixed, body);
    assert_eq!(from_bytecode(&Bytecode::new(&bytes).unwrap()), None);
}

#[test]
fn a_type_too_large_to_hold_is_rejected() {
    // Type i is a record of two fields of type i - 1: 40 levels.
    let n = 41u32;
    let mut types = vec![n];
    let mut at = 1 + n;
    let mut body = Vec::new();
    for i in 0..n {
        types.push(at);
        let w: Vec<u32> = if i == 0 {
            vec![2]
        } else {
            vec![16, i, 2, i - 1, i - 1]
        };
        at += w.len() as u32;
        body.extend(w);
    }
    types.extend(body);
    let bytes = one_function(types, vec![0, 0, 0], 0);
    assert_eq!(from_bytecode(&Bytecode::new(&bytes).unwrap()), None);
}

#[test]
fn structures_round_trip() {
    use jobo_ir::{Shape, Structure};
    let mut p = minimal();
    p.behavior_data = 4;
    p.structures.push(Structure {
        shape: Shape::Decl {
            id: 0,
            children: vec![0, u32::MAX],
        },
        data: 2,
    });
    p.structures.push(Structure {
        shape: Shape::Decl {
            id: 1,
            children: vec![3],
        },
        data: 4,
    });
    round_trips(&p);
}

#[test]
fn a_structure_naming_itself_does_not_read_back() {
    use jobo_ir::{Shape, Structure};
    let mut p = minimal();
    p.structures.push(Structure {
        shape: Shape::Decl {
            id: 0,
            children: vec![3],
        },
        data: 0,
    });
    let bytes = to_bytecode(&p).expect("within the limits");
    let code = Bytecode::new(&bytes).unwrap();
    assert_eq!(from_bytecode(&code), None);
}

#[test]
fn info_carries_the_bounds() {
    let mut p = minimal();
    p.handovers = 2;
    p.chain = 3;
    let b = jobo_ir::bounds(&p).unwrap();
    let bytes = to_bytecode(&p).expect("within the limits");
    let code = Bytecode::new(&bytes).unwrap();
    let info = code.info().unwrap();
    assert_eq!(
        (info.handovers, info.claims, info.stack, info.depth),
        (2, b.claims, b.stack, b.depth)
    );
    assert_eq!(info.chain, 3);
    assert!(b.burst > 0);
    assert_eq!(info.burst, b.burst);
    // The IR round trip keeps the chain.
    assert_eq!(from_bytecode(&code).map(|q| q.chain), Some(3));
}

#[test]
fn pins_round_trip() {
    use jobo_ir::{
        Debounce, EncoderPins, EncoderSetting, Hardware, IndicatorPin, KeySetting, KeyWiring, Mode,
        Timing,
    };
    let mut p = minimal();
    p.keys = 3;
    p.encoders = 1;
    p.indicators = 2;
    p.target = jobo_bytecode::target::Target {
        mcu: jobo_bytecode::target::Mcu::Nrf52840,
        bootloader: Some(jobo_bytecode::target::Bootloader::AdafruitNrf52),
    };
    let eager = Debounce {
        mode: Mode::Eager,
        duration: 5000,
    };
    let key = KeySetting {
        press: eager,
        release: eager,
    };
    p.hardware = Hardware {
        timing: Timing {
            scan_period: 1000,
            latency: 1000,
        },
        keys: vec![key; 3],
        encoders: vec![EncoderSetting {
            resolution: 4,
            reversed: false,
        }],
        host: jobo_ir::HostSetting::default(),
        keys_wiring: vec![
            KeyWiring::Direct {
                pin: 2,
                active_high: false,
            },
            KeyWiring::Direct {
                pin: 45,
                active_high: true,
            },
            KeyWiring::Other,
        ],
        encoder_pins: vec![EncoderPins { a: 3, b: 28 }],
        indicators: vec![
            IndicatorPin {
                pin: 26,
                lit_high: false,
            },
            IndicatorPin {
                pin: 6,
                lit_high: true,
            },
        ],
    };
    round_trips(&p);
    let bytes = to_bytecode(&p).unwrap();
    let code = Bytecode::new(&bytes).unwrap();
    assert_eq!(code.target(), (1, 1));
    assert_eq!(
        code.key_wiring(1),
        Some(KeyWiring::Direct {
            pin: 45,
            active_high: true
        })
    );
    assert_eq!(code.key_wiring(2), Some(KeyWiring::Other));
    assert_eq!(code.key_wiring(3), None);
    assert_eq!(code.encoder_pins(0), Some(EncoderPins { a: 3, b: 28 }));
    assert_eq!(
        code.indicator_pin(0),
        Some(IndicatorPin {
            pin: 26,
            lit_high: false
        })
    );
    assert_eq!(code.indicator_pin(2), None);
}

#[test]
fn a_region_holds_one_bytecode() {
    let bytes = to_bytecode(&minimal()).unwrap();
    let mut region = bytes.clone();
    region.extend([0xFF; 100]);
    let code = Bytecode::in_region(&region).unwrap();
    assert_eq!(
        from_bytecode(&code),
        from_bytecode(&Bytecode::new(&bytes).unwrap())
    );
    // The length word passes the region's end.
    assert_eq!(
        Bytecode::in_region(&bytes[..bytes.len() - 4]).err(),
        Some(jobo_bytecode::BytecodeError::Length)
    );
    assert_eq!(
        Bytecode::in_region(&[0, 1, 2]).err(),
        Some(jobo_bytecode::BytecodeError::Length)
    );
}

/// A target number this compiler does not know is read as it is by the
/// reader, but no IR names it.
#[test]
fn an_unknown_target_is_not_a_program() {
    let bytes = to_bytecode(&minimal()).unwrap();
    let mut w: Vec<u32> = bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    w[4] = 99;
    jobo_bytecode::seal(&mut w);
    let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
    let code = Bytecode::new(&bytes).unwrap();
    assert_eq!(code.target(), (99, 0));
    assert_eq!(from_bytecode(&code), None);
}
