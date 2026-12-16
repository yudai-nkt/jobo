//! The burst: the most report changes one timestamp can commit (Rule
//! 7.23; milestone 4 plan 5a), which sizes the output backlog (Rule
//! 4.23).
//!
//! The input events of one timestamp are at most *E*, the input
//! boundary's per-scan budget, and the deferred events replayed at most
//! *N*, the deferral capacity. Each is offered to each of the *S*
//! activations, and each activation's timer can fire: *T* = (*E* + *N*)
//! · *S* + *S* reactions. A reaction commits at most *M* = (1 + 2*H*) ·
//! (*G* + *Q*) report changes: its own run, and for each of the *H*
//! hand-overs of a chain the successor's run (which may react to a
//! release that `become tap` makes up, Rule 5.10) and an ending that
//! releases what was held, *Q* claims at most.
//!
//! *G* is the most changes on one **run** of a behavior's code: from its
//! entry or a wait outcome's block, through statements and through
//! timeouts of any duration, since timers that catch up fire in the same
//! step (Rule 5.8), up to a wait's other outcomes, which need an event.
//! Each strongly connected component of blocks counts once: the first
//! iteration of a loop, which is all Rule 7.23 counts of one not bounded
//! at compile time.

use crate::Program;
use crate::bounds::{Analysis, made_with};
use crate::cfg::{Behavior, Term};

/// The burst of `p`, whose claims per activation are `claims`.
pub(crate) fn burst(p: &Program, claims: u32) -> u32 {
    let Some(g) = longest_run(p) else {
        return u32::MAX;
    };
    let s = u128::from(p.keys) + 2 * u128::from(p.encoders);
    let e = jobo_boundary::events_per_scan(p.keys, p.encoders, p.halves > 0) as u128;
    let n = u128::from(p.deferral_capacity);
    let h = u128::from(p.chain);
    let reactions = (e + n) * s + s;
    let each = (1 + 2 * h) * (u128::from(g) + u128::from(claims));
    u32::try_from(reactions.saturating_mul(each)).unwrap_or(u32::MAX)
}

/// The most report changes on one run of any behavior, with each set of
/// arguments it is made with; `None` if a `for` loop that commits them
/// has bounds the analysis cannot evaluate.
fn longest_run(p: &Program) -> Option<u32> {
    let mut a = Analysis::new(p, true);
    let made = made_with(p);
    let unknown = vec![Vec::new()];
    let mut most = 0u32;
    for (id, b) in p.behaviors.iter().enumerate() {
        let edges = run_edges(b);
        let starts = run_starts(b);
        for given in made.get(&(id as u32)).unwrap_or(&unknown) {
            let weight = a.block_counts(b, given).ok()?;
            most = most.max(longest(&edges, &weight, &starts));
        }
    }
    Some(most)
}

/// Per block, the blocks a run goes on to without an event: the next
/// block of a statement or branch, and a wait's timeout.
fn run_edges(b: &Behavior) -> Vec<Vec<usize>> {
    let n = b.blocks.len();
    let ok = |t: &u32| (*t as usize) < n;
    b.blocks
        .iter()
        .map(|block| {
            let to: Vec<u32> = match &block.term {
                Term::Goto(t) => vec![*t],
                Term::If(_, t, o) => vec![*t, *o],
                Term::Match(_, arms) => arms.iter().map(|a| a.2).collect(),
                Term::Wait { timeout, .. } => timeout.iter().map(|t| t.block).collect(),
                Term::Finish | Term::Become { .. } | Term::Bootloader | Term::Reset => Vec::new(),
            };
            to.iter().filter(|t| ok(t)).map(|t| *t as usize).collect()
        })
        .collect()
}

/// The blocks a run starts at: the entry, and each wait outcome's.
fn run_starts(b: &Behavior) -> Vec<usize> {
    let mut out = vec![b.entry as usize];
    for block in &b.blocks {
        if let Term::Wait { outcomes, .. } = &block.term {
            out.extend(outcomes.iter().map(|a| a.block as usize));
        }
    }
    out.retain(|s| *s < b.blocks.len());
    out
}

/// The most weight on a path of `edges` from one of `starts`, each
/// strongly connected component weighing the sum of its blocks once.
pub(crate) fn longest(edges: &[Vec<usize>], weight: &[u32], starts: &[usize]) -> u32 {
    let (comp, count) = components(edges);
    let mut own = vec![0u32; count];
    for (u, w) in weight.iter().enumerate().take(edges.len()) {
        own[comp[u]] = own[comp[u]].saturating_add(*w);
    }
    // Components are numbered so that every edge between two goes to a
    // lower number: the lowest first.
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (u, c) in comp.iter().enumerate() {
        members[*c].push(u);
    }
    let mut best = vec![0u32; count];
    for c in 0..count {
        let after = members[c]
            .iter()
            .flat_map(|u| edges[*u].iter())
            .filter(|v| comp[**v] != c)
            .map(|v| best[comp[*v]])
            .max()
            .unwrap_or(0);
        best[c] = own[c].saturating_add(after);
    }
    starts.iter().map(|s| best[comp[*s]]).max().unwrap_or(0)
}

/// Each node's strongly connected component, and their number (Tarjan's
/// algorithm, without recursion). A component is numbered after every
/// component it reaches.
pub(crate) fn components(edges: &[Vec<usize>]) -> (Vec<usize>, usize) {
    let n = edges.len();
    let mut t = Tarjan {
        index: vec![NONE; n],
        low: vec![0; n],
        on: vec![false; n],
        stack: Vec::new(),
        work: Vec::new(),
        comp: vec![NONE; n],
        next: 0,
        count: 0,
    };
    for root in 0..n {
        if t.index[root] != NONE {
            continue;
        }
        t.visit(root);
        while let Some(&mut (u, ref mut i)) = t.work.last_mut() {
            if let Some(&v) = edges[u].get(*i) {
                *i += 1;
                if v >= n {
                    continue;
                }
                if t.index[v] == NONE {
                    t.visit(v);
                } else if t.on[v] {
                    t.low[u] = t.low[u].min(t.index[v]);
                }
                continue;
            }
            t.work.pop();
            if let Some(&(parent, _)) = t.work.last() {
                t.low[parent] = t.low[parent].min(t.low[u]);
            }
            if t.low[u] == t.index[u] {
                while let Some(w) = t.stack.pop() {
                    t.on[w] = false;
                    t.comp[w] = t.count;
                    if w == u {
                        break;
                    }
                }
                t.count += 1;
            }
        }
    }
    (t.comp, t.count)
}

const NONE: usize = usize::MAX;

struct Tarjan {
    index: Vec<usize>,
    low: Vec<usize>,
    on: Vec<bool>,
    stack: Vec<usize>,
    /// The nodes being visited, each with its next edge.
    work: Vec<(usize, usize)>,
    comp: Vec<usize>,
    next: usize,
    count: usize,
}

impl Tarjan {
    fn visit(&mut self, u: usize) {
        self.index[u] = self.next;
        self.low[u] = self.next;
        self.next += 1;
        self.stack.push(u);
        self.on[u] = true;
        self.work.push((u, 0));
    }
}
