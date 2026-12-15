//! Lowering a behavior to a control-flow graph: a wait ends a block, and
//! so do the branches of the constructs around it. Leaf expressions stay
//! trees (`expr.rs`).

use jobo_ir as ir;
use jobo_syntax::ast::{
    Block, Decl, DeclKind, Expr, ExprKind, LedState, MatchItemKind, Outcome, Stmt, Subject,
};

use super::expr::{Lx, Names};
use crate::builtins::{Constant, Vocab};
use crate::features::Feature;
use crate::names::Entity;
use crate::types::Ty;

/// A behavior declaration as a control-flow graph.
pub(crate) fn behavior(
    n: &Names,
    d: &Decl,
) -> Result<ir::Behavior, Vec<(jobo_syntax::Span, Feature)>> {
    let DeclKind::Behavior { params, body, .. } = &d.kind else {
        return Err(vec![(d.span, Feature::NotRun)]);
    };
    let mut b = Builder {
        lx: Lx::new(n),
        blocks: vec![None],
        cur: 0,
        stmts: Vec::new(),
    };
    for q in params {
        b.lx.param(q.name.span);
    }
    b.lx.here = d.span;
    b.block(body);
    b.seal(ir::Term::Finish);
    if !b.lx.gaps.is_empty() {
        return Err(b.lx.gaps);
    }
    let blocks = b
        .blocks
        .into_iter()
        .map(|blk| {
            blk.unwrap_or(ir::Block {
                stmts: Vec::new(),
                term: ir::Term::Finish,
            })
        })
        .collect();
    Ok(ir::Behavior {
        params: params.len() as u32,
        locals: b.lx.next,
        local_types: b.lx.local_types(),
        blocks,
        entry: 0,
    })
}

struct Builder<'c, 'a, 'p> {
    lx: Lx<'c, 'a, 'p>,
    blocks: Vec<Option<ir::Block>>,
    cur: u32,
    stmts: Vec<ir::Stmt>,
}

impl Builder<'_, '_, '_> {
    fn new_block(&mut self) -> u32 {
        self.blocks.push(None);
        self.blocks.len() as u32 - 1
    }

    /// Ends the current block with `term`.
    fn seal(&mut self, term: ir::Term) {
        let stmts = std::mem::take(&mut self.stmts);
        self.blocks[self.cur as usize] = Some(ir::Block { stmts, term });
    }

    fn block(&mut self, b: &Block) {
        for item in &b.items {
            self.stmt(&item.stmt);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Expr(e) => self.expr_stmt(e),
            Stmt::Return(None, _) => {
                self.seal(ir::Term::Finish);
                self.cur = self.new_block();
            }
            // `become` ends the code (Rule 5.10): whatever follows it in
            // the block is unreachable (Rule 5.17).
            Stmt::Become { tap, target } => {
                let target = self.lx.at(target, Some(&Ty::Behavior));
                self.seal(ir::Term::Become { tap: *tap, target });
                self.cur = self.new_block();
            }
            Stmt::Elided(_) => {}
            other => {
                if let Some(st) = self.lx.stmt(other) {
                    self.stmts.push(st);
                }
            }
        }
    }

    /// An expression statement: a wait, a control construct (whose body
    /// may claim or wait), `bootloader()`/`reset()`, or a value computed
    /// for nothing.
    fn expr_stmt(&mut self, e: &Expr) {
        let outer = std::mem::replace(&mut self.lx.here, e.span);
        self.expr_stmt_here(e);
        self.lx.here = outer;
    }

    fn expr_stmt_here(&mut self, e: &Expr) {
        let p = self.lx.n.p;
        if p.typed.actions.contains(&e.span)
            && let ExprKind::Call { callee, .. } = &e.kind
        {
            match p.entity(callee.span) {
                Entity::Vocab(Vocab::Bootloader) => self.seal(ir::Term::Bootloader),
                Entity::Vocab(Vocab::Reset) => self.seal(ir::Term::Reset),
                _ => self.lx.gap(),
            }
            self.cur = self.new_block();
            return;
        }
        match &e.kind {
            ExprKind::Wait {
                deferring,
                branches,
            } => {
                let join = self.new_block();
                let mut outcomes = Vec::new();
                let mut timeout = None;
                let mut timeouts: Vec<ir::Timeout> = Vec::new();
                let mut bodies = Vec::new();
                for br in branches {
                    let blk = self.new_block();
                    // Outcomes first: their patterns bind what the guard
                    // reads.
                    let mut arms = Vec::new();
                    for o in &br.outcomes {
                        match self.outcome(o) {
                            Some(Ok(outcome)) => arms.push(outcome),
                            Some(Err(d)) => timeout = Some((d, blk)),
                            None => self.lx.gap(),
                        }
                    }
                    let guard = br.guard.as_ref().map(|g| self.lx.at(g, Some(&Ty::Bool)));
                    if let Some((d, b)) = timeout.take() {
                        timeouts.push(ir::Timeout {
                            duration: d,
                            guard: if b == blk { guard.clone() } else { None },
                            block: b,
                        });
                    }
                    for outcome in arms {
                        outcomes.push(ir::WaitArm {
                            outcome,
                            guard: guard.clone(),
                            block: blk,
                        });
                    }
                    bodies.push((blk, &br.body));
                }
                if timeouts.len() > 1 {
                    self.lx.gap();
                }
                let timeout = timeouts.pop();
                self.seal(ir::Term::Wait {
                    outcomes,
                    timeout,
                    deferring: *deferring,
                });
                for (blk, body) in bodies {
                    self.cur = blk;
                    self.stmt(body);
                    self.seal(ir::Term::Goto(join));
                }
                self.cur = join;
            }
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let c = self.lx.at(cond, Some(&Ty::Bool));
                let (t, o, join) = (self.new_block(), self.new_block(), self.new_block());
                self.seal(ir::Term::If(c, t, o));
                self.cur = t;
                self.block(then);
                self.seal(ir::Term::Goto(join));
                self.cur = o;
                if let Some(o) = otherwise {
                    self.expr_stmt(o);
                }
                self.seal(ir::Term::Goto(join));
                self.cur = join;
            }
            ExprKind::Match { head, body } => {
                let head_ty = p.ty_at(head.span).cloned();
                let h = self.lx.expr(head);
                let join = self.new_block();
                let mut arms = Vec::new();
                let mut bodies = Vec::new();
                for item in &body.items {
                    let MatchItemKind::Branch(br) = &item.kind else {
                        self.lx.gap();
                        continue;
                    };
                    let blk = self.new_block();
                    let pat = self.lx.pattern(&br.pattern, head_ty.as_ref());
                    let guard = br.guard.as_ref().map(|g| self.lx.at(g, Some(&Ty::Bool)));
                    arms.push((pat, guard, blk));
                    bodies.push((blk, &br.body));
                }
                self.seal(ir::Term::Match(h, arms));
                for (blk, body) in bodies {
                    self.cur = blk;
                    self.stmt(body);
                    self.seal(ir::Term::Goto(join));
                }
                self.cur = join;
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::Loop(b) => {
                let head = self.new_block();
                self.seal(ir::Term::Goto(head));
                self.cur = head;
                self.block(b);
                self.seal(ir::Term::Goto(head));
                // Nothing follows a loop that never ends.
                self.cur = self.new_block();
            }
            ExprKind::While { cond, body } => {
                let head = self.new_block();
                self.seal(ir::Term::Goto(head));
                self.cur = head;
                let c = self.lx.at(cond, Some(&Ty::Bool));
                let (inside, exit) = (self.new_block(), self.new_block());
                self.seal(ir::Term::If(c, inside, exit));
                self.cur = inside;
                self.block(body);
                self.seal(ir::Term::Goto(head));
                self.cur = exit;
            }
            _ => {
                let v = self.lx.expr(e);
                self.stmts.push(ir::Stmt::Eval(v));
            }
        }
    }

    /// An outcome (Rule 5.3), or a timeout's duration (`Err`).
    fn outcome(&mut self, o: &Outcome) -> Option<Result<ir::Outcome, ir::Expr>> {
        let source = self.lx.n.p.table.program_keyset.map(Ty::InputSource);
        let subject = |lx: &mut Lx, s: &Subject| -> Option<ir::Subject> {
            Some(match s {
                Subject::SelfValue => ir::Subject::SelfSource,
                Subject::Other(p) => {
                    ir::Subject::Other(p.as_ref().map(|p| lx.pattern(p, source.as_ref())))
                }
                Subject::Pattern(p) => ir::Subject::Source(lx.pattern(p, source.as_ref())),
                // Only a release can be of a deferred press (Rule 5.3).
                Subject::Deferred(p) => {
                    ir::Subject::Deferred(p.as_ref().map(|p| lx.pattern(p, source.as_ref())))
                }
            })
        };
        Some(Ok(match o {
            Outcome::Press(s) => ir::Outcome::Press(subject(&mut self.lx, s)?),
            Outcome::Release(s) => ir::Outcome::Release(subject(&mut self.lx, s)?),
            Outcome::After(d) => return Some(Err(self.lx.at(d, Some(&Ty::Duration)))),
            Outcome::Led(p, state) => {
                let Entity::Constant(Constant::HostLed(l)) = self.lx.n.p.entity(p.span) else {
                    return None;
                };
                let on = match state {
                    LedState::On => Some(true),
                    LedState::Off => Some(false),
                    LedState::Any => None,
                };
                ir::Outcome::Led(l, on)
            }
            Outcome::Suspend => ir::Outcome::Suspend,
            Outcome::Resume => ir::Outcome::Resume,
            Outcome::Full => ir::Outcome::Full,
            _ => return None,
        }))
    }
}
