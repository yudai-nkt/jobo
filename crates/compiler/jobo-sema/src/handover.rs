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
//! within one chain (`Program::handovers`). A chain's first hand-over can
//! come from anywhere in a behavior's code, past a taken press too; the
//! successors it starts then hand over along the graph. So the bound is
//! the most of a first hand-over's tap and the most tap edges on a path
//! from its target.

use std::collections::{BTreeSet, HashMap};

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

/// Reports each cycle of hand-overs, at the sites on it. If there is
/// none, the most tap edges on one path and the most edges of any kind
/// on one path: the `become tap` hand-overs and all hand-overs of one
/// chain.
pub(crate) fn check(
    f: &mut Flow<'_>,
    sites: &[(Option<UnitId>, Span)],
    fallback: Span,
    out: &mut Vec<Diagnostic>,
) -> Option<(u32, u32)> {
    let p = f.p;
    let reach: Vec<Vec<(bool, &ir::Expr)>> = p.behaviors.iter().map(becomes).collect();
    let anywhere: Vec<Vec<(bool, &ir::Expr)>> = p.behaviors.iter().map(all_becomes).collect();
    let places: Vec<Places> = p.behaviors.iter().map(|b| places(p, b)).collect();
    let none = Places::new();
    let n = f.table.len();
    let mut edges: Vec<Vec<Edge>> = (0..n).map(|_| Vec::new()).collect();
    // Whether a structure taps one that hands over no further (an output
    // item held, `bootloader`, `reset`): a release made up all the same.
    let mut taps_out = vec![false; n];
    // Whether a structure hands over to one that hands over no further.
    let mut hands_out = vec![false; n];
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
            for to in resolve(
                f,
                places.get(id as usize).unwrap_or(&none),
                id,
                &children,
                target,
            ) {
                let decl = f.table.get(to as usize);
                if decl.is_some_and(|x| matches!(x.shape, ir::Shape::Decl { .. })) {
                    from.push(Edge { to, tap, site });
                } else {
                    taps_out[s] |= tap;
                    hands_out[s] = true;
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
    let best = longest(&edges, &taps_out, &|e| e.tap as u32);
    let mut most = best.iter().copied().max().unwrap_or(0);
    let chains = longest(&edges, &hands_out, &|_| 1);
    let mut chain = chains.iter().copied().max().unwrap_or(0);
    // A first hand-over from anywhere in a structure's code.
    for s in 0..n {
        let ir::Shape::Decl { id, children } = f.table[s].shape.clone() else {
            continue;
        };
        let Some(targets) = anywhere.get(id as usize) else {
            continue;
        };
        for &(tap, target) in targets {
            for to in resolve(
                f,
                places.get(id as usize).unwrap_or(&none),
                id,
                &children,
                target,
            ) {
                let after = best.get(to as usize).copied().unwrap_or(0);
                most = most.max(tap as u32 + after);
                let after = chains.get(to as usize).copied().unwrap_or(0);
                chain = chain.max(1 + after);
            }
        }
    }
    Some((most, chain))
}

/// Every `become` of `b`, wherever it is.
fn all_becomes(b: &ir::Behavior) -> Vec<(bool, &ir::Expr)> {
    b.blocks
        .iter()
        .filter_map(|block| match &block.term {
            ir::Term::Become { tap, target } => Some((*tap, target)),
            _ => None,
        })
        .collect()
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

/// Per local slot of a behavior, the first behavior position among its
/// structure's children of the parameter part the slot always holds, if
/// it always holds one: bound by `let`, or by a pattern matched against
/// a parameter or part of one. `None` for a slot written otherwise too.
type Places = HashMap<u32, Option<u32>>;

/// The places of `b`'s slots.
fn places(p: &ir::Program, b: &ir::Behavior) -> Places {
    let mut out = Places::new();
    // A place can follow from another slot's, so until nothing changes.
    loop {
        let before = out.clone();
        let mut exprs: Vec<&ir::Expr> = Vec::new();
        let mut binds: Vec<(&ir::Pattern, &ir::Expr)> = Vec::new();
        for block in &b.blocks {
            for st in &block.stmts {
                stmt_parts(st, &mut exprs);
            }
            match &block.term {
                ir::Term::If(c, _, _) => exprs.push(c),
                ir::Term::Become { target, .. } => exprs.push(target),
                ir::Term::Match(head, arms) => {
                    exprs.push(head);
                    for (pat, guard, _) in arms {
                        binds.push((pat, head));
                        exprs.extend(guard.iter());
                    }
                }
                ir::Term::Wait {
                    outcomes, timeout, ..
                } => {
                    exprs.extend(outcomes.iter().filter_map(|a| a.guard.as_ref()));
                    if let Some(t) = timeout {
                        exprs.push(&t.duration);
                        exprs.extend(t.guard.iter());
                    }
                }
                _ => {}
            }
        }
        // Every write of a slot: `let`, assignment, and pattern bindings,
        // in blocks and inside expressions.
        let mut writes: Vec<(u32, Option<u32>)> = Vec::new();
        for st in b.blocks.iter().flat_map(|bl| &bl.stmts) {
            if let ir::Stmt::Let(slot, e) | ir::Stmt::Assign(slot, e) = st {
                writes.push((*slot, place(p, b, &out, e)));
            }
        }
        while let Some(e) = exprs.pop() {
            match &e.kind {
                ir::ExprKind::Block(stmts, _) => {
                    for st in stmts {
                        if let ir::Stmt::Let(slot, x) | ir::Stmt::Assign(slot, x) = st {
                            writes.push((*slot, place(p, b, &out, x)));
                        }
                    }
                }
                ir::ExprKind::Match(head, arms) => {
                    for arm in arms {
                        binds.push((&arm.pattern, head));
                    }
                }
                ir::ExprKind::For { var, .. } | ir::ExprKind::ForIn { var, .. } => {
                    writes.push((*var, None))
                }
                _ => {}
            }
            expr_parts(e, &mut exprs);
        }
        for (pat, head) in binds {
            bind(p, pat, head.ty, place(p, b, &out, head), &mut writes);
        }
        let mut next = Places::new();
        for (slot, at) in writes {
            match next.get(&slot) {
                Some(seen) if *seen != at => {
                    next.insert(slot, None);
                }
                Some(_) => {}
                None => {
                    next.insert(slot, at);
                }
            }
        }
        out = next;
        if out == before {
            return out;
        }
    }
}

/// The writes of the slots `pat` binds, matched against a value of type
/// `t` whose first behavior position is `at` (if it is a parameter part).
fn bind(
    p: &ir::Program,
    pat: &ir::Pattern,
    t: ir::TypeId,
    at: Option<u32>,
    out: &mut Vec<(u32, Option<u32>)>,
) {
    let fields_at = |fields: &[ir::TypeId], i: usize| {
        at.map(|a| a + fields[..i].iter().map(|f| positions(p, *f)).sum::<u32>())
    };
    match (pat, p.types.get(t)) {
        (ir::Pattern::Bind(slot), _) => out.push((*slot, at)),
        (ir::Pattern::Some(q), ir::Type::Option(x)) => bind(p, q, *x, at, out),
        (ir::Pattern::Record(_, subs), ir::Type::Record { fields, .. }) => {
            for (i, (q, f)) in subs.iter().zip(fields).enumerate() {
                bind(p, q, *f, fields_at(fields, i), out);
            }
        }
        (ir::Pattern::Variant(_, v, subs), ir::Type::Enum { variants, .. }) => {
            let fields = variants.get(*v as usize).map_or(&[][..], |x| &x[..]);
            for (i, (q, f)) in subs.iter().zip(fields).enumerate() {
                bind(p, q, *f, fields_at(fields, i), out);
            }
        }
        (ir::Pattern::Or(subs), _) => {
            for q in subs {
                bind(p, q, t, at, out);
            }
        }
        _ => {
            // Bindings this does not follow hold no known place.
            let mut slots = Vec::new();
            pattern_slots(pat, &mut slots);
            out.extend(slots.into_iter().map(|s| (s, None)));
        }
    }
}

fn pattern_slots(pat: &ir::Pattern, out: &mut Vec<u32>) {
    match pat {
        ir::Pattern::Bind(s) => out.push(*s),
        ir::Pattern::Variant(_, _, qs) | ir::Pattern::Record(_, qs) | ir::Pattern::Or(qs) => {
            for q in qs {
                pattern_slots(q, out);
            }
        }
        ir::Pattern::Some(q) | ir::Pattern::SourceOfKey(q) => pattern_slots(q, out),
        _ => {}
    }
}

fn stmt_parts<'e>(s: &'e ir::Stmt, out: &mut Vec<&'e ir::Expr>) {
    match s {
        ir::Stmt::Let(_, e)
        | ir::Stmt::Assign(_, e)
        | ir::Stmt::Claim(e)
        | ir::Stmt::End(e)
        | ir::Stmt::Tap(e)
        | ir::Stmt::Write(_, e)
        | ir::Stmt::Scoped(_, e)
        | ir::Stmt::ScopedAdd(_, e)
        | ir::Stmt::Eval(e) => out.push(e),
        ir::Stmt::Take => {}
    }
}

/// Pushes the subexpressions of `e`.
fn expr_parts<'e>(e: &'e ir::Expr, out: &mut Vec<&'e ir::Expr>) {
    use ir::ExprKind as K;
    match &e.kind {
        K::Call { args, .. }
        | K::Record(_, args)
        | K::Variant(_, _, args)
        | K::Set(args)
        | K::Behavior { args, .. } => out.extend(args),
        K::CallValue { callee, args } => {
            out.push(callee);
            out.extend(args);
        }
        K::Unary(_, x) | K::Field(x, _) | K::Coerce(_, x) | K::Return(x) => out.push(x),
        K::Binary(_, l, r) | K::While(l, r) => out.extend([&**l, &**r]),
        K::If(c, t, o) => out.extend([&**c, &**t, &**o]),
        K::Match(head, arms) => {
            out.push(head);
            for a in arms {
                out.extend(a.guard.iter());
                out.push(&a.body);
            }
        }
        K::Block(stmts, tail) => {
            for st in stmts {
                stmt_parts(st, out);
            }
            out.extend(tail.as_deref());
        }
        K::For {
            start, end, body, ..
        } => out.extend([&**start, &**end, &**body]),
        K::ForIn { set, body, .. } => out.extend([&**set, &**body]),
        K::Intent { key, add, suppress } => out.extend([&**key, &**add, &**suppress]),
        K::Const(_) | K::Local(_) | K::Host(_) | K::SelfSource | K::State(_) | K::BaseValue(_) => {}
    }
}

/// The first behavior position, among the structure's children, of the
/// parameter part `e` is: a parameter, a slot that always holds one, or
/// a field of one.
fn place(p: &ir::Program, b: &ir::Behavior, places: &Places, e: &ir::Expr) -> Option<u32> {
    match &e.kind {
        ir::ExprKind::Local(j) if *j < b.params => Some(
            b.local_types
                .get(..*j as usize)?
                .iter()
                .map(|t| positions(p, *t))
                .sum(),
        ),
        ir::ExprKind::Local(j) => places.get(j).copied().flatten(),
        ir::ExprKind::Field(x, i) => {
            let base = place(p, b, places, x)?;
            let ir::Type::Record { fields, .. } = p.types.get(x.ty) else {
                return None;
            };
            let before: u32 = fields
                .get(..*i as usize)?
                .iter()
                .map(|f| positions(p, *f))
                .sum();
            Some(base + before)
        }
        _ => None,
    }
}

/// The structures `e`, in the code of behavior `id` run with `children`,
/// can be.
fn resolve(
    f: &mut Flow<'_>,
    places: &Places,
    id: u32,
    children: &[u32],
    e: &ir::Expr,
) -> BTreeSet<u32> {
    if let Some(exact) = exact(f, places, id, children, e) {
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

/// The structures `e` is, when they follow from `children`: a parameter
/// part (`place`), a construction whose behavior arguments follow, an
/// output item held as a behavior, or a constant.
fn exact(
    f: &mut Flow<'_>,
    places: &Places,
    id: u32,
    children: &[u32],
    e: &ir::Expr,
) -> Option<BTreeSet<u32>> {
    let p = f.p;
    match &e.kind {
        ir::ExprKind::Local(_) | ir::ExprKind::Field(..)
            if matches!(p.types.get(e.ty), ir::Type::Behavior) =>
        {
            let b = p.behaviors.get(id as usize)?;
            let at = place(p, b, places, e)?;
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
                let options = resolve(f, places, id, children, a);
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

/// Per structure, the most weight on a path from it in the acyclic
/// graph, each edge weighing `weight`, and a last hand-over to a
/// structure that hands over no further weighing 1 where `last` says.
fn longest(edges: &[Vec<Edge>], last: &[bool], weight: &dyn Fn(&Edge) -> u32) -> Vec<u32> {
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
                .map(|e| weight(e) + best[e.to as usize])
                .max()
                .unwrap_or(0)
                .max(last[u] as u32);
            work.pop();
        }
    }
    best
}
