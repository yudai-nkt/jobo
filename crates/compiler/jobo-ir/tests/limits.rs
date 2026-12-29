//! The bytecode format's limits are reported when a program is encoded
//! (plan 3, Task 1): a program within them reads back, one past them is
//! refused.

#![allow(clippy::disallowed_macros)]

use jobo_bytecode::{Bytecode, Limit, MAX_DEPTH, MAX_STRUCTURES, MAX_TYPE_NODES};
use jobo_ir::{
    BehaviorValue, Expr, ExprKind, Function, Program, Shape, Structure, Type, TypeId, UnOp, Value,
    from_bytecode, to_bytecode,
};

fn e(ty: TypeId, kind: ExprKind) -> Expr {
    Expr { ty, kind }
}

/// The keymap alone, `_ => bootloader()`, and a function whose body is
/// `-(-(…(-1)))`, `depth` expressions deep.
fn nested(depth: u32) -> Program {
    let mut p = Program::default();
    let beh = p.types.intern(Type::Behavior);
    let source = p.types.intern(Type::Source);
    let int = p.types.intern(Type::Int);
    p.functions.push(Function {
        params: 1,
        locals: 1,
        local_types: vec![source],
        result: beh,
        body: e(
            beh,
            ExprKind::Const(Value::Behavior(BehaviorValue::Bootloader)),
        ),
    });
    let mut body = e(int, ExprKind::Const(Value::Int(1)));
    for _ in 1..depth {
        body = e(int, ExprKind::Unary(UnOp::Neg, Box::new(body)));
    }
    p.functions.push(Function {
        params: 0,
        locals: 0,
        local_types: vec![],
        result: int,
        body,
    });
    p.keys = 1;
    p
}

#[track_caller]
fn reads_back(p: &Program) {
    let bytes = to_bytecode(p).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    assert_eq!(from_bytecode(&code).as_ref(), Some(p));
}

/// A record of `n` `Int` fields: `n + 1` nodes written out.
fn with_record(n: u32) -> Program {
    let mut p = nested(1);
    let int = p.types.intern(Type::Int);
    p.types.intern(Type::Record {
        id: 0,
        fields: vec![int; n as usize],
    });
    p
}

#[test]
fn limits_at_and_past() {
    reads_back(&nested(MAX_DEPTH));
    assert_eq!(to_bytecode(&nested(MAX_DEPTH + 1)), Err(Limit::Depth));

    reads_back(&with_record(MAX_TYPE_NODES - 1));
    assert_eq!(
        to_bytecode(&with_record(MAX_TYPE_NODES)),
        Err(Limit::TypeNodes)
    );

    let mut p = nested(1);
    let decl = Structure {
        shape: Shape::Decl {
            id: 0,
            children: vec![],
        },
        data: 0,
    };
    while p.structures.len() < MAX_STRUCTURES as usize {
        p.structures.push(decl.clone());
    }
    assert!(to_bytecode(&p).is_ok());
    p.structures.push(decl);
    assert_eq!(to_bytecode(&p), Err(Limit::Structures));
}

/// `n` functions, each calling the one before inside `depth` levels of
/// negation: the interpreter nests about `n` × `depth` deep.
fn chain(n: u32, depth: u32) -> Program {
    let mut p = nested(1);
    let int = p.types.intern(Type::Int);
    for i in 0..n {
        let mut body = if i == 0 {
            e(int, ExprKind::Const(Value::Int(1)))
        } else {
            e(
                int,
                ExprKind::Call {
                    func: p.functions.len() as u32 - 1,
                    args: vec![],
                },
            )
        };
        for _ in 1..depth {
            body = e(int, ExprKind::Unary(UnOp::Neg, Box::new(body)));
        }
        p.functions.push(Function {
            params: 0,
            locals: 0,
            local_types: vec![],
            result: int,
            body,
        });
    }
    p
}

#[test]
fn nesting_past_the_interpreter_limit_is_refused() {
    assert!(to_bytecode(&chain(2, 200)).is_ok());
    assert_eq!(
        to_bytecode(&chain(8, 200)),
        Err(Limit::Nesting),
        "{}",
        jobo_ir::bounds(&chain(8, 200)).unwrap().depth
    );
}
