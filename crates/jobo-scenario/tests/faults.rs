//! Ill-formed IR is a fault the interpreter reports, not a wrong value
//! or a panic (plan 6).

mod common;

use jobo_ir::{
    BinOp, Expr, Function, Program, Scenario, ScenarioInput, ScenarioLine, Stmt, UnOp, Value,
};
use jobo_scenario::{Fault, call, run_scenario};

/// The types of the programs below, by id.
const INT: u32 = 0;
const BOOL: u32 = 1;
const HOST_KEY: u32 = 2;
const MODS: u32 = 3;

/// An expression of type `ty`.
fn e(ty: u32, kind: jobo_ir::ExprKind) -> jobo_ir::Expr {
    jobo_ir::Expr { ty, kind }
}

/// An `Int` expression.
fn x(kind: jobo_ir::ExprKind) -> jobo_ir::Expr {
    e(INT, kind)
}

fn function(body: Expr) -> Function {
    Function {
        local_types: vec![],
        result: INT,
        params: 0,
        locals: 0,
        body,
    }
}

fn program(functions: Vec<Function>) -> Program {
    let mut types = jobo_ir::Types::default();
    types.intern(jobo_ir::Type::Int);
    types.intern(jobo_ir::Type::Bool);
    types.intern(jobo_ir::Type::HostKey);
    let modifier = types.intern(jobo_ir::Type::Modifier);
    types.intern(jobo_ir::Type::Set(modifier));
    Program {
        functions,
        keys: 1,
        types,
        ..Program::default()
    }
}

#[test]
fn an_operand_of_the_wrong_kind_is_a_fault() {
    let p = program(vec![function(x(jobo_ir::ExprKind::Unary(
        UnOp::Neg,
        Box::new(e(BOOL, jobo_ir::ExprKind::Const(Value::Bool(true)))),
    )))]);
    assert_eq!(call(&p, 0, Vec::new()), Err(Fault::Operand));
    let p = program(vec![function(x(jobo_ir::ExprKind::Binary(
        BinOp::Add,
        Box::new(x(jobo_ir::ExprKind::Const(Value::Int(1)))),
        Box::new(e(BOOL, jobo_ir::ExprKind::Const(Value::Bool(true)))),
    )))]);
    assert_eq!(call(&p, 0, Vec::new()), Err(Fault::Operand));
}

#[test]
fn an_ill_formed_program_is_a_fault() {
    let p = program(vec![function(x(jobo_ir::ExprKind::Local(9)))]);
    assert_eq!(call(&p, 0, Vec::new()), Err(Fault::Slot));
    let p = program(vec![function(x(jobo_ir::ExprKind::Call {
        func: 7,
        args: Vec::new(),
    }))]);
    assert_eq!(call(&p, 0, Vec::new()), Err(Fault::Callable));
    assert_eq!(call(&p, 3, Vec::new()), Err(Fault::Callable));
}

#[test]
fn reading_state_without_state_is_a_fault() {
    let p = program(vec![function(x(jobo_ir::ExprKind::State(0)))]);
    assert_eq!(call(&p, 0, Vec::new()), Err(Fault::NoState));
}

#[test]
fn a_keymap_that_gives_no_behavior_is_a_fault() {
    let p = Program {
        keymap: 0,
        ..program(vec![Function {
            local_types: vec![INT],
            result: INT,
            params: 1,
            locals: 1,
            body: x(jobo_ir::ExprKind::Const(Value::Int(1))),
        }])
    };
    let s = Scenario {
        lines: vec![ScenarioLine {
            at: 0,
            input: Some(ScenarioInput::Press(0)),
            expect: Vec::new(),
        }],
    };
    assert_eq!(run_scenario(&p, &s), Err(Fault::NotBehavior));
}

#[test]
fn a_well_formed_program_has_no_fault() {
    let src = common::program("keymap keys { K0 => A; _ => B; }", "");
    let ir = common::compile(&src);
    let s = Scenario {
        lines: vec![ScenarioLine {
            at: 0,
            input: Some(ScenarioInput::Press(0)),
            expect: Vec::new(),
        }],
    };
    assert!(run_scenario(&ir, &s).is_ok());
}

#[test]
fn a_claim_outside_a_reaction_is_a_fault() {
    // A keymap or an indicator's binding runs outside any reaction; the
    // effect checks never let an accepted program claim there.
    let p = program(vec![function(x(jobo_ir::ExprKind::Block(
        vec![Stmt::Claim(e(
            HOST_KEY,
            jobo_ir::ExprKind::Const(Value::HostKey(0)),
        ))],
        None,
    )))]);
    assert_eq!(call(&p, 0, Vec::new()), Err(Fault::NoReaction));
}

#[test]
fn a_scoped_add_without_a_reaction_is_a_fault() {
    let p = program(vec![function(x(jobo_ir::ExprKind::Block(
        vec![Stmt::ScopedAdd(
            0,
            e(MODS, jobo_ir::ExprKind::Const(Value::Set(Vec::new()))),
        )],
        None,
    )))]);
    assert_eq!(call(&p, 0, Vec::new()), Err(Fault::NoReaction));
}

/// A program whose structures pass the bytecode's limit: running it says
/// so, instead of encoding part of it (plan 3, Task 1).
#[test]
fn a_program_too_large_to_encode_is_a_fault() {
    let mut p = Program::default();
    let decl = jobo_ir::Structure {
        shape: jobo_ir::Shape::Decl {
            id: 0,
            children: vec![],
        },
        data: 0,
    };
    while p.structures.len() <= jobo_bytecode::MAX_STRUCTURES as usize {
        p.structures.push(decl.clone());
    }
    let s = Scenario::default();
    assert_eq!(
        run_scenario(&p, &s),
        Err(Fault::TooLarge(jobo_bytecode::Limit::Structures))
    );
}
