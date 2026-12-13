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
use jobo_syntax::ast::{
    Block, Decl, DeclKind, Expr, ExprKind, Item, MatchItemKind, Outcome, Stmt, Subject,
};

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
        // The reaction to `full` reaching a deferring wait of the same
        // behavior.
        for (span, r) in full_reactions(d) {
            if r.defers && !cycles.contains(&span) {
                cycles.push(span);
            }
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
    let mut done: HashSet<(Value, bool)> = HashSet::new();
    for v in starts {
        let mut path = Vec::new();
        follow(p, v, None, &mut path, &mut done, &mut cycles);
    }
    for span in cycles {
        out.push(Diagnostic::new(span, DiagKind::FullCycle));
    }
}

/// Rule 5.13's `full` outcome, Rule 5.3's events and Rule 7.20's warning,
/// wait by wait. A `full` outcome with a guard does not count: when its
/// guard is false, nothing would leave the deferring wait.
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
        let full = branches
            .iter()
            .any(|b| b.guard.is_none() && b.outcomes.iter().any(|o| matches!(o, Outcome::Full)));
        if !full {
            out.push(Diagnostic::new(e.span, DiagKind::MissingFull));
        }
        if !outcomes().any(|o| matches!(o, Outcome::After(_))) {
            out.push(Diagnostic::new(e.span, DiagKind::DeferWithoutTimeout));
        }
    });
}

/// What one reaction does from a point of a behavior's code until it
/// waits or leaves: the targets of the `become`s it can reach, and
/// whether it can reach a deferring wait.
#[derive(Default)]
struct Reach<'a> {
    becomes: Vec<&'a Expr>,
    defers: bool,
}

/// Where the code goes once a statement completes: the rest of a block,
/// or back to the start of a loop's body (`exits` if the loop can also
/// end there, for `while` and `for`).
enum Frame<'a> {
    Seq(&'a [Item]),
    Loop { body: &'a Block, exits: bool },
}

/// Runs `items`; whether control can fall off their end.
fn run_items<'a>(items: &'a [Item], r: &mut Reach<'a>) -> bool {
    items.iter().all(|it| run_stmt(&it.stmt, r))
}

fn run_stmt<'a>(s: &'a Stmt, r: &mut Reach<'a>) -> bool {
    match s {
        Stmt::Become { target, .. } => {
            r.becomes.push(target);
            false
        }
        Stmt::Return(..) => false,
        Stmt::Expr(e)
        | Stmt::Let { value: e, .. }
        | Stmt::Assign { value: e, .. }
        | Stmt::Scoped { value: e, .. } => run_expr(e, r),
        _ => true,
    }
}

fn run_expr<'a>(e: &'a Expr, r: &mut Reach<'a>) -> bool {
    match &e.kind {
        // The reaction ends at a wait.
        ExprKind::Wait { deferring, .. } => {
            r.defers |= *deferring;
            false
        }
        ExprKind::Block(b) => run_items(&b.items, r),
        ExprKind::If {
            then, otherwise, ..
        } => {
            let a = run_items(&then.items, r);
            let b = match otherwise {
                Some(o) => run_expr(o, r),
                None => true,
            };
            a || b
        }
        ExprKind::Match { body, .. } => {
            let mut falls = false;
            let mut any = false;
            for item in &body.items {
                if let MatchItemKind::Branch(b) = &item.kind {
                    any = true;
                    falls |= run_stmt(&b.body, r);
                }
            }
            falls || !any
        }
        // Back at its start, a loop's body runs as it did: a `loop` is
        // left only by `become` or `return`.
        ExprKind::Loop(b) => {
            run_items(&b.items, r);
            false
        }
        ExprKind::While { body, .. } | ExprKind::For { body, .. } => {
            run_items(&body.items, r);
            true
        }
        _ => true,
    }
}

/// Goes on from the frames, innermost last, as code that completed a
/// statement does.
fn run_cont<'a>(cont: &[Frame<'a>], r: &mut Reach<'a>) {
    for frame in cont.iter().rev() {
        match frame {
            Frame::Seq(items) => {
                if !run_items(items, r) {
                    return;
                }
            }
            Frame::Loop { body, exits } => {
                run_items(&body.items, r);
                if !exits {
                    return;
                }
            }
        }
    }
}

/// Each `full` outcome of a deferring wait in `d`, with the span of its
/// branch and what its reaction can reach: the branch, then, if the
/// branch completes, the code after the wait.
fn full_reactions(d: &Decl) -> Vec<(Span, Reach<'_>)> {
    let mut found = Vec::new();
    if let DeclKind::Behavior { body, .. } = &d.kind {
        visit_items(&body.items, &mut Vec::new(), &mut found);
    }
    found
}

fn visit_items<'a>(
    items: &'a [Item],
    cont: &mut Vec<Frame<'a>>,
    found: &mut Vec<(Span, Reach<'a>)>,
) {
    for (k, it) in items.iter().enumerate() {
        cont.push(Frame::Seq(&items[k + 1..]));
        visit_stmt(&it.stmt, cont, found);
        cont.pop();
    }
}

fn visit_stmt<'a>(s: &'a Stmt, cont: &mut Vec<Frame<'a>>, found: &mut Vec<(Span, Reach<'a>)>) {
    match s {
        Stmt::Expr(e)
        | Stmt::Let { value: e, .. }
        | Stmt::Assign { value: e, .. }
        | Stmt::Scoped { value: e, .. } => visit_expr(e, cont, found),
        _ => {}
    }
}

fn visit_expr<'a>(e: &'a Expr, cont: &mut Vec<Frame<'a>>, found: &mut Vec<(Span, Reach<'a>)>) {
    match &e.kind {
        ExprKind::Wait {
            deferring,
            branches,
        } => {
            for br in branches {
                if *deferring && br.outcomes.iter().any(|o| matches!(o, Outcome::Full)) {
                    let mut r = Reach::default();
                    if run_stmt(&br.body, &mut r) {
                        run_cont(cont, &mut r);
                    }
                    found.push((stmt_span(&br.body), r));
                }
                visit_stmt(&br.body, cont, found);
            }
        }
        ExprKind::Block(b) => visit_items(&b.items, cont, found),
        ExprKind::If {
            then, otherwise, ..
        } => {
            visit_items(&then.items, cont, found);
            if let Some(o) = otherwise {
                visit_expr(o, cont, found);
            }
        }
        ExprKind::Match { body, .. } => {
            for item in &body.items {
                if let MatchItemKind::Branch(b) = &item.kind {
                    visit_stmt(&b.body, cont, found);
                }
            }
        }
        ExprKind::Loop(b) => {
            cont.push(Frame::Loop {
                body: b,
                exits: false,
            });
            visit_items(&b.items, cont, found);
            cont.pop();
        }
        ExprKind::While { body, .. } | ExprKind::For { body, .. } => {
            cont.push(Frame::Loop { body, exits: true });
            visit_items(&body.items, cont, found);
            cont.pop();
        }
        _ => {}
    }
}

/// The `become` targets a behavior's code reaches from its start before
/// its first wait: part of the reaction that started it.
fn start_becomes(d: &Decl) -> Vec<&Expr> {
    let mut r = Reach::default();
    if let DeclKind::Behavior { body, .. } = &d.kind {
        run_items(&body.items, &mut r);
    }
    r.becomes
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
/// `entered` is the span of the `full` outcome whose reaction started
/// `v`: then `v`'s own `become`s before its first wait are part of that
/// reaction too.
fn follow(
    p: &Program,
    v: Value,
    entered: Option<Span>,
    path: &mut Vec<Value>,
    done: &mut HashSet<(Value, bool)>,
    cycles: &mut Vec<Span>,
) {
    let key = (v.clone(), entered.is_some());
    if done.contains(&key) {
        return;
    }
    let Some(d) = p.checked(v.decl.0 as usize) else {
        return;
    };
    path.push(v.clone());
    let mut edges: Vec<(Span, &Expr)> = Vec::new();
    for (span, r) in full_reactions(d) {
        edges.extend(r.becomes.into_iter().map(|t| (span, t)));
    }
    if let Some(span) = entered {
        edges.extend(start_becomes(d).into_iter().map(|t| (span, t)));
    }
    for (span, target) in edges {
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
        follow(p, next, Some(span), path, done, cycles);
    }
    path.pop();
    done.insert(key);
}
