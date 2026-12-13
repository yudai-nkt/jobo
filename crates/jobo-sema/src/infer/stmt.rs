//! Blocks and statements: a block's value is its last expression's
//! (Rule 11.15); `let`, `var`, assignment, `claim`, `return`.

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use super::{Body, Ctx};
use crate::diag::{DiagKind, SetSite};
use crate::names::Entity;
use crate::types::{Ty, TyId};

impl Body {
    /// The type of a block: its last expression's, or `()`.
    pub(crate) fn block(&mut self, cx: &mut Ctx, b: &Block) -> TyId {
        let mut last = None;
        for (i, item) in b.items.iter().enumerate() {
            let is_last = i + 1 == b.items.len();
            match &item.stmt {
                Stmt::Expr(e) if is_last => last = Some(self.expr(cx, e)),
                s => self.stmt(cx, s),
            }
        }
        last.unwrap_or_else(|| cx.intern(Ty::Unit))
    }

    /// A block whose value is not used: every item is a statement.
    pub(crate) fn block_unit(&mut self, cx: &mut Ctx, b: &Block) {
        for item in &b.items {
            self.stmt(cx, &item.stmt);
        }
    }

    /// A branch body whose value is not used.
    pub(crate) fn stmt_unit(&mut self, cx: &mut Ctx, s: &Stmt) {
        self.stmt(cx, s);
    }

    /// A block at a coercion site: its value is one (Rule 7.7).
    pub(crate) fn block_at(&mut self, cx: &mut Ctx, b: &Block, want: TyId) {
        let n = b.items.len();
        for (i, item) in b.items.iter().enumerate() {
            match &item.stmt {
                Stmt::Expr(e) if i + 1 == n => {
                    self.expr_at(cx, e, want);
                }
                s => self.stmt(cx, s),
            }
        }
        let ends_in_value = matches!(
            b.items.last().map(|i| &i.stmt),
            Some(Stmt::Expr(_) | Stmt::Return(..))
        );
        if !ends_in_value {
            let unit = cx.intern(Ty::Unit);
            self.site(
                unit,
                want,
                Span::new(b.span.end as usize - 1, b.span.end as usize),
            );
        }
    }

    /// A branch body's value and where it is, if it has one.
    pub(crate) fn stmt_value(&mut self, cx: &mut Ctx, s: &Stmt) -> Option<(TyId, Span)> {
        match s {
            Stmt::Expr(e) => Some((self.expr(cx, e), e.span)),
            _ => {
                self.stmt(cx, s);
                None
            }
        }
    }

    /// A branch body at a coercion site (a keymap entry).
    pub(crate) fn stmt_at(&mut self, cx: &mut Ctx, s: &Stmt, want: TyId) {
        match s {
            Stmt::Expr(e) => {
                self.expr_at(cx, e, want);
            }
            _ => self.stmt(cx, s),
        }
    }

    pub(crate) fn stmt(&mut self, cx: &mut Ctx, s: &Stmt) {
        match s {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let t = match ty {
                    Some(t) => {
                        let want = cx.annotation(t);
                        self.expr_at(cx, value, want);
                        if let Some(l) = cx.local_of(name) {
                            self.written.insert(l);
                        }
                        want
                    }
                    None => {
                        let t = self.expr(cx, value);
                        self.origins.push((t, name.span));
                        t
                    }
                };
                if let Some(l) = cx.local_of(name) {
                    self.locals.insert(l, t);
                }
            }
            Stmt::Assign { place, value, .. } => {
                let p = self.expr(cx, place);
                // A coercion site only when the variable's type is written.
                let written = match &place.kind {
                    ExprKind::Name(n) => match cx.entity(n.span) {
                        Entity::Local(l) => self.written.contains(&l),
                        // A state's type is always written (Rule 3.6).
                        Entity::State(_) => true,
                        _ => false,
                    },
                    _ => false,
                };
                if written {
                    self.expr_at(cx, value, p);
                } else {
                    let v = self.expr(cx, value);
                    cx.expect(value.span, p, v);
                }
            }
            Stmt::Claim(e) | Stmt::End(e) => {
                // A claim's value is an output (Rule 7.3).
                let out = cx.intern(Ty::Output);
                self.expr_at(cx, e, out);
            }
            Stmt::Return(e, span) => {
                let value = e.as_ref().map(|e| (self.expr(cx, e), e.span));
                if let Some(ret) = self.ret {
                    match value {
                        Some((t, at)) => self.site(t, ret, at),
                        None => {
                            let unit = cx.intern(Ty::Unit);
                            self.site(unit, ret, *span);
                        }
                    }
                }
            }
            Stmt::Tap(e) => {
                // An output item or key intent: a type that coerces to
                // `Output` (Rules 5.11, 7.3). The operand is no coercion
                // site (Rule 7.7). A behavior is tapped by `become tap`
                // (Rule 5.10), so `Behavior` gets a message that says so.
                let t = self.expr(cx, e);
                let behavior = cx.intern(Ty::Behavior);
                if cx.shallow(t) == behavior {
                    cx.report(e.span, DiagKind::TapOfBehavior);
                } else {
                    let out = cx.intern(Ty::Output);
                    self.site(t, out, e.span);
                }
            }
            Stmt::Expr(e) => self.expr_stmt(cx, e),
            // A scoped write's value is a coercion site of the state's
            // type, as a plain write's is (Rule 7.7). A scoped add's
            // state must be of a set type, and its value is a coercion
            // site of that type (Rule 8.8).
            Stmt::Scoped { place, op, value } => {
                let p = self.expr(cx, place);
                let state = matches!(
                    &place.kind,
                    ExprKind::Name(n) if matches!(cx.entity(n.span), Entity::State(_))
                );
                let t = cx.shallow(p);
                let not_set = *op == AssignOp::Union
                    && state
                    && !cx.is_error(t)
                    && !matches!(cx.types.get(t), Ty::Set(_));
                if not_set {
                    let found = cx.describe(p);
                    cx.report(
                        place.span,
                        DiagKind::NotSet {
                            site: SetSite::ScopedAdd,
                            found,
                        },
                    );
                }
                if *op == AssignOp::Union && (not_set || !state) {
                    // Not a set (reported here) or not a state (reported
                    // by names): the value has no site to check against.
                    self.expr(cx, value);
                } else {
                    self.expr_at(cx, value, p);
                }
            }
            // `become`'s target is a coercion site of `Behavior` (Rules
            // 5.10, 7.7).
            Stmt::Become { target, .. } => {
                let behavior = cx.intern(Ty::Behavior);
                self.expr_at(cx, target, behavior);
            }
            Stmt::Take(_) | Stmt::Elided(_) => {}
        }
    }
}
