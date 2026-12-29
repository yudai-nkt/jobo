//! Closures (Rule 7.13): an anonymous function must not refer to the
//! parameters and local variables of the code around it. Names inside
//! it resolve as everywhere else (Rule 7.17); only then is a reference
//! to a local declared outside it an error, one per anonymous function.
//! `self`, the enclosing activation's input source, is one too.
//!
//! Outside an anonymous function, `self` may be written only in a
//! behavior's body: only a behavior has an input source of its own
//! (ch. 11; Rule 7.19).

use jobo_syntax::Span;
use jobo_syntax::ast::{DeclKind, Expr, ExprKind};

use crate::diag::{DiagKind, Diagnostic};
use crate::names::Entity;
use crate::program::Program;
use crate::walk::{self, Node};

pub(crate) fn check(p: &Program, out: &mut Vec<Diagnostic>) {
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n
                && let ExprKind::AnonFn { body, .. } = &e.kind
                && let Some(at) = first_capture(p, e.span, body)
            {
                out.push(Diagnostic::new(at, DiagKind::Closure { function: e.span }));
            }
        });
        // A constant or a variable's initial value is not compile-time
        // with `self` in it, which evaluation reports (Rule 7.10).
        if matches!(
            d.kind,
            DeclKind::Behavior { .. } | DeclKind::Const { .. } | DeclKind::State { .. }
        ) {
            continue;
        }
        let anons = walk::anonymous_spans(d);
        walk::decl(d, &mut |n| {
            if let Node::Expr(Expr {
                kind: ExprKind::SelfValue,
                span,
            }) = n
                && walk::innermost(&anons, *span).is_none()
            {
                out.push(Diagnostic::new(*span, DiagKind::SelfOutsideBehavior));
            }
        });
    }
}

/// The first name in `body` of the anonymous function at `function`
/// that refers to what lies around it.
fn first_capture(p: &Program, function: Span, body: &jobo_syntax::ast::Block) -> Option<Span> {
    let inside = |s: Span| function.start <= s.start && s.end <= function.end;
    let mut found = None;
    walk::block(body, &mut |n| {
        if found.is_some() {
            return;
        }
        let Node::Expr(Expr { kind, span }) = n else {
            return;
        };
        match kind {
            ExprKind::SelfValue => found = Some(*span),
            ExprKind::Name(name) => {
                if let Entity::Local(l) = p.entity(name.span)
                    && !inside(p.res.locals[l.0 as usize].span)
                {
                    found = Some(name.span);
                }
            }
            _ => {}
        }
    });
    found
}
