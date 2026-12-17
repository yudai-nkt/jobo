//! Sema's compile-time evaluator and the IR's agree (plan 5c, Task 3):
//! both compute operators with the shared `arith`, and this pins the
//! rest of each, walking the expressions, to the same results.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::{check, keyboard};

use jobo_ir::{Expr, ExprKind, Stmt, Value, evaluate};

/// Each case: a type and an expression, written as a function's body.
const CASES: &[(&str, &str)] = &[
    ("Int", "Int.MAX + 1"),
    ("Int", "Int.MIN - 1"),
    ("Int", "-(Int.MIN)"),
    ("Int", "46341 * 46341"),
    ("Duration", "Duration.MAX + 1ms"),
    ("Duration", "5ms - 10ms"),
    ("Duration", "3ms * 2"),
    ("Duration", "2 * 3ms - 1ms"),
    ("Int", "-7 / 2"),
    ("Int", "-7 % 2"),
    ("Int", "7 % -2"),
    ("Int", "size(#{A, B, A})"),
    ("Bool", "A in #{A, B}"),
    ("Bool", "C in #{A, B}"),
    ("Set<HostKey>", "#{B, A} | #{C, A}"),
    ("Set<HostKey>", "#{A, B} & #{B, C}"),
    ("Set<HostKey>", "#{A, B} - #{B}"),
    ("Bool", "3 > 2 && 2ms <= 1ms || !false"),
    ("Int", "if 3 > 2 { 1; } else { 2; }"),
    ("Int", "match Green { Red => 1; Green => 2; _ => 3; }"),
    (
        "Int",
        "match Paint(3) { Paint(n) if n > 2 => n * 10; _ => 0; }",
    ),
    ("Int", "{ let x = 4; x * 2; }"),
    ("Int", "{ var s = 0; for i in 0..4 { s := s + i; }; s; }"),
    ("Int", "twice(n: 21)"),
    ("KeyIntent", "LShift + A"),
    ("KeyIntent", "intent(A, suppress: #{LCtrl}) + LAlt"),
    ("KeyIntent", "intent(A, add: #{LCtrl}, suppress: #{LAlt})"),
];

/// The initializers of the behavior `probe`'s `let`s, in order.
fn lets(ir: &jobo_ir::Program) -> Vec<&Expr> {
    let b = ir.behaviors.last().expect("probe");
    b.blocks
        .iter()
        .flat_map(|blk| &blk.stmts)
        .filter_map(|s| match s {
            Stmt::Let(_, e) => Some(e),
            _ => None,
        })
        .collect()
}

#[test]
fn sema_and_the_ir_agree() {
    for (ty, body) in CASES {
        let mut src = keyboard(1);
        src.push_str(&format!(
            "type Color = Red | Green | Paint(Int);\n\
             fn twice(n: Int) -> Int {{ n * 2; }}\n\
             fn f() -> {ty} {{ {body}; }}\n\
             const X = f();\n\
             behavior probe() {{\n\
               let a = X;\n\
               let b = f();\n\
               match await {{ release(self) => (); }};\n\
             }}\n\
             keymap keys {{ K0 => probe(); }}\n\
             main = Firmware {{ hardware: Pad, keymap: keys }};\n"
        ));
        let a = check(&src);
        let errors: Vec<_> = a
            .lines(&src)
            .into_iter()
            .filter(|l| l.code != "constant_saturation" && l.code != "unused")
            .collect();
        assert!(errors.is_empty(), "{body}: {errors:?}");
        let ir = a.ir.as_ref().expect("lowered");
        let lets = lets(ir);
        assert_eq!(lets.len(), 2, "{body}");
        let ExprKind::Const(sema) = &lets[0].kind else {
            panic!("{body}: X is not a constant: {:?}", lets[0]);
        };
        let ours: Option<Value> = evaluate(ir, lets[1], &[]);
        assert_eq!(ours.as_ref(), Some(sema), "{body}");
    }
}
