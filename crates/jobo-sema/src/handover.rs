//! Rule 5.17: following `become` and `become tap` within one reaction
//! never leads back to the same behavior with arguments of the same
//! structure. The graph has a node per behavior structure that is a
//! declared behavior (plan 2c), and an edge to each structure its code
//! can hand over to: a `become` reachable from the behavior's start
//! without passing a `take`, since every other event is handed on in the
//! same reaction (Rule 5.10), but a taken press never is.
//!
//! A hand-over target is resolved through the structure where it can
//! be: a parameter is that position's child, a construction the
//! structure its resolved arguments make. Anything else is every
//! structure the flow analysis gives for it.
//!
//! Without a cycle, the graph bounds the releases `become tap` makes up
//! within one chain: the most tap edges on a path (`Program::handovers`).

use std::collections::BTreeSet;

use jobo_bytecode::NONE;
use jobo_ir as ir;
use jobo_syntax::Span;

use crate::diag::{DiagKind, Diagnostic};
use crate::structures::{Flow, HOLD, Node, Owner, positions};
use crate::units::UnitId;

/// A hand-over: the structure it goes to, whether it taps, and the site
/// that its `become` constructs, if it constructs one there.
struct Edge {
    to: u32,
    tap: bool,
    site: Option<u32>,
}

/// Reports each cycle of hand-overs, at the sites on it. The most tap
/// edges on one path, if there is no cycle.
pub(crate) fn check(
    f: &mut Flow<'_>,
    sites: &[(Option<UnitId>, Span)],
    fallback: Span,
    out: &mut Vec<Diagnostic>,
) -> Option<u32> {
    let p = f.p;
    let reach: Vec<Vec<(bool, &ir::Expr)>> = p.behaviors.iter().map(becomes).collect();
    let n = f.table.len();
    let mut edges: Vec<Vec<Edge>> = (0..n).map(|_| Vec::new()).collect();
    // Whether a structure taps one that hands over no further (an output
    // item held, `bootloader`, `reset`): a release made up all the same.
    let mut taps_out = vec![false; n];
    for (s, from) in edges.iter_mut().enumerate() {
        let ir::Shape::Decl { id, children } = f.table[s].shape.clone() else {
            continue;
        };
        let Some(targets) = reach.get(id as usize) else {
            continue;
        };
        for &(tap, target) in targets {
            let site = match &target.kind {
                ir::ExprKind::Behavior { site, .. } => Some(*site),
                _ => None,
            };
            for to in resolve(f, id, &children, target) {
                let decl = f.table.get(to as usize);
                if decl.is_some_and(|x| matches!(x.shape, ir::Shape::Decl { .. })) {
                    from.push(Edge { to, tap, site });
                } else {
                    taps_out[s] |= tap;
                }
            }
        }
    }
    let comp = components(&edges);
    // Per component on a cycle: whether one of its hand-overs names a
    // site of its own.
    let mut on_cycle: Vec<Option<bool>> = vec![None; n];
    let mut spans: Vec<Span> = Vec::new();
    for (u, es) in edges.iter().enumerate() {
        for e in es.iter().filter(|e| comp[u] == comp[e.to as usize]) {
            let named = on_cycle[comp[u]].get_or_insert(false);
            if let Some(site) = e.site {
                *named = true;
                let span = match sites.get(site as usize) {
                    Some((None, span)) => *span,
                    // A place in a library, which is trusted (Rule 9.1).
                    _ => fallback,
                };
                if !spans.contains(&span) {
                    spans.push(span);
                }
            }
        }
    }
    if on_cycle.contains(&Some(false)) && !spans.contains(&fallback) {
        spans.push(fallback);
    }
    if !spans.is_empty() {
        for span in spans {
            out.push(Diagnostic::new(span, DiagKind::BecomeCycle));
        }
        return None;
    }
    Some(longest_taps(&edges, &taps_out))
}

/// The `become`s of `b` reachable from its entry without passing a
/// `take`: whether each taps, and its target.
fn becomes(b: &ir::Behavior) -> Vec<(bool, &ir::Expr)> {
    let mut seen = vec![false; b.blocks.len()];
    let mut stack = vec![b.entry];
    let mut out = Vec::new();
    while let Some(j) = stack.pop() {
        let Some(block) = b.blocks.get(j as usize) else {
            continue;
        };
        if std::mem::replace(&mut seen[j as usize], true) {
            continue;
        }
        // A taken press is never handed on: what follows waits for a new
        // event.
        if block.stmts.iter().any(|s| matches!(s, ir::Stmt::Take)) {
            continue;
        }
        match &block.term {
            ir::Term::Goto(k) => stack.push(*k),
            ir::Term::If(_, t, o) => stack.extend([*t, *o]),
            ir::Term::Match(_, arms) => stack.extend(arms.iter().map(|a| a.2)),
            ir::Term::Wait {
                outcomes, timeout, ..
            } => {
                stack.extend(outcomes.iter().map(|a| a.block));
                stack.extend(timeout.iter().map(|t| t.block));
            }
            ir::Term::Become { tap, target } => out.push((*tap, target)),
            ir::Term::Finish | ir::Term::Bootloader | ir::Term::Reset => {}
        }
    }
    out
}

/// The structures `e`, in the code of behavior `id` run with `children`,
/// can be.
fn resolve(f: &mut Flow<'_>, id: u32, children: &[u32], e: &ir::Expr) -> BTreeSet<u32> {
    if let Some(exact) = exact(f, id, children, e) {
        return exact;
    }
    let mut out = BTreeSet::new();
    for node in f.expr(Owner::Behavior(id), e) {
        match node {
            Node::Site(x) => out.extend(f.made.get(&x).into_iter().flatten().copied()),
            Node::Leaf(l) => {
                out.insert(l);
            }
        }
    }
    out
}

/// The structures `e` is, when they follow from `children`: a
/// parameter, a construction whose behavior arguments follow, an output
/// item held as a behavior, or a constant.
fn exact(f: &mut Flow<'_>, id: u32, children: &[u32], e: &ir::Expr) -> Option<BTreeSet<u32>> {
    let p = f.p;
    match &e.kind {
        ir::ExprKind::Local(j) => {
            let b = p.behaviors.get(id as usize)?;
            let t = *b.local_types.get(*j as usize)?;
            if *j >= b.params || !matches!(p.types.get(t), ir::Type::Behavior) {
                return None;
            }
            let at: u32 = b.local_types[..*j as usize]
                .iter()
                .map(|t| positions(p, *t))
                .sum();
            let c = *children.get(at as usize)?;
            Some(if c == NONE {
                BTreeSet::new()
            } else {
                BTreeSet::from([c])
            })
        }
        ir::ExprKind::Behavior { id: to, args, .. } => {
            // Each combination of what the arguments can be.
            let mut combos: Vec<Vec<u32>> = vec![Vec::new()];
            for a in args {
                if positions(p, a.ty) == 0 {
                    continue;
                }
                if !matches!(p.types.get(a.ty), ir::Type::Behavior) {
                    return None;
                }
                let options = resolve(f, id, children, a);
                let mut next = Vec::new();
                for c in &combos {
                    for o in &options {
                        if next.len() >= crate::structures::MAX_LISTED as usize {
                            return None;
                        }
                        let mut x = c.clone();
                        x.push(*o);
                        next.push(x);
                    }
                }
                combos = next;
            }
            let mut out = BTreeSet::new();
            for children in combos {
                let shape = ir::Shape::Decl { id: *to, children };
                out.insert(*f.index.get(&shape)?);
            }
            Some(out)
        }
        ir::ExprKind::Coerce(ir::CoerceKind::BehaviorOf, _) => Some(BTreeSet::from([HOLD])),
        ir::ExprKind::Const(ir::Value::Behavior(b)) => {
            Some(BTreeSet::from([f.value_structure(b)?]))
        }
        _ => None,
    }
}

/// The strongly connected component of each node (Tarjan's algorithm,
/// without recursion: the graph can have `MAX_LISTED` nodes).
fn components(edges: &[Vec<Edge>]) -> Vec<usize> {
    let n = edges.len();
    let unvisited = usize::MAX;
    let mut index = vec![unvisited; n];
    let mut low = vec![0; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    let mut comp = vec![unvisited; n];
    let mut next = 0;
    let mut comps = 0;
    for root in 0..n {
        if index[root] != unvisited {
            continue;
        }
        // The nodes being visited, each with the next edge to follow.
        let mut work: Vec<(usize, usize)> = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&mut (u, ref mut i)) = work.last_mut() {
            if let Some(e) = edges[u].get(*i) {
                *i += 1;
                let v = e.to as usize;
                if index[v] == unvisited {
                    index[v] = next;
                    low[v] = next;
                    next += 1;
                    stack.push(v);
                    on_stack[v] = true;
                    work.push((v, 0));
                } else if on_stack[v] {
                    low[u] = low[u].min(index[v]);
                }
                continue;
            }
            work.pop();
            if let Some(&(parent, _)) = work.last() {
                low[parent] = low[parent].min(low[u]);
            }
            if low[u] == index[u] {
                while let Some(w) = stack.pop() {
                    on_stack[w] = false;
                    comp[w] = comps;
                    if w == u {
                        break;
                    }
                }
                comps += 1;
            }
        }
    }
    comp
}

/// The most tap edges on a path of the acyclic graph, a last tap of a
/// structure that hands over no further included.
fn longest_taps(edges: &[Vec<Edge>], taps_out: &[bool]) -> u32 {
    let n = edges.len();
    let unknown = u32::MAX;
    let mut best = vec![unknown; n];
    for root in 0..n {
        if best[root] != unknown {
            continue;
        }
        let mut work: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some(&mut (u, ref mut i)) = work.last_mut() {
            if let Some(e) = edges[u].get(*i) {
                *i += 1;
                if best[e.to as usize] == unknown {
                    work.push((e.to as usize, 0));
                }
                continue;
            }
            best[u] = edges[u]
                .iter()
                .map(|e| e.tap as u32 + best[e.to as usize])
                .max()
                .unwrap_or(0)
                .max(taps_out[u] as u32);
            work.pop();
        }
    }
    best.into_iter().max().unwrap_or(0)
}
