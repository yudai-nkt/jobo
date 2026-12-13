//! Activations (Rules 5.5, 5.14): only a press is taken, and a behavior
//! the keymap can start, once its key is released, waits at every wait
//! for the next press of its key and takes it or finishes. The second is
//! an abstract interpretation of each such behavior over the states of
//! its key, as far as the activation knows.

use std::collections::HashSet;

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use crate::diag::{DiagKind, Diagnostic};
use crate::effects::stmt_span;
use crate::graph;
use crate::program::Program;
use crate::types::Ty;
use crate::walk::{self, Node};

/// The key is held (the activation's own press).
const HELD: u8 = 1;
/// Its release was delivered.
const RELEASED: u8 = 1 << 1;
/// A new press of it was delivered and not yet taken.
const PENDING: u8 = 1 << 2;
/// A new press of it was taken; its release is not delivered yet.
const TAKEN: u8 = 1 << 3;

pub(crate) fn check(p: &Program, out: &mut Vec<Diagnostic>) {
    for i in 0..p.module.items.len() {
        if let Some(d) = p.checked(i) {
            takes(d, out);
        }
    }
    let mut lin = Lingering {
        p,
        reported: HashSet::new(),
        out,
    };
    for (i, startable) in startable(p).into_iter().enumerate() {
        if !startable {
            continue;
        }
        if let Some(d) = p.checked(i)
            && let DeclKind::Behavior { body, .. } = &d.kind
        {
            lin.block(HELD, body);
        }
    }
}

/// Rule 5.5: a `take` stands in a wait branch whose outcomes are all
/// presses, the innermost branch around it.
fn takes(d: &Decl, out: &mut Vec<Diagnostic>) {
    let mut takes: Vec<Span> = Vec::new();
    let mut branches: Vec<(Span, bool)> = Vec::new();
    walk::decl(d, &mut |n| match n {
        Node::Stmt(Stmt::Take(span)) => takes.push(*span),
        Node::Expr(e) => {
            if let ExprKind::Wait { branches: bs, .. } = &e.kind {
                for b in bs {
                    let press = b.outcomes.iter().all(|o| matches!(o, Outcome::Press(_)));
                    branches.push((stmt_span(&b.body), press));
                }
            }
        }
        _ => {}
    });
    for t in takes {
        let innermost = branches
            .iter()
            .filter(|(s, _)| s.start <= t.start && t.end <= s.end)
            .min_by_key(|(s, _)| s.end - s.start);
        if !innermost.is_some_and(|(_, press)| *press) {
            out.push(Diagnostic::new(t, DiagKind::TakeNotPress));
        }
    }
}

/// The behaviors the keymap can start: those its keymaps, base blocks
/// and layer blocks refer to, directly or through the declarations they
/// refer to.
fn startable(p: &Program) -> Vec<bool> {
    let refs = graph::references(p);
    let mut seen = vec![false; refs.len()];
    let mut stack: Vec<u32> = (0..refs.len() as u32)
        .filter(|&i| {
            p.checked(i as usize).is_some_and(|d| {
                matches!(
                    d.kind,
                    DeclKind::Keymap { .. } | DeclKind::Base { .. } | DeclKind::Layer { .. }
                )
            })
        })
        .collect();
    while let Some(v) = stack.pop() {
        if std::mem::replace(&mut seen[v as usize], true) {
            continue;
        }
        stack.extend(
            refs[v as usize]
                .iter()
                .copied()
                .filter(|&w| !seen[w as usize]),
        );
    }
    seen.iter()
        .enumerate()
        .map(|(i, s)| {
            *s && p
                .checked(i)
                .is_some_and(|d| matches!(d.kind, DeclKind::Behavior { .. }))
        })
        .collect()
}

struct Lingering<'a, 'p> {
    p: &'p Program<'p>,
    reported: HashSet<Span>,
    out: &'a mut Vec<Diagnostic>,
}

fn press_self(o: &Outcome) -> bool {
    matches!(o, Outcome::Press(Subject::SelfValue))
}

impl Lingering<'_, '_> {
    /// The states after `b`, from the states `s` before it; 0 when no
    /// path gets through (the behavior finished).
    fn block(&mut self, mut s: u8, b: &Block) -> u8 {
        for it in &b.items {
            s = self.stmt(s, &it.stmt);
        }
        s
    }

    fn stmt(&mut self, s: u8, st: &Stmt) -> u8 {
        if s == 0 {
            return 0;
        }
        let p = self.p;
        match st {
            Stmt::Take(_) => {
                if s & PENDING != 0 {
                    (s & !PENDING) | TAKEN
                } else {
                    s
                }
            }
            Stmt::Become(_) | Stmt::Return(..) => 0,
            Stmt::Tap(e) => {
                if matches!(p.ty_at(e.span), Some(Ty::Behavior)) {
                    0
                } else {
                    self.expr(s, e)
                }
            }
            Stmt::Expr(e) => {
                if p.typed.actions.contains(&e.span) {
                    0
                } else {
                    self.expr(s, e)
                }
            }
            Stmt::Let { value, .. }
            | Stmt::Assign { value, .. }
            | Stmt::Scoped { value, .. }
            | Stmt::Claim(value)
            | Stmt::End(value) => self.expr(s, value),
            Stmt::Elided(_) => s,
        }
    }

    fn expr(&mut self, s: u8, e: &Expr) -> u8 {
        if s == 0 {
            return 0;
        }
        match &e.kind {
            ExprKind::Wait { branches, .. } => self.wait(s, e.span, branches),
            ExprKind::Block(b) => self.block(s, b),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let s = self.expr(s, cond);
                let a = self.block(s, then);
                a | match otherwise {
                    Some(o) => self.expr(s, o),
                    None => s,
                }
            }
            ExprKind::Match { head, body } => {
                let s = self.expr(s, head);
                let mut result = 0;
                for item in &body.items {
                    result |= match &item.kind {
                        MatchItemKind::Branch(b) => self.stmt(s, &b.body),
                        _ => s,
                    };
                }
                if body.items.is_empty() { s } else { result }
            }
            // Round until the states at the start stop growing.
            ExprKind::Loop(b) => {
                self.fixpoint(s, b);
                0
            }
            ExprKind::While { cond, body } => {
                let s = self.expr(s, cond);
                self.fixpoint(s, body)
            }
            ExprKind::For {
                start, end, body, ..
            } => {
                let mut s = self.expr(s, start);
                if let Some(x) = end {
                    s = self.expr(s, x);
                }
                self.fixpoint(s, body)
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                let s = self.expr(s, lhs);
                self.expr(s, rhs)
            }
            ExprKind::Prefix { expr, .. } | ExprKind::Field { expr, .. } => self.expr(s, expr),
            ExprKind::Call { args, .. } => args.iter().fold(s, |s, a| self.expr(s, &a.value)),
            _ => s,
        }
    }

    /// The states at the start of a loop's body, every round.
    fn fixpoint(&mut self, s: u8, body: &Block) -> u8 {
        let mut entry = s;
        loop {
            let next = entry | self.block(entry, body);
            if next == entry {
                return entry;
            }
            entry = next;
        }
    }

    fn wait(&mut self, s: u8, at: Span, branches: &[WaitBranch]) -> u8 {
        let has_press = branches
            .iter()
            .any(|b| b.guard.is_none() && b.outcomes.iter().any(press_self));
        if (s & PENDING != 0 || (s & RELEASED != 0 && !has_press)) && self.reported.insert(at) {
            self.out
                .push(Diagnostic::new(at, DiagKind::LingeringWithoutPress));
        }
        // A press left pending is reported: go on as if released.
        let s = if s & PENDING != 0 {
            (s & !PENDING) | RELEASED
        } else {
            s
        };
        let mut result = 0;
        for b in branches {
            let mut input = 0;
            for o in &b.outcomes {
                input |= match o {
                    Outcome::Press(Subject::SelfValue) => {
                        if s & RELEASED != 0 {
                            PENDING
                        } else {
                            0
                        }
                    }
                    Outcome::Release(Subject::SelfValue) => {
                        let mut t = s & RELEASED;
                        if s & (HELD | TAKEN) != 0 {
                            t |= RELEASED;
                        }
                        t
                    }
                    _ => s,
                };
            }
            if input != 0 {
                result |= self.stmt(input, &b.body);
            }
        }
        result
    }
}
