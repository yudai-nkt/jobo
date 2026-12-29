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
            | Entity::Block(d) => Some((span.start, d.0)),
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

/// The strongly connected components of the graph (R. Tarjan, "Depth-
/// first search and linear graph algorithms", SIAM J. Comput. 1(2),
/// 1972), iteratively. A node is on a cycle when its component has more
/// than one node, or it refers to itself.
pub(crate) fn components(edges: &[Vec<u32>]) -> Vec<Vec<u32>> {
    const NONE: u32 = u32::MAX;
    let n = edges.len();
    let mut index = vec![NONE; n];
    let mut low = vec![0u32; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut comps = Vec::new();
    let mut next = 0u32;
    let mut call: Vec<(u32, usize)> = Vec::new();
    for root in 0..n as u32 {
        if index[root as usize] != NONE {
            continue;
        }
        index[root as usize] = next;
        low[root as usize] = next;
        next += 1;
        stack.push(root);
        on_stack[root as usize] = true;
        call.push((root, 0));
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            if let Some(&w) = edges[v as usize].get(*i) {
                *i += 1;
                if index[w as usize] == NONE {
                    index[w as usize] = next;
                    low[w as usize] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w as usize] = true;
                    call.push((w, 0));
                } else if on_stack[w as usize] {
                    low[v as usize] = low[v as usize].min(index[w as usize]);
                }
                continue;
            }
            call.pop();
            if let Some(&(u, _)) = call.last() {
                low[u as usize] = low[u as usize].min(low[v as usize]);
            }
            if low[v as usize] == index[v as usize] {
                let mut comp = Vec::new();
                while let Some(w) = stack.pop() {
                    on_stack[w as usize] = false;
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                comps.push(comp);
            }
        }
    }
    comps
}

/// The nodes on a cycle of the graph.
pub(crate) fn on_cycles(edges: &[Vec<u32>]) -> Vec<bool> {
    let mut on = vec![false; edges.len()];
    for comp in components(edges) {
        if comp.len() > 1 || edges[comp[0] as usize].contains(&comp[0]) {
            for v in comp {
                on[v as usize] = true;
            }
        }
    }
    on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles() {
        // 0 -> 1 -> 2 -> 1, 3 -> 3, 4 -> 0
        let edges = vec![vec![1], vec![2], vec![1], vec![3], vec![0]];
        assert_eq!(on_cycles(&edges), [false, true, true, true, false]);
        assert_eq!(post_order(&edges), [2, 1, 0, 3, 4]);
    }

    #[test]
    fn a_long_chain_needs_no_deep_stack() {
        let n = 200_000;
        let edges: Vec<Vec<u32>> = (0..n)
            .map(|i| if i + 1 < n { vec![i + 1] } else { vec![] })
            .collect();
        assert!(on_cycles(&edges).iter().all(|c| !c));
        assert_eq!(post_order(&edges)[0], n - 1);
    }
}
