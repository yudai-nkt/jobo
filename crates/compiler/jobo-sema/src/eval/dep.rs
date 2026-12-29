//! Whether an expression depends on run time (Rule 7.10): what makes a
//! compile-time context, and which parameters a body needs at compile
//! time.

use super::*;

/// How an expression depends on what is not known at compile time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Dep {
    Const,
    /// On these parameters of the declaration, by position.
    Params(Vec<u32>),
    RunTime,
}

impl Dep {
    pub(super) fn join(self, other: Dep) -> Dep {
        match (self, other) {
            (Dep::RunTime, _) | (_, Dep::RunTime) => Dep::RunTime,
            (Dep::Const, d) | (d, Dep::Const) => d,
            (Dep::Params(mut a), Dep::Params(b)) => {
                for p in b {
                    if !a.contains(&p) {
                        a.push(p);
                    }
                }
                Dep::Params(a)
            }
        }
    }
}

impl<'p> Pass<'p> {
    /// How `e` depends on what is not known at compile time (Rule 7.10's
    /// list of what a compile-time evaluable expression is built from).
    pub(super) fn dep(&self, scope: &Scope, e: &Expr, memo: &mut HashMap<Span, Dep>) -> Dep {
        if let Some(d) = memo.get(&e.span) {
            return d.clone();
        }
        let p = self.p;
        let all = |es: &mut dyn Iterator<Item = &Expr>, memo: &mut HashMap<Span, Dep>| {
            es.fold(Dep::Const, |acc, x| acc.join(self.dep(scope, x, memo)))
        };
        let d = match &e.kind {
            ExprKind::Int(_) | ExprKind::Duration(_) | ExprKind::Bool(_) | ExprKind::Unit => {
                Dep::Const
            }
            ExprKind::Name(_) => match p.entity(e.span) {
                Entity::Local(l) => match (scope.params.get(&l), scope.lets.get(&l)) {
                    (Some(&i), _) => Dep::Params(vec![i]),
                    (None, Some(init)) => self.dep(scope, init, memo),
                    (None, None) => Dep::RunTime,
                },
                Entity::Const(_)
                | Entity::Variant(..)
                | Entity::Constant(_)
                | Entity::Limit(_)
                | Entity::Key(..)
                | Entity::Imported(..)
                | Entity::Fn(_)
                | Entity::Vocab(Vocab::None) => Dep::Const,
                _ => Dep::RunTime,
            },
            // A function value is a compile-time value (Rule 7.13).
            ExprKind::AnonFn { .. } => Dep::Const,
            ExprKind::Field { expr, .. } => {
                if p.res.entities.contains_key(&e.span) {
                    // A qualified name.
                    match p.entity(e.span) {
                        Entity::Local(_) | Entity::Error => Dep::RunTime,
                        _ => Dep::Const,
                    }
                } else if matches!(p.entity(expr.span), Entity::Vocab(Vocab::Host)) {
                    Dep::RunTime
                } else if matches!(p.entity(expr.span), Entity::Encoder(..)) {
                    Dep::Const
                } else {
                    self.dep(scope, expr, memo)
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                all(&mut [lhs.as_ref(), rhs.as_ref()].into_iter(), memo)
            }
            ExprKind::Prefix { expr, .. } => self.dep(scope, expr, memo),
            ExprKind::Call { callee, args } => {
                let pure = match p.entity(callee.span) {
                    Entity::Fn(d) => self
                        .lists
                        .get(&d.0)
                        .is_some_and(|l| l.kinds == 0 && l.params.is_empty()),
                    Entity::Behavior(_) | Entity::Block(_) | Entity::Variant(..) => true,
                    Entity::Imported(m, i) => match p.table.imported[m as usize]
                        .decl(i)
                        .map(|d| &d.kind)
                    {
                        Some(DeclKind::Behavior { .. }) => true,
                        // A pure function of its own module (Rule 7.10).
                        Some(DeclKind::Fn { .. }) => self.units.of(p.table, m).is_some_and(|u| {
                            self.is_pure(FnRef::Decl(FnId {
                                unit: Some(u),
                                item: i,
                            }))
                        }),
                        _ => false,
                    },
                    Entity::Vocab(v) => !matches!(v, Vocab::Host | Vocab::None),
                    // A call through a constant holding a pure function
                    // (Rule 7.13).
                    Entity::Const(d) => matches!(
                        self.consts.get(&d.0),
                        Some(Value::Function(f)) if self.is_pure(*f)
                    ),
                    _ => false,
                };
                if pure {
                    all(&mut args.iter().map(|a| &a.value), memo)
                } else {
                    Dep::RunTime
                }
            }
            ExprKind::Set(xs) => all(&mut xs.iter(), memo),
            ExprKind::Record { fields, .. } => all(&mut fields.iter().map(|(_, v)| v), memo),
            ExprKind::Block(b) => self.block_dep(scope, b, memo),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let mut d = self
                    .dep(scope, cond, memo)
                    .join(self.block_dep(scope, then, memo));
                if let Some(o) = otherwise {
                    d = d.join(self.dep(scope, o, memo));
                }
                d
            }
            ExprKind::Match { head, body } => {
                let mut d = self.dep(scope, head, memo);
                for item in &body.items {
                    match &item.kind {
                        MatchItemKind::Branch(b) => {
                            if let Some(g) = &b.guard {
                                d = d.join(self.dep(scope, g, memo));
                            }
                            d = d.join(match &b.body {
                                Stmt::Expr(v) => self.dep(scope, v, memo),
                                _ => Dep::RunTime,
                            });
                        }
                        _ => d = Dep::RunTime,
                    }
                }
                d
            }
            _ => Dep::RunTime,
        };
        memo.insert(e.span, d.clone());
        d
    }

    /// A block's dependence: its expressions and the initializers of its
    /// `let`s; any other statement is not compile-time.
    pub(super) fn block_dep(&self, scope: &Scope, b: &Block, memo: &mut HashMap<Span, Dep>) -> Dep {
        let mut d = Dep::Const;
        for item in &b.items {
            d = d.join(match &item.stmt {
                Stmt::Expr(e)
                | Stmt::Let {
                    mutable: false,
                    value: e,
                    ..
                } => self.dep(scope, e, memo),
                _ => Dep::RunTime,
            });
        }
        d
    }
}
