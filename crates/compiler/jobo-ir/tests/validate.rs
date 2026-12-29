//! The IR's type check, which the lowering must always pass (plan 2a,
//! Task 3).

use jobo_ir::{BinOp, Expr, ExprKind, Function, Program, Type, Value, validate};

fn with_function(f: impl FnOnce(&mut Program) -> Function) -> Program {
    let mut p = Program::default();
    let f = f(&mut p);
    p.functions.push(f);
    p
}

#[test]
fn a_well_typed_function_is_valid() {
    let p = with_function(|p| {
        let int = p.types.intern(Type::Int);
        let bool_ = p.types.intern(Type::Bool);
        let x = Expr {
            ty: int,
            kind: ExprKind::Local(0),
        };
        let one = Expr {
            ty: int,
            kind: ExprKind::Const(Value::Int(1)),
        };
        Function {
            params: 1,
            locals: 1,
            local_types: vec![int],
            result: bool_,
            body: Expr {
                ty: bool_,
                kind: ExprKind::Binary(BinOp::Eq, Box::new(x), Box::new(one)),
            },
        }
    });
    assert_eq!(validate(&p), Ok(()));
}

#[test]
fn equality_of_two_types_is_invalid() {
    let p = with_function(|p| {
        let int = p.types.intern(Type::Int);
        let bool_ = p.types.intern(Type::Bool);
        let x = Expr {
            ty: int,
            kind: ExprKind::Const(Value::Int(1)),
        };
        let y = Expr {
            ty: bool_,
            kind: ExprKind::Const(Value::Bool(true)),
        };
        Function {
            params: 0,
            locals: 0,
            local_types: vec![],
            result: bool_,
            body: Expr {
                ty: bool_,
                kind: ExprKind::Binary(BinOp::Eq, Box::new(x), Box::new(y)),
            },
        }
    });
    assert!(validate(&p).is_err());
}

#[test]
fn a_local_of_another_type_is_invalid() {
    let p = with_function(|p| {
        let int = p.types.intern(Type::Int);
        let bool_ = p.types.intern(Type::Bool);
        Function {
            params: 1,
            locals: 1,
            local_types: vec![int],
            result: bool_,
            body: Expr {
                ty: bool_,
                kind: ExprKind::Local(0),
            },
        }
    });
    assert!(validate(&p).is_err());
}

#[test]
fn a_constant_not_of_its_type_is_invalid() {
    let p = with_function(|p| {
        let intent = p.types.intern(Type::Intent);
        Function {
            params: 0,
            locals: 0,
            local_types: vec![],
            result: intent,
            body: Expr {
                ty: intent,
                kind: ExprKind::Const(Value::HostKey(4)),
            },
        }
    });
    assert!(validate(&p).is_err());
}

/// A one-function program whose body is `body(types)`, of result `Bool`.
fn returning(body: impl FnOnce(&mut Program) -> Expr) -> Program {
    with_function(|p| {
        let bool_ = p.types.intern(Type::Bool);
        let body = body(p);
        Function {
            params: 0,
            locals: 0,
            local_types: vec![],
            result: bool_,
            body,
        }
    })
}

#[test]
fn a_coercion_of_the_wrong_result_type_is_invalid() {
    let p = returning(|p| {
        let bool_ = p.types.intern(Type::Bool);
        let host_key = p.types.intern(Type::HostKey);
        let k = Expr {
            ty: host_key,
            kind: ExprKind::Const(Value::HostKey(0)),
        };
        // `IntentOf` makes a key intent, not a `Bool`.
        Expr {
            ty: bool_,
            kind: ExprKind::Coerce(jobo_ir::CoerceKind::IntentOf, Box::new(k)),
        }
    });
    assert!(validate(&p).is_err());
}

#[test]
fn a_branch_of_another_type_than_its_if_is_invalid() {
    let p = returning(|p| {
        let bool_ = p.types.intern(Type::Bool);
        let int = p.types.intern(Type::Int);
        let c = |v| Expr {
            ty: bool_,
            kind: ExprKind::Const(Value::Bool(v)),
        };
        let one = Expr {
            ty: int,
            kind: ExprKind::Const(Value::Int(1)),
        };
        Expr {
            ty: bool_,
            kind: ExprKind::If(Box::new(c(true)), Box::new(one), Box::new(c(false))),
        }
    });
    assert!(validate(&p).is_err());
}

#[test]
fn a_record_field_of_the_wrong_type_is_invalid() {
    let p = returning(|p| {
        let bool_ = p.types.intern(Type::Bool);
        let int = p.types.intern(Type::Int);
        let rec = p.types.intern(Type::Record {
            id: 0,
            fields: vec![int],
        });
        let t = Expr {
            ty: bool_,
            kind: ExprKind::Const(Value::Bool(true)),
        };
        let r = Expr {
            ty: rec,
            kind: ExprKind::Record(0, vec![t]),
        };
        let _ = bool_;
        Expr {
            ty: bool_,
            kind: ExprKind::Block(vec![jobo_ir::Stmt::Eval(r)], None),
        }
    });
    assert!(validate(&p).is_err());
}

#[test]
fn a_tail_of_another_type_than_the_result_is_invalid() {
    let p = returning(|p| {
        let int = p.types.intern(Type::Int);
        let one = Expr {
            ty: int,
            kind: ExprKind::Const(Value::Int(1)),
        };
        Expr {
            ty: int,
            kind: ExprKind::Block(vec![], Some(Box::new(one))),
        }
    });
    assert!(validate(&p).is_err());
}

#[test]
fn a_value_pattern_of_another_type_is_invalid() {
    use jobo_ir::{Arm, Pattern};
    let p = with_function(|p| {
        let int = p.types.intern(Type::Int);
        let source = p.types.intern(Type::Source);
        p.types.intern(Type::Key);
        Function {
            params: 1,
            locals: 1,
            local_types: vec![source],
            result: int,
            body: Expr {
                ty: int,
                kind: ExprKind::Match(
                    Box::new(Expr {
                        ty: source,
                        kind: ExprKind::Local(0),
                    }),
                    vec![Arm {
                        // `Key(1)` where a `PhysicalKey` is wanted.
                        pattern: Pattern::SourceOfKey(Box::new(Pattern::Value(int, Value::Int(1)))),
                        guard: None,
                        body: Expr {
                            ty: int,
                            kind: ExprKind::Const(Value::Int(0)),
                        },
                    }],
                ),
            },
        }
    });
    assert!(validate(&p).is_err());
}

#[test]
fn a_structure_naming_a_later_one_is_invalid() {
    use jobo_ir::{Place, Problem, Shape, Structure};
    let mut p = Program::default();
    p.structures.push(Structure {
        shape: Shape::Decl {
            id: 0,
            children: vec![4],
        },
        data: 0,
    });
    p.structures.push(Structure {
        shape: Shape::Bootloader,
        data: 0,
    });
    assert_eq!(
        validate(&p).map_err(|e| (e.place, e.problem)),
        Err((Place::Structure(3), Problem::Structure))
    );
}

#[test]
fn a_structure_with_more_data_than_the_bound_is_invalid() {
    use jobo_ir::{Place, Problem, Shape, Structure};
    let mut p = Program::default();
    p.behaviors.push(jobo_ir::Behavior {
        params: 0,
        locals: 0,
        local_types: vec![],
        blocks: vec![jobo_ir::Block {
            stmts: vec![],
            term: jobo_ir::Term::Finish,
        }],
        entry: 0,
    });
    p.behavior_data = 1;
    p.structures.push(Structure {
        shape: Shape::Decl {
            id: 0,
            children: vec![],
        },
        data: 2,
    });
    assert_eq!(
        validate(&p).map_err(|e| (e.place, e.problem)),
        Err((Place::Structure(3), Problem::Structure))
    );
}
