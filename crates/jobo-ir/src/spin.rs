//! Loops that can go round with no time passing (Rule 5.17, #101): per
//! construction of a behavior, a cycle of its blocks that waits only for
//! timeouts that can all be zero.
//!
//! The check is path-based: every branch of an `if` or `match`, and
//! every guarded timeout, is a possible path. A duration counts as zero
//! unless it is known from constants and the construction's arguments.
//! Every loop already passes a wait on each iteration (Rule 5.17), so a
//! cycle of these edges goes through a timeout that can be zero.

use crate::Program;
use crate::bounds::{children, constructions, duration_of, known_of, stmt_expr};
use crate::cfg::{Behavior, Outcome, Stmt, Subject, Term};
use crate::expr::{Expr, ExprKind, Pattern};

/// Where a behavior whose loop can spin is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Spin {
    /// At a construction site, with the arguments given there.
    Site(u32),
    /// In a constant's value.
    Constant,
}

/// Each place that makes a behavior whose loop can go round with no
/// time passing, sorted, each once. A behavior never made is not
/// reported: it never runs.
pub fn spinning(p: &Program) -> Vec<Spin> {
    let mut out = Vec::new();
    for (site, id, args) in constructions(p) {
        let Some(b) = p.behaviors.get(id as usize) else {
            continue;
        };
        if spins(b, &args) {
            out.push(site.map_or(Spin::Constant, Spin::Site));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Whether `b`, given `args`, has a cycle through statements and
/// timeouts that can be zero, among the blocks its entry reaches.
fn spins(b: &Behavior, args: &[Option<i64>]) -> bool {
    let n = b.blocks.len();
    let env = known_locals(b, args);
    // The edges that take no time, and every edge, for reachability.
    let mut instant: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut any: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, block) in b.blocks.iter().enumerate() {
        let mut add = |to: u32, now: bool| {
            if (to as usize) < n {
                any[i].push(to as usize);
                if now {
                    instant[i].push(to as usize);
                }
            }
        };
        match &block.term {
            Term::Goto(t) => add(*t, true),
            Term::If(_, t, o) => {
                add(*t, true);
                add(*o, true);
            }
            Term::Match(_, arms) => arms.iter().for_each(|a| add(a.2, true)),
            Term::Wait {
                outcomes, timeout, ..
            } => {
                outcomes.iter().for_each(|a| add(a.block, false));
                if let Some(t) = timeout {
                    let zero = duration_of(&t.duration, &env).is_none_or(|d| d <= 0);
                    add(t.block, zero);
                }
            }
            Term::Finish | Term::Become { .. } | Term::Bootloader | Term::Reset => {}
        }
    }
    let mut reached = vec![false; n];
    let mut stack: Vec<usize> = vec![b.entry as usize];
    while let Some(u) = stack.pop() {
        if u < n && !reached[u] {
            reached[u] = true;
            stack.extend(&any[u]);
        }
    }
    // Kahn's algorithm on the reached blocks' instant edges: a block
    // left over lies on a cycle or leads only to one.
    let mut indegree = vec![0usize; n];
    for u in (0..n).filter(|&u| reached[u]) {
        for &v in &instant[u] {
            indegree[v] += 1;
        }
    }
    let mut ready: Vec<usize> = (0..n).filter(|&u| reached[u] && indegree[u] == 0).collect();
    let mut removed = 0;
    while let Some(u) = ready.pop() {
        removed += 1;
        for &v in &instant[u] {
            indegree[v] -= 1;
            if indegree[v] == 0 {
                ready.push(v);
            }
        }
    }
    removed < reached.iter().filter(|r| **r).count()
}

/// The locals of `b` known at compile time, given `args`: each parameter
/// as given, and each other local whose every write is a `let` or an
/// assignment, as a statement of a block, of one value known from the
/// others. A local bound by a pattern or a `for`, or written inside an
/// expression, is unknown.
fn known_locals(b: &Behavior, args: &[Option<i64>]) -> Vec<Option<i64>> {
    let params = b.params as usize;
    let n = b.local_types.len().max(params);
    let mut env = args.to_vec();
    env.resize(params, None);
    env.resize(n, None);
    let mut writes: Vec<Vec<&Expr>> = vec![Vec::new(); n];
    let mut other = vec![false; n];
    let mut exprs: Vec<&Expr> = Vec::new();
    for block in &b.blocks {
        for s in &block.stmts {
            if let Stmt::Let(slot, e) | Stmt::Assign(slot, e) = s
                && let Some(w) = writes.get_mut(*slot as usize)
            {
                w.push(e);
            }
            exprs.extend(stmt_expr(s));
        }
        match &block.term {
            Term::If(c, _, _) => exprs.push(c),
            Term::Become { target, .. } => exprs.push(target),
            Term::Match(head, arms) => {
                exprs.push(head);
                for (pat, guard, _) in arms {
                    bound(pat, &mut other);
                    exprs.extend(guard.as_ref());
                }
            }
            Term::Wait {
                outcomes, timeout, ..
            } => {
                for arm in outcomes {
                    if let Outcome::Press(s) | Outcome::Release(s) = &arm.outcome
                        && let Subject::Other(Some(p))
                        | Subject::Deferred(Some(p))
                        | Subject::Source(p) = s
                    {
                        bound(p, &mut other);
                    }
                    exprs.extend(arm.guard.as_ref());
                }
                if let Some(t) = timeout {
                    exprs.push(&t.duration);
                    exprs.extend(t.guard.as_ref());
                }
            }
            Term::Goto(_) | Term::Finish | Term::Bootloader | Term::Reset => {}
        }
    }
    while let Some(e) = exprs.pop() {
        match &e.kind {
            ExprKind::Block(stmts, _) => {
                for s in stmts {
                    if let Stmt::Let(slot, _) | Stmt::Assign(slot, _) = s {
                        mark(*slot, &mut other);
                    }
                }
            }
            ExprKind::For { var, .. } => mark(*var, &mut other),
            ExprKind::Match(_, arms) => arms.iter().for_each(|a| bound(&a.pattern, &mut other)),
            _ => {}
        }
        children(e, &mut exprs);
    }
    // A value can follow from another local's, so until nothing changes.
    let mut changed = true;
    while changed {
        changed = false;
        for slot in params..n {
            if env[slot].is_some() || other[slot] || writes[slot].is_empty() {
                continue;
            }
            let first = known_of(writes[slot][0], &env);
            if first.is_some() && writes[slot].iter().all(|w| known_of(w, &env) == first) {
                env[slot] = first;
                changed = true;
            }
        }
    }
    env
}

fn mark(slot: u32, other: &mut [bool]) {
    if let Some(x) = other.get_mut(slot as usize) {
        *x = true;
    }
}

/// Marks the slots `p` binds.
fn bound(p: &Pattern, other: &mut [bool]) {
    match p {
        Pattern::Bind(slot) => mark(*slot, other),
        Pattern::Variant(_, _, ps) | Pattern::Record(_, ps) | Pattern::Or(ps) => {
            ps.iter().for_each(|q| bound(q, other));
        }
        Pattern::Some(q) | Pattern::SourceOfKey(q) => bound(q, other),
        Pattern::Wild | Pattern::Value(..) | Pattern::None | Pattern::SourceKey(_) => {}
    }
}
