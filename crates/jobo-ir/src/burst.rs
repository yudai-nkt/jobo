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
//! The counts are of outputs, which is what the backlog holds. A claim
//! change outputs each report that differs, and one item is in one
//! report; beginning a claim of an item already reported outputs the
//! report without it first (Rule 3.16). So `claim` counts two, `end`
//! one and `tap` three. An ending is one claim change of any number of
//! claims, at most two outputs, and *Q* is at least two. The events of
//! one timestamp count an encoder step twice, a press and a release
//! (`jobo_boundary::events_per_scan`).
//!
//! *G* is the most changes on one **run** of a behavior's code: from its
//! entry or a wait outcome's block, through statements and through
//! timeouts of any duration, since timers that catch up fire in the same
//! step (Rule 5.8), up to a wait's other outcomes, which need an event.
//! Each strongly connected component of blocks counts once: the first
//! iteration of a loop, which is all Rule 7.23 counts of one not bounded
//! at compile time.
//!
//! That bound grows with the square of the keys, since every event is
//! offered to every activation. A **quiet** program has a linear one: no
//! behavior has a strongly connected component of its blocks (with every
//! wait outcome as an edge) that both commits a report change and is
//! entered again by an *other* outcome, one that waits for an event of
//! another source, a host event or `full`. Then, per timestamp:
//!
//! - each event has at most one *own* reaction, from its source's
//!   activation (Rule 5.14), committing at most *M*_own = (1 + 2*H*) ·
//!   (*G*_own + *Q*), *G*_own the longest run from the entry or an
//!   outcome of the activation's own source;
//! - everything else an activation commits lies on one walk through the
//!   components of its blocks, each entered once: a component is entered
//!   again only by its own source's events, counted above, or by timers
//!   catching up, which Rule 7.23 leaves out beyond the first iteration.
//!   A walk commits at most *L*, the longest weighted path from the
//!   entry, and with its hand-overs (1 + 2*H*) · (*L* + *Q*);
//! - the activations of one timestamp are the *S* at its start and one
//!   for each press, at most *E* + *N*.
//!
//! So a quiet program's burst is also at most (*E* + *N*) · *M*_own +
//! (*S* + *E* + *N*) · (1 + 2*H*) · (*L* + *Q*), and the smaller bound
//! is written.

use crate::Program;
use crate::bounds::Analysis;
use crate::cfg::{Behavior, Outcome, Subject, Term};

/// The burst of `p`, whose claims per activation are `claims`.
pub(crate) fn burst(p: &Program, claims: u32) -> u32 {
    let Some(f) = facts(p) else {
        return u32::MAX;
    };
    let s = u128::from(p.keys) + 2 * u128::from(p.encoders);
    let e = jobo_boundary::events_per_scan(p.keys, p.encoders, p.halves > 0) as u128;
    let n = u128::from(p.deferral_capacity);
    let chain = 1 + 2 * u128::from(p.chain);
    let q = u128::from(claims);
    let each = |g: u32| chain.saturating_mul(u128::from(g) + q);
    let reactions = (e + n) * s + s;
    let mut bound = reactions.saturating_mul(each(f.run));
    if f.quiet {
        let own = (e + n).saturating_mul(each(f.own));
        let walks = (s + e + n).saturating_mul(each(f.walk));
        bound = bound.min(own.saturating_add(walks));
    }
    u32::try_from(bound).unwrap_or(u32::MAX)
}

/// What the burst needs of a program's behaviors, the most of any
/// behavior with any set of arguments it is made with.
#[derive(Debug, Default)]
struct Facts {
    /// *G*: the most report changes on one run.
    run: u32,
    /// *G*_own: on one run from the entry or an own outcome.
    own: u32,
    /// *L*: on one walk from the entry.
    walk: u32,
    /// Whether every behavior is quiet.
    quiet: bool,
}

/// The facts of `p`; `None` if a `for` loop that commits report changes
/// has bounds the analysis cannot evaluate.
fn facts(p: &Program) -> Option<Facts> {
    let mut a = Analysis::new(p, true);
    let made = crate::known::uses(p).behaviors;
    let unknown = vec![Vec::new()];
    let mut f = Facts {
        quiet: true,
        ..Facts::default()
    };
    for (id, b) in p.behaviors.iter().enumerate() {
        let runs = run_edges(b);
        let (starts, own) = run_starts(b);
        let (all, other) = all_edges(b, &runs);
        let entry = [b.entry as usize];
        let envs = match made.get(id) {
            Some(list) if !list.is_empty() => list,
            _ => &unknown,
        };
        for given in envs {
            let weight = a.block_counts(b, given).ok()?;
            f.run = f.run.max(longest(&runs, &weight, &starts));
            f.own = f.own.max(longest(&runs, &weight, &own));
            f.walk = f.walk.max(longest(&all, &weight, &entry));
            f.quiet &= quiet(&all, &other, &weight);
        }
    }
    Some(f)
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

/// The blocks a run starts at: the entry and each wait outcome's; and
/// of those, the entry and the outcomes of the activation's own source.
fn run_starts(b: &Behavior) -> (Vec<usize>, Vec<usize>) {
    let mut all = vec![b.entry as usize];
    let mut own = vec![b.entry as usize];
    for block in &b.blocks {
        if let Term::Wait { outcomes, .. } = &block.term {
            for arm in outcomes {
                all.push(arm.block as usize);
                if is_own(&arm.outcome) {
                    own.push(arm.block as usize);
                }
            }
        }
    }
    let n = b.blocks.len();
    all.retain(|s| *s < n);
    own.retain(|s| *s < n);
    (all, own)
}

/// Whether an outcome waits for an event of the activation's own source.
fn is_own(o: &Outcome) -> bool {
    matches!(
        o,
        Outcome::Press(Subject::SelfSource) | Outcome::Release(Subject::SelfSource)
    )
}

/// `runs` with every wait outcome's edge added; and those of *other*
/// outcomes, as (from, to).
fn all_edges(b: &Behavior, runs: &[Vec<usize>]) -> (Vec<Vec<usize>>, Vec<(usize, usize)>) {
    let n = b.blocks.len();
    let mut all = runs.to_vec();
    let mut other = Vec::new();
    for (u, block) in b.blocks.iter().enumerate() {
        if let Term::Wait { outcomes, .. } = &block.term {
            for arm in outcomes.iter().filter(|a| (a.block as usize) < n) {
                all[u].push(arm.block as usize);
                if !is_own(&arm.outcome) {
                    other.push((u, arm.block as usize));
                }
            }
        }
    }
    (all, other)
}

/// Whether no strongly connected component of `edges` both has a block
/// of positive `weight` and an `other` edge inside it.
fn quiet(edges: &[Vec<usize>], other: &[(usize, usize)], weight: &[u32]) -> bool {
    let (comp, count) = components(edges);
    let mut entered = vec![false; count];
    for &(u, v) in other {
        if comp[u] == comp[v] {
            entered[comp[u]] = true;
        }
    }
    weight
        .iter()
        .enumerate()
        .take(edges.len())
        .all(|(u, w)| *w == 0 || !entered[comp[u]])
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
