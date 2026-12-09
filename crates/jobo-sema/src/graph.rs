//! The graph of references between the module's declarations: which
//! declarations each one's body names. The passes after typing visit
//! declarations in its post-order (what a declaration refers to first),
//! without recursion, however long a chain of references is.

use jobo_syntax::ast::TopItem;

use crate::names::Entity;
use crate::program::Program;

/// Per top-level item, the items its declaration refers to, each once,
/// in source order.
pub(crate) fn references(p: &Program) -> Vec<Vec<u32>> {
    let mut named: Vec<(u32, u32)> = p
        .res
        .entities
        .iter()
        .filter_map(|(span, e)| match e {
            Entity::Const(d)
            | Entity::Fn(d)
            | Entity::Behavior(d)
            | Entity::Keymap(d)
            | Entity::Base(d) => Some((span.start, d.0)),
            _ => None,
        })
        .collect();
    named.sort_unstable();
    p.module
        .items
        .iter()
        .map(|item| {
            let TopItem::Decl(d) = item else {
                return Vec::new();
            };
            let from = named.partition_point(|&(at, _)| at < d.span.start);
            let to = named.partition_point(|&(at, _)| at < d.span.end);
            let mut refs: Vec<u32> = Vec::new();
            for &(_, target) in &named[from..to] {
                if !refs.contains(&target) {
                    refs.push(target);
                }
            }
            refs
        })
        .collect()
}

/// Every node, each after the nodes it refers to; within a cycle, in
/// the order the walk meets them. Iterative, so a long chain does not
/// grow the stack.
pub(crate) fn post_order(edges: &[Vec<u32>]) -> Vec<u32> {
    let n = edges.len();
    let mut state = vec![0u8; n]; // 0 new, 1 on the stack, 2 done
    let mut order = Vec::with_capacity(n);
    let mut stack: Vec<(u32, usize)> = Vec::new();
    for root in 0..n as u32 {
        if state[root as usize] != 0 {
            continue;
        }
        state[root as usize] = 1;
        stack.push((root, 0));
        while let Some(&mut (v, ref mut next)) = stack.last_mut() {
            if let Some(&w) = edges[v as usize].get(*next) {
                *next += 1;
                if state[w as usize] == 0 {
                    state[w as usize] = 1;
                    stack.push((w, 0));
                }
            } else {
                state[v as usize] = 2;
                order.push(v);
                stack.pop();
            }
        }
    }
    order
}
