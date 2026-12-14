//! Loops and calls (Rules 7.16, 5.17): every loop waits on every
//! iteration or is bounded at compile time (range bounds are checked by
//! the evaluator), no function calls itself, a behavior calls no
//! behavior, and a loop not bounded at compile time carries no claim
//! from one iteration into the next.

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use crate::diag::{DiagKind, Diagnostic};
use crate::graph;
use crate::names::{Entity, LocalId};
use crate::program::Program;
use crate::types::Ty;
use crate::walk::{self, Node};

pub(crate) fn check(p: &Program, out: &mut Vec<Diagnostic>) {
    let refs = graph::references(p);
    // Calls among functions (Rule 7.16), and among keymap declarations
    // (Rule 10.12).
    let is_fn = |i: u32| {
        p.checked(i as usize)
            .is_some_and(|d| matches!(d.kind, DeclKind::Fn { .. } | DeclKind::Keymap { .. }))
    };
    let fn_edges: Vec<Vec<u32>> = refs
        .iter()
        .enumerate()
        .map(|(i, ts)| {
            if !is_fn(i as u32) {
                return Vec::new();
            }
            ts.iter().copied().filter(|&t| is_fn(t)).collect()
        })
        .collect();
    for (i, cyclic) in graph::on_cycles(&fn_edges).into_iter().enumerate() {
        if let (true, Some(d)) = (cyclic, p.checked(i))
            && let DeclKind::Fn { name, .. } | DeclKind::Keymap { name, .. } = &d.kind
        {
            out.push(Diagnostic::new(name.span, DiagKind::CallCycle));
        }
    }
    let mut claims = Claims {
        p,
        leaves_open: HashMap::new(),
        values_open: false,
    };
    let order = graph::post_order(&refs);
    // Every function first, callees before callers, so that a call
    // through a value knows them all.
    for &i in &order {
        if let Some(d) = p.checked(i as usize)
            && let DeclKind::Fn { body, .. } = &d.kind
        {
            let open = claims
                .block(Some(Vec::new()), body)
                .is_some_and(|o| !o.is_empty());
            claims.leaves_open.insert(i, open);
        }
    }
    claims.values_open = values_leave_open(p, &claims);
    for &i in &order {
        let Some(d) = p.checked(i as usize) else {
            continue;
        };
        loops(p, d, &claims, out);
        behavior_calls(p, d, out);
        after_ending(d, out);
    }
}

/// Whether a function used as a value can leave a claim begun: a named
/// one that does, or an anonymous one that does. A call through a value
/// is taken to leave one when any can (Rule 5.17; a coarse and sound
/// answer, since the candidates of one call are not followed here).
fn values_leave_open(p: &Program, claims: &Claims) -> bool {
    let mut open = false;
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        let mut callees: Vec<Span> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(Expr {
                kind: ExprKind::Call { callee, .. },
                ..
            }) = n
            {
                callees.push(callee.span);
            }
        });
        walk::decl(d, &mut |n| {
            let Node::Expr(e) = n else { return };
            match &e.kind {
                ExprKind::Name(_) if !callees.contains(&e.span) => {
                    if let Entity::Fn(f) = p.entity(e.span)
                        && claims.leaves_open.get(&f.0).copied().unwrap_or(false)
                    {
                        open = true;
                    }
                }
                ExprKind::AnonFn { body, .. }
                    if claims
                        .block(Some(Vec::new()), body)
                        .is_some_and(|o| !o.is_empty()) =>
                {
                    open = true;
                }
                _ => {}
            }
        });
    }
    open
}

/// Every loop of `d`: it waits on every iteration (Rule 7.16), and, not
/// being bounded at compile time, carries no claim across iterations
/// (Rule 5.17).
fn loops(p: &Program, d: &Decl, claims: &Claims, out: &mut Vec<Diagnostic>) {
    walk::decl(d, &mut |n| {
        let Node::Expr(e) = n else { return };
        let (cond, body) = match &e.kind {
            ExprKind::Loop(b) => (None, b),
            ExprKind::While { cond, body } => (Some(cond.as_ref()), body),
            _ => return,
        };
        if !cond.is_some_and(|c| waits_expr(p, c)) && !waits_block(p, body) {
            out.push(Diagnostic::new(e.span, DiagKind::UnboundedLoop));
            return;
        }
        let mut state = Some(Vec::new());
        if let Some(c) = cond {
            state = claims.expr(state, c);
        }
        let mut seen: Vec<Span> = Vec::new();
        for open in claims.block(state, body).unwrap_or_default() {
            if !seen.contains(&open.span) {
                seen.push(open.span);
                out.push(Diagnostic::new(open.span, DiagKind::ClaimAcrossIterations));
            }
        }
    });
}

/// Whether every path through `b` waits, or leaves the code (`return`,
/// `become`, tapping a behavior, `bootloader(…)`, `reset()`): no path
/// through it comes back without an `await`.
pub(crate) fn waits_block(p: &Program, b: &Block) -> bool {
    b.items.iter().any(|it| waits_stmt(p, &it.stmt))
}

fn waits_stmt(p: &Program, s: &Stmt) -> bool {
    match s {
        Stmt::Let { value, .. } => waits_expr(p, value),
        Stmt::Assign { value, .. } | Stmt::Scoped { value, .. } => waits_expr(p, value),
        Stmt::Tap(e) => waits_expr(p, e),
        Stmt::Become { .. } | Stmt::Return(..) => true,
        Stmt::Claim(e) | Stmt::End(e) => waits_expr(p, e),
        Stmt::Expr(e) => p.typed.actions.contains(&e.span) || waits_expr(p, e),
        Stmt::Take(_) | Stmt::Elided(_) => false,
    }
}

fn waits_expr(p: &Program, e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Wait { .. } | ExprKind::Loop(_) => true,
        ExprKind::Block(b) => waits_block(p, b),
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => {
            waits_expr(p, cond)
                || (waits_block(p, then) && otherwise.as_ref().is_some_and(|o| waits_expr(p, o)))
        }
        ExprKind::Match { head, body } => {
            waits_expr(p, head)
                || (!body.items.is_empty()
                    && body.items.iter().all(|item| match &item.kind {
                        MatchItemKind::Branch(b) => waits_stmt(p, &b.body),
                        _ => false,
                    }))
        }
        ExprKind::While { cond, .. } => waits_expr(p, cond),
        ExprKind::For { start, end, .. } => {
            waits_expr(p, start) || end.as_ref().is_some_and(|x| waits_expr(p, x))
        }
        ExprKind::Binary { lhs, rhs, .. } => waits_expr(p, lhs) || waits_expr(p, rhs),
        ExprKind::Prefix { expr, .. } | ExprKind::Field { expr, .. } => waits_expr(p, expr),
        ExprKind::Call { args, .. } => args.iter().any(|a| waits_expr(p, &a.value)),
        ExprKind::Set(xs) => xs.iter().any(|x| waits_expr(p, x)),
        ExprKind::Record { fields, .. } => fields.iter().any(|(_, v)| waits_expr(p, v)),
        _ => false,
    }
}

/// Rule 5.17: a behavior is not called as a statement; it is continued
/// only by `become` or `tap`. Building a behavior value is no call.
fn behavior_calls(p: &Program, d: &Decl, out: &mut Vec<Diagnostic>) {
    // Blocks whose last item is a statement too.
    let mut unit: Vec<&Block> = Vec::new();
    let mut blocks: Vec<&Block> = Vec::new();
    if let DeclKind::Behavior { body, .. } = &d.kind {
        unit.push(body);
    }
    if let DeclKind::Fn { body, .. } = &d.kind {
        blocks.push(body);
    }
    walk::decl(d, &mut |n| {
        if let Node::Expr(e) = n {
            match &e.kind {
                ExprKind::Block(b) => blocks.push(b),
                // Without `else`, an `if` has no value: its block's last
                // item is a statement.
                ExprKind::If {
                    then,
                    otherwise: None,
                    ..
                } => unit.push(then),
                ExprKind::If { then, .. } => blocks.push(then),
                ExprKind::Loop(b)
                | ExprKind::While { body: b, .. }
                | ExprKind::For { body: b, .. } => unit.push(b),
                _ => {}
            }
        }
    });
    let mut stmt = |e: &Expr| statement(p, e, out);
    for b in blocks.iter().chain(&unit) {
        if let Some((_, init)) = b.items.split_last() {
            for it in init {
                if let Stmt::Expr(e) = &it.stmt {
                    stmt(e);
                }
            }
        }
    }
    for b in unit {
        if let Some(Stmt::Expr(e)) = b.items.last().map(|it| &it.stmt) {
            stmt(e);
        }
    }
}

/// Rule 5.17: no statement after `become` (or `become tap`) in its
/// block. Only the block that holds it: a statement after an `if`
/// whose branch ends the code is allowed.
fn after_ending(d: &Decl, out: &mut Vec<Diagnostic>) {
    for b in walk::blocks(d) {
        let ends = b
            .items
            .iter()
            .position(|it| matches!(it.stmt, Stmt::Become { .. }));
        if let Some(i) = ends
            && let Some(next) = b.items.get(i + 1)
        {
            out.push(Diagnostic::new(
                crate::effects::stmt_span(&next.stmt),
                DiagKind::AfterBecome,
            ));
        }
    }
}

/// `e` in a statement's place, its value unused.
fn statement(p: &Program, e: &Expr, out: &mut Vec<Diagnostic>) {
    fn last(b: &Block) -> Option<&Expr> {
        match b.items.last().map(|it| &it.stmt) {
            Some(Stmt::Expr(x)) => Some(x),
            _ => None,
        }
    }
    match &e.kind {
        ExprKind::Call { callee, .. } => {
            let behavior = match p.entity(callee.span) {
                Entity::Behavior(_) | Entity::Block(_) => true,
                Entity::Imported(m, i) => matches!(
                    p.table.imported[m as usize].decl(i).map(|d| &d.kind),
                    Some(DeclKind::Behavior { .. })
                ),
                _ => false,
            };
            if behavior {
                out.push(Diagnostic::new(e.span, DiagKind::BehaviorCall));
            }
        }
        ExprKind::If {
            then, otherwise, ..
        } => {
            if let Some(x) = last(then) {
                statement(p, x, out);
            }
            if let Some(o) = otherwise {
                statement(p, o, out);
            }
        }
        ExprKind::Block(b) => {
            if let Some(x) = last(b) {
                statement(p, x, out);
            }
        }
        ExprKind::Match { body, .. } => {
            for item in &body.items {
                if let MatchItemKind::Branch(b) = &item.kind
                    && let Stmt::Expr(x) = &b.body
                {
                    statement(p, x, out);
                }
            }
        }
        ExprKind::Wait { branches, .. } => {
            for b in branches {
                if let Stmt::Expr(x) = &b.body {
                    statement(p, x, out);
                }
            }
        }
        _ => {}
    }
}

/// What a claim names, to tell whether an `end` ends it (Rule 5.17: the
/// same compile-time value, or the same local variable not assigned in
/// between).
#[derive(Debug, Clone, Copy)]
enum Key<'a> {
    Local(LocalId),
    Expr(&'a Expr),
    /// Nothing can end it here.
    Opaque,
}

#[derive(Debug, Clone, Copy)]
struct Open<'a> {
    key: Key<'a>,
    span: Span,
}

/// The claims begun and not ended on some path; `None` when no path
/// gets here (they all left the code).
type State<'a> = Option<Vec<Open<'a>>>;

struct Claims<'p> {
    p: &'p Program<'p>,
    /// Per function: whether some path through it leaves a claim begun.
    leaves_open: HashMap<u32, bool>,
    /// Whether a call through a value can leave a claim begun.
    values_open: bool,
}

fn join<'a>(a: State<'a>, b: State<'a>) -> State<'a> {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(mut a), Some(b)) => {
            for o in b {
                if !a.iter().any(|x| x.span == o.span) {
                    a.push(o);
                }
            }
            Some(a)
        }
    }
}

impl<'p> Claims<'p> {
    fn block<'a>(&self, mut state: State<'a>, b: &'a Block) -> State<'a> {
        for it in &b.items {
            state = self.stmt(state, &it.stmt);
        }
        state
    }

    fn stmt<'a>(&self, state: State<'a>, s: &'a Stmt) -> State<'a> {
        let p = self.p;
        let state = state?;
        match s {
            Stmt::Claim(e) => {
                let mut st = self.expr(Some(state), e)?;
                st.push(Open {
                    key: self.key(e),
                    span: e.span,
                });
                Some(st)
            }
            Stmt::End(e) => {
                let mut st = self.expr(Some(state), e)?;
                let key = self.key(e);
                if let Some(i) = st.iter().rposition(|o| self.same(o.key, key)) {
                    st.remove(i);
                }
                Some(st)
            }
            Stmt::Assign { place, value, .. } => {
                let mut st = self.expr(Some(state), value)?;
                if let ExprKind::Name(n) = &place.kind
                    && let Some(l) = p.local(n)
                {
                    for o in &mut st {
                        if matches!(o.key, Key::Local(m) if m == l) {
                            o.key = Key::Opaque;
                        }
                    }
                }
                Some(st)
            }
            Stmt::Let { value, .. } | Stmt::Scoped { value, .. } => self.expr(Some(state), value),
            Stmt::Become { .. } | Stmt::Return(..) => None,
            Stmt::Tap(e) => self.expr(Some(state), e),
            Stmt::Expr(e) => {
                if p.typed.actions.contains(&e.span) {
                    None
                } else {
                    self.expr(Some(state), e)
                }
            }
            Stmt::Take(_) | Stmt::Elided(_) => Some(state),
        }
    }

    fn expr<'a>(&self, state: State<'a>, e: &'a Expr) -> State<'a> {
        let p = self.p;
        state.as_ref()?;
        match &e.kind {
            ExprKind::Block(b) => self.block(state, b),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let st = self.expr(state, cond);
                let a = self.block(st.clone(), then);
                let b = match otherwise {
                    Some(o) => self.expr(st, o),
                    None => st,
                };
                join(a, b)
            }
            ExprKind::Match { head, body } => {
                let st = self.expr(state, head);
                let mut result = None;
                for item in &body.items {
                    result = join(
                        result,
                        match &item.kind {
                            MatchItemKind::Branch(b) => self.stmt(st.clone(), &b.body),
                            _ => st.clone(),
                        },
                    );
                }
                if body.items.is_empty() { st } else { result }
            }
            ExprKind::Wait { branches, .. } => {
                if branches.is_empty() {
                    return state;
                }
                let mut result = None;
                for b in branches {
                    result = join(result, self.stmt(state.clone(), &b.body));
                }
                result
            }
            // Never ends but by leaving the code.
            ExprKind::Loop(_) => None,
            // Its body is checked as a loop of its own.
            ExprKind::While { cond, .. } => self.expr(state, cond),
            // Bounded, so not a loop of its own for this check: what a
            // round of it leaves begun is the outer loop's.
            ExprKind::For {
                start, end, body, ..
            } => {
                let mut st = self.expr(state, start);
                if let Some(x) = end {
                    st = self.expr(st, x);
                }
                let round = self.block(st.clone(), body);
                join(st, round)
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                let st = self.expr(state, lhs);
                self.expr(st, rhs)
            }
            ExprKind::Prefix { expr, .. } | ExprKind::Field { expr, .. } => self.expr(state, expr),
            ExprKind::Call { callee, args } => {
                let mut st = state;
                for a in args {
                    st = self.expr(st, &a.value);
                }
                // A function that leaves a claim begun (Rule 6.5: it is
                // the caller's activation's).
                let through_value = matches!(p.ty_at(callee.span), Some(Ty::Fn(..)));
                let open = match p.entity(callee.span) {
                    Entity::Fn(d) => self.leaves_open.get(&d.0).copied().unwrap_or(false),
                    _ => through_value && self.values_open,
                };
                if open && let Some(v) = st.as_mut() {
                    v.push(Open {
                        key: Key::Opaque,
                        span: e.span,
                    });
                }
                st
            }
            ExprKind::Set(xs) => xs.iter().fold(state, |st, x| self.expr(st, x)),
            ExprKind::Record { fields, .. } => {
                fields.iter().fold(state, |st, (_, v)| self.expr(st, v))
            }
            _ => state,
        }
    }

    fn key<'a>(&self, e: &'a Expr) -> Key<'a> {
        if let ExprKind::Name(n) = &e.kind
            && let Some(l) = self.p.local(n)
        {
            return Key::Local(l);
        }
        Key::Expr(e)
    }

    fn same(&self, a: Key, b: Key) -> bool {
        match (a, b) {
            (Key::Local(x), Key::Local(y)) => x == y,
            (Key::Expr(x), Key::Expr(y)) => self.same_value(x, y),
            _ => false,
        }
    }

    /// Whether two expressions name the same compile-time value: the
    /// same constants, literals and operators.
    fn same_value(&self, a: &Expr, b: &Expr) -> bool {
        let p = self.p;
        let entity = |e: &Expr| match p.entity(e.span) {
            Entity::Local(_) | Entity::Error => None,
            other => Some(other),
        };
        match (&a.kind, &b.kind) {
            (ExprKind::Int(x), ExprKind::Int(y)) => x == y,
            (ExprKind::Duration(x), ExprKind::Duration(y)) => x == y,
            (ExprKind::Bool(x), ExprKind::Bool(y)) => x == y,
            (ExprKind::Name(_), ExprKind::Name(_)) => entity(a).is_some() && entity(a) == entity(b),
            (ExprKind::Field { expr: x, name: m }, ExprKind::Field { expr: y, name: n }) => {
                match (entity(a), entity(b)) {
                    (Some(s), Some(t)) => s == t,
                    _ => m.text == n.text && self.same_value(x, y),
                }
            }
            (
                ExprKind::Binary {
                    op: o1,
                    lhs: l1,
                    rhs: r1,
                },
                ExprKind::Binary {
                    op: o2,
                    lhs: l2,
                    rhs: r2,
                },
            ) => o1 == o2 && self.same_value(l1, l2) && self.same_value(r1, r2),
            (
                ExprKind::Call {
                    callee: c1,
                    args: a1,
                },
                ExprKind::Call {
                    callee: c2,
                    args: a2,
                },
            ) => {
                self.same_value(c1, c2)
                    && a1.len() == a2.len()
                    && a1.iter().zip(a2).all(|(x, y)| {
                        x.label.as_ref().map(|l| &l.text) == y.label.as_ref().map(|l| &l.text)
                            && self.same_value(&x.value, &y.value)
                    })
            }
            _ => false,
        }
    }
}
