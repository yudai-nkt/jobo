//! The lowering types every expression (plan 2a, Task 3).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::{check, keyboard};
use jobo_ir::{CoerceKind, ExprKind, Program, Type, validate};

fn lowered(rest: &str) -> (Program, jobo_ir::Symbols) {
    let src = format!(
        "{}{rest}\nkeymap keys {{ _ => A; }}\nmain = Firmware {{ hardware: Pad, keymap: keys }};\n",
        keyboard(1)
    );
    let a = check(&src);
    assert!(a.is_accepted(), "{:?}", a.lines(&src));
    (a.ir.unwrap(), a.symbols.unwrap())
}

fn function<'p>(p: &'p Program, s: &jobo_ir::Symbols, name: &str) -> &'p jobo_ir::Function {
    let i = s.functions.iter().position(|n| n == name).unwrap();
    &p.functions[i]
}

#[test]
fn equality_operands_share_a_type() {
    let (p, s) = lowered(
        "fn f(c: Output) -> Bool { c == Kb(Backspace); }\n\
         fn g(m: Modifier, s: Set<Modifier>) -> Bool { m in s; }",
    );
    assert_eq!(validate(&p), Ok(()));
    let ExprKind::Block(_, Some(tail)) = &function(&p, &s, "f").body.kind else {
        panic!("f's body is not a block with a value");
    };
    let ExprKind::Binary(_, l, r) = &tail.kind else {
        panic!("f's value is not a comparison");
    };
    assert_eq!(l.ty, r.ty);
    assert_eq!(p.types.get(l.ty), &Type::Output);
    assert!(
        matches!(&r.kind, ExprKind::Coerce(CoerceKind::OutputOf, _))
            || matches!(&r.kind, ExprKind::Const(_))
    );
}

#[test]
fn empty_set_and_none_are_typed_by_their_site() {
    let (p, s) = lowered(
        "fn h() -> Set<Modifier> { #{}; }\n\
         fn n() -> Option<HostKey> { None; }",
    );
    assert_eq!(validate(&p), Ok(()));
    let tail = |name| match &function(&p, &s, name).body.kind {
        ExprKind::Block(_, Some(t)) => t.ty,
        _ => panic!("{name}'s body is not a block with a value"),
    };
    let modifier = p.types.list().iter().position(|t| *t == Type::Modifier);
    let host_key = p.types.list().iter().position(|t| *t == Type::HostKey);
    assert_eq!(p.types.get(tail("h")), &Type::Set(modifier.unwrap() as u32));
    assert_eq!(
        p.types.get(tail("n")),
        &Type::Option(host_key.unwrap() as u32)
    );
}
