//! Loops that can go round with no time passing (Rule 5.17, #101): per
//! construction of a behavior, a cycle of its blocks that waits only for
//! timeouts that can all be zero.
//!
//! The check is path-based: every branch of an `if` or `match`, and
//! every guarded timeout, is a possible path. A duration counts as zero
//! unless it is compile-time evaluable at the construction (Rule 7.10),
//! its arguments followed through the program ([`crate::known::uses`]).
//! Every loop already passes a wait on each iteration (Rule 5.17), so a
//! cycle of these edges goes through a timeout that can be zero.

use crate::Program;
use crate::cfg::{Behavior, Term};
use crate::known::{behavior_locals, evaluate, micros, uses};
use crate::value::Value;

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
    for (site, id, args) in uses(p).constructions {
        let Some(b) = p.behaviors.get(id as usize) else {
            continue;
        };
        if spins(p, b, &args) {
            out.push(site.map_or(Spin::Constant, Spin::Site));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Whether `b`, given `args`, has a cycle through statements and
/// timeouts that can be zero, among the blocks its entry reaches.
fn spins(p: &Program, b: &Behavior, args: &[Option<Value>]) -> bool {
    let n = b.blocks.len();
    let env = behavior_locals(p, b, args);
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
                    let zero = evaluate(p, &t.duration, &env)
                        .as_ref()
                        .and_then(micros)
                        .is_none_or(|d| d <= 0);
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
