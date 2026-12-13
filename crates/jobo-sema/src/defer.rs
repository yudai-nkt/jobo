//! Deferring waits (Rules 5.3, 5.13, 7.20): each has a `full` outcome,
//! the reaction to `full` leaves deferring for good, and a deferring wait
//! without a timeout draws a warning.
//!
//! Following `full` from behavior to behavior is done by value (Rule
//! 5.13: "once the behaviors passed as arguments are known"): a behavior
//! value is a behavior declaration with the behavior values of its
//! arguments. A chain may meet a declaration again only with a strict
//! part of the value it met it with before, so `h(next: h(next: A))`
//! going to `h(next: A)` is no cycle, while `th2()` going to `th2()` is.

use std::collections::HashSet;

use jobo_syntax::Span;
use jobo_syntax::ast::{Block, Decl, DeclKind, Expr, ExprKind, Outcome, Stmt, Subject};

use crate::diag::{DiagKind, Diagnostic};
use crate::effects::arguments;
use crate::names::{DeclId, Entity};
use crate::program::Program;
use crate::walk::{self, Node};

/// A behavior value: a declaration and the behavior values of its
/// arguments, by parameter (`None` where unknown or not a behavior).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Value {
    decl: DeclId,
    args: Vec<Option<Value>>,
}

impl Value {
    /// Whether `self` is a strict part of `big`.
    fn within(&self, big: &Value) -> bool {
        big.args
            .iter()
            .flatten()
            .any(|a| a == self || self.within(a))
    }
}

pub(crate) fn check(p: &Program, out: &mut Vec<Diagnostic>) {
    let mut cycles: Vec<Span> = Vec::new();
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        waits(d, out);
        if let DeclKind::Behavior { body, .. } = &d.kind {
            reaching(body, false, &mut cycles);
        }
    }
    // Every behavior value the program writes, and every behavior with
    // its arguments unknown, is a start of a chain.
    let mut starts: Vec<Value> = Vec::new();
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        if let DeclKind::Behavior { params, .. } = &d.kind {
            starts.push(Value {
                decl: DeclId(i as u32),
                args: vec![None; params.len()],
            });
        }
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n
                && let Some(v) = value(p, e, None)
            {
                starts.push(v);
            }
        });
    }
    let mut done: HashSet<Value> = HashSet::new();
    for v in starts {
        let mut path = Vec::new();
        follow(p, v, &mut path, &mut done, &mut cycles);
    }
    for span in cycles {
        out.push(Diagnostic::new(span, DiagKind::FullCycle));
    }
}

/// Rule 5.13's `full` outcome, Rule 5.3's events and Rule 7.20's warning,
/// wait by wait.
fn waits(d: &Decl, out: &mut Vec<Diagnostic>) {
    walk::decl(d, &mut |n| {
        let Node::Expr(e) = n else { return };
        let ExprKind::Wait {
            deferring,
            branches,
        } = &e.kind
        else {
            return;
        };
        let outcomes = || branches.iter().flat_map(|b| &b.outcomes);
        if outcomes().any(|o| matches!(o, Outcome::Press(Subject::Deferred(_)))) {
            out.push(Diagnostic::new(e.span, DiagKind::DeferredPress));
        }
        if !deferring {
            return;
        }
        if !outcomes().any(|o| matches!(o, Outcome::Full)) {
            out.push(Diagnostic::new(e.span, DiagKind::MissingFull));
        }
        if !outcomes().any(|o| matches!(o, Outcome::After(_))) {
            out.push(Diagnostic::new(e.span, DiagKind::DeferWithoutTimeout));
        }
    });
}

/// Rule 5.13: the reaction to `full` does not reach a deferring wait of
/// the same behavior. `after` is whether the code that runs after this
/// block can reach one: what follows it, and the start of an enclosing
/// loop.
fn reaching(b: &Block, after: bool, cycles: &mut Vec<Span>) {
    for (k, item) in b.items.iter().enumerate() {
        let rest = after || b.items[k + 1..].iter().any(|it| stmt_defers(&it.stmt));
        stmt(&item.stmt, rest, cycles);
    }
}

fn stmt(s: &Stmt, after: bool, cycles: &mut Vec<Span>) {
    match s {
        Stmt::Expr(e) | Stmt::Let { value: e, .. } => expr(e, after, cycles),
        _ => {}
    }
}

fn expr(e: &Expr, after: bool, cycles: &mut Vec<Span>) {
    match &e.kind {
        ExprKind::Wait {
            deferring,
            branches,
        } => {
            for br in branches {
                let full = br.outcomes.iter().any(|o| matches!(o, Outcome::Full));
                if *deferring && full {
                    let again = stmt_defers(&br.body) || (after && !ends(&br.body));
                    if again && !cycles.contains(&stmt_span(&br.body)) {
                        cycles.push(stmt_span(&br.body));
                    }
                }
                stmt(&br.body, after, cycles);
            }
        }
        ExprKind::Loop(b) | ExprKind::While { body: b, .. } | ExprKind::For { body: b, .. } => {
            reaching(b, after || block_defers(b), cycles)
        }
        ExprKind::Block(b) => reaching(b, after, cycles),
        ExprKind::If {
            then, otherwise, ..
        } => {
            reaching(then, after, cycles);
            if let Some(o) = otherwise {
                expr(o, after, cycles);
            }
        }
        ExprKind::Match { body, .. } => {
            for item in &body.items {
                if let jobo_syntax::ast::MatchItemKind::Branch(b) = &item.kind {
                    stmt(&b.body, after, cycles);
                }
            }
        }
        _ => {}
    }
}

/// Whether every path through `s` leaves the code: `become` (with or
/// without `tap`) or `return`.
fn ends(s: &Stmt) -> bool {
    match s {
        Stmt::Become { .. } | Stmt::Return(..) => true,
        Stmt::Expr(e) => match &e.kind {
            ExprKind::Block(b) => b.items.iter().any(|it| ends(&it.stmt)),
            ExprKind::If {
                then,
                otherwise: Some(o),
                ..
            } => then.items.iter().any(|it| ends(&it.stmt)) && ends(&Stmt::Expr((**o).clone())),
            _ => false,
        },
        _ => false,
    }
}

fn stmt_defers(s: &Stmt) -> bool {
    let mut found = false;
    walk::stmt(s, &mut |n| {
        if let Node::Expr(e) = n
            && matches!(
                e.kind,
                ExprKind::Wait {
                    deferring: true,
                    ..
                }
            )
        {
            found = true;
        }
    });
    found
}

fn block_defers(b: &Block) -> bool {
    b.items.iter().any(|it| stmt_defers(&it.stmt))
}

fn stmt_span(s: &Stmt) -> Span {
    let mut span = None;
    walk::stmt(s, &mut |n| {
        if span.is_none()
            && let Node::Expr(e) = n
        {
            span = Some(e.span);
        }
    });
    span.unwrap_or_default()
}

/// The behavior value `e` is, if it is a call of a behavior of this
/// module; a parameter of `within`'s declaration is its argument there.
fn value(p: &Program, e: &Expr, within: Option<&Value>) -> Option<Value> {
    match &e.kind {
        ExprKind::Call { callee, args } => {
            let Entity::Behavior(d) = p.entity(callee.span) else {
                return None;
            };
            let DeclKind::Behavior { params, .. } = &p.checked(d.0 as usize)?.kind else {
                return None;
            };
            let args = arguments(params, args)
                .into_iter()
                .map(|a| a.and_then(|a| value(p, a, within)))
                .collect();
            Some(Value { decl: d, args })
        }
        ExprKind::Name(_) => {
            let v = within?;
            let DeclKind::Behavior { params, .. } = &p.checked(v.decl.0 as usize)?.kind else {
                return None;
            };
            let Entity::Local(l) = p.entity(e.span) else {
                return None;
            };
            let i = params.iter().position(|q| p.local(&q.name) == Some(l))?;
            v.args.get(i).cloned().flatten()
        }
        ExprKind::Annotated { expr, .. } => value(p, expr, within),
        _ => None,
    }
}

/// Follows `full` from `v` (Rule 5.13). `path` holds the values passed.
fn follow(
    p: &Program,
    v: Value,
    path: &mut Vec<Value>,
    done: &mut HashSet<Value>,
    cycles: &mut Vec<Span>,
) {
    if done.contains(&v) {
        return;
    }
    let Some(d) = p.checked(v.decl.0 as usize) else {
        return;
    };
    path.push(v.clone());
    for (span, target) in full_targets(d) {
        let Some(next) = value(p, target, Some(&v)) else {
            continue;
        };
        let back = path
            .iter()
            .any(|seen| seen.decl == next.decl && !next.within(seen));
        if back {
            if !cycles.contains(&span) {
                cycles.push(span);
            }
            continue;
        }
        follow(p, next, path, done, cycles);
    }
    path.pop();
    done.insert(v);
}

/// The targets of every `become` on a path from a `full` outcome of
/// `d`, with the outcome's span.
fn full_targets(d: &Decl) -> Vec<(Span, &Expr)> {
    let mut found = Vec::new();
    walk::decl(d, &mut |n| {
        let Node::Expr(e) = n else { return };
        let ExprKind::Wait {
            deferring: true,
            branches,
        } = &e.kind
        else {
            return;
        };
        for br in branches {
            if !br.outcomes.iter().any(|o| matches!(o, Outcome::Full)) {
                continue;
            }
            let span = stmt_span(&br.body);
            walk::stmt(&br.body, &mut |m| {
                if let Node::Stmt(Stmt::Become { target, .. }) = m {
                    found.push((span, target));
                }
            });
        }
    });
    found
}
