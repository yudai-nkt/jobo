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
