//! A check that a program's types are complete and consistent: what a
//! typed interpreter relies on (milestone 4 design, §5.1). The lowering
//! always passes it; a failure is a bug of the lowering.

use crate::Program;
use crate::cfg::{Behavior, Stmt, Term};
use crate::expr::{BinOp, CoerceKind, Expr, ExprKind, Function, Pattern, UnOp};
use crate::types::{Type, TypeId};
use crate::value::{Shape, Structure};

/// Where an inconsistency is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Function(u32),
    Behavior(u32),
    Binding(u32),
    /// A behavior structure, by number.
    Structure(u32),
}

/// What is inconsistent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// A type id outside the table.
    UnknownType,
    /// A function or behavior whose slot types do not match its slots.
    Slots,
    /// A local slot read, written or bound at another type than its own.
    Local(u32),
    /// A shared state variable read or written at another type.
    State(u32),
    /// `==` or `!=` on operands of two types.
    Equality,
    /// `in` whose right side is not a set of its left side's type.
    Membership,
    /// A record field of another type than the record declares.
    Field,
    /// A constant that is not a value of its type.
    Constant,
    /// A call or construction whose arguments or result do not match
    /// the callee.
    Arguments,
    /// A `return`, or a body's value, of another type than the
    /// function's result.
    Return,
    /// A coercion whose operand or result is not of the types it joins.
    Coercion,
    /// A branch of an `if` or `match` of another type than the whole.
    Branch,
    /// A record field, variant value or set element of another type
    /// than declared.
    Element,
    /// A claimed, ended or tapped value that is not an output item, a
    /// `become` target that is not a behavior, or a condition, guard or
    /// timeout of the wrong type.
    Statement,
    /// An operator applied to operands of the wrong type.
    Operator,
    /// A structure that is not one of the base three where those
    /// belong, names a later structure or an unknown behavior, or holds
    /// more data than `behavior_data`.
    Structure,
}

/// The first inconsistency found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid {
    pub place: Place,
    pub problem: Problem,
}

/// Checks every function, behavior and binding of `p`.
pub fn validate(p: &Program) -> Result<(), Invalid> {
    for (i, f) in p.functions.iter().enumerate() {
        Check::function(p, Place::Function(i as u32), f)?;
    }
    for (i, f) in p.bindings.iter().enumerate() {
        Check::function(p, Place::Binding(i as u32), f)?;
    }
    for (i, b) in p.behaviors.iter().enumerate() {
        Check::behavior(p, Place::Behavior(i as u32), b)?;
    }
    for &t in &p.state_types {
        if t as usize >= p.types.len() {
            return Err(Invalid {
                place: Place::Function(0),
                problem: Problem::UnknownType,
            });
        }
    }
    structures(p)
}

/// The structures start with the base three; every other one is a
/// declared behavior's, names only earlier structures, and fits
/// `behavior_data`.
fn structures(p: &Program) -> Result<(), Invalid> {
    let base = Structure::base();
    for (i, s) in p.structures.iter().enumerate() {
        let ok = match (base.get(i), &s.shape) {
            (Some(b), _) => b == s,
            (None, Shape::Decl { id, children }) => {
                (*id as usize) < p.behaviors.len()
                    && children.iter().all(|&c| c == u32::MAX || (c as usize) < i)
                    && s.data <= p.behavior_data
            }
            (None, _) => false,
        };
        if !ok {
            return Err(Invalid {
                place: Place::Structure(i as u32),
                problem: Problem::Structure,
            });
        }
    }
    if p.structures.len() < base.len() {
        return Err(Invalid {
            place: Place::Structure(p.structures.len() as u32),
            problem: Problem::Structure,
        });
    }
    Ok(())
}

struct Check<'p> {
    p: &'p Program,
    place: Place,
    locals: &'p [TypeId],
    result: Option<TypeId>,
}

impl<'p> Check<'p> {
    fn function(p: &'p Program, place: Place, f: &'p Function) -> Result<(), Invalid> {
        let c = Check {
            p,
            place,
            locals: &f.local_types,
            result: Some(f.result),
        };
        c.slots(f.locals)?;
        c.known(f.result)?;
        // A body that ends in a statement has no value.
        if !matches!(f.body.kind, ExprKind::Block(_, None)) {
            c.ensure(f.body.ty == f.result, Problem::Return)?;
        }
        c.expr(&f.body)
    }

    fn behavior(p: &'p Program, place: Place, b: &'p Behavior) -> Result<(), Invalid> {
        let c = Check {
            p,
            place,
            locals: &b.local_types,
            result: None,
        };
        c.slots(b.locals)?;
        for block in &b.blocks {
            for s in &block.stmts {
                c.stmt(s)?;
            }
            match &block.term {
                Term::If(e, _, _) => {
                    c.is(e.ty, &Type::Bool, Problem::Statement)?;
                    c.expr(e)?
                }
                Term::Become { target: e, .. } => {
                    c.is(e.ty, &Type::Behavior, Problem::Statement)?;
                    c.expr(e)?
                }
                Term::Match(head, arms) => {
                    c.expr(head)?;
                    for (pat, guard, _) in arms {
                        c.pattern(pat, head.ty)?;
                        if let Some(g) = guard {
                            c.expr(g)?;
                        }
                    }
                }
                Term::Wait {
                    outcomes, timeout, ..
                } => {
                    for arm in outcomes {
                        if let Some(g) = &arm.guard {
                            c.is(g.ty, &Type::Bool, Problem::Statement)?;
                            c.expr(g)?;
                        }
                    }
                    if let Some(t) = timeout {
                        c.is(t.duration.ty, &Type::Duration, Problem::Statement)?;
                        c.expr(&t.duration)?;
                        if let Some(g) = &t.guard {
                            c.is(g.ty, &Type::Bool, Problem::Statement)?;
                            c.expr(g)?;
                        }
                    }
                }
                Term::Goto(_) | Term::Finish | Term::Bootloader | Term::Reset => {}
            }
        }
        Ok(())
    }

    fn fail(&self, problem: Problem) -> Result<(), Invalid> {
        Err(Invalid {
            place: self.place,
            problem,
        })
    }

    fn ensure(&self, ok: bool, problem: Problem) -> Result<(), Invalid> {
        if ok { Ok(()) } else { self.fail(problem) }
    }

    /// Whether type `t` is `want`.
    fn is(&self, t: TypeId, want: &Type, problem: Problem) -> Result<(), Invalid> {
        self.ensure(
            (t as usize) < self.p.types.len() && self.p.types.get(t) == want,
            problem,
        )
    }

    fn known(&self, t: TypeId) -> Result<(), Invalid> {
        self.ensure((t as usize) < self.p.types.len(), Problem::UnknownType)
    }

    fn slots(&self, locals: u32) -> Result<(), Invalid> {
        self.ensure(self.locals.len() == locals as usize, Problem::Slots)?;
        for &t in self.locals {
            self.known(t)?;
        }
        Ok(())
    }

    fn local(&self, i: u32, t: TypeId) -> Result<(), Invalid> {
        self.ensure(self.locals.get(i as usize) == Some(&t), Problem::Local(i))
    }

    fn state(&self, var: u32, t: TypeId) -> Result<(), Invalid> {
        self.ensure(
            self.p.state_types.get(var as usize) == Some(&t),
            Problem::State(var),
        )
    }

    /// Whether a value of `t` contains a behavior, whose encoding is not
    /// checked yet (plan 2c).
    fn has_behavior(&self, t: TypeId) -> bool {
        match self.p.types.get(t) {
            Type::Behavior => true,
            Type::Option(x) | Type::Set(x) => self.has_behavior(*x),
            Type::Record { fields, .. } => fields.iter().any(|f| self.has_behavior(*f)),
            Type::Enum { variants, .. } => variants.iter().flatten().any(|f| self.has_behavior(*f)),
            _ => false,
        }
    }

    fn constant(&self, v: &crate::Value, t: TypeId) -> Result<(), Invalid> {
        if self.has_behavior(t) {
            return Ok(());
        }
        let mut w = Vec::new();
        self.p.encode(v, t, &mut w);
        self.ensure(self.p.decode(&w, t).as_ref() == Some(v), Problem::Constant)
    }

    fn args(&self, args: &[Expr], params: &[TypeId]) -> Result<(), Invalid> {
        self.ensure(args.len() == params.len(), Problem::Arguments)?;
        for (a, t) in args.iter().zip(params) {
            self.ensure(a.ty == *t, Problem::Arguments)?;
            self.expr(a)?;
        }
        Ok(())
    }

    fn stmt(&self, s: &Stmt) -> Result<(), Invalid> {
        match s {
            Stmt::Let(i, e) | Stmt::Assign(i, e) => self.local(*i, e.ty)?,
            Stmt::Write(var, e) | Stmt::Scoped(var, e) | Stmt::ScopedAdd(var, e) => {
                self.state(*var, e.ty)?
            }
            Stmt::Claim(e) | Stmt::End(e) | Stmt::Tap(e) => {
                self.is(e.ty, &Type::Output, Problem::Statement)?
            }
            _ => {}
        }
        match s {
            Stmt::Let(_, e)
            | Stmt::Assign(_, e)
            | Stmt::Claim(e)
            | Stmt::End(e)
            | Stmt::Tap(e)
            | Stmt::Write(_, e)
            | Stmt::Scoped(_, e)
            | Stmt::ScopedAdd(_, e)
            | Stmt::Eval(e) => self.expr(e),
            Stmt::Take => Ok(()),
        }
    }

    fn expr(&self, e: &Expr) -> Result<(), Invalid> {
        self.known(e.ty)?;
        match &e.kind {
            ExprKind::Const(v) => self.constant(v, e.ty),
            ExprKind::Local(i) => self.local(*i, e.ty),
            ExprKind::State(var) | ExprKind::BaseValue(var) => self.state(*var, e.ty),
            ExprKind::Call { func, args } => {
                let Some(f) = self.p.functions.get(*func as usize) else {
                    return self.fail(Problem::Arguments);
                };
                self.ensure(f.result == e.ty, Problem::Arguments)?;
                self.args(args, &f.local_types[..f.params as usize])
            }
            ExprKind::Behavior { id, args, .. } => {
                self.is(e.ty, &Type::Behavior, Problem::Arguments)?;
                let Some(b) = self.p.behaviors.get(*id as usize) else {
                    return self.fail(Problem::Arguments);
                };
                self.args(args, &b.local_types[..b.params as usize])
            }
            ExprKind::CallValue { callee, args } => {
                self.expr(callee)?;
                args.iter().try_for_each(|a| self.expr(a))
            }
            ExprKind::Binary(op, l, r) => {
                match op {
                    BinOp::Eq | BinOp::Ne => self.ensure(l.ty == r.ty, Problem::Equality)?,
                    BinOp::In => self.ensure(
                        *self.p.types.get(r.ty) == Type::Set(l.ty),
                        Problem::Membership,
                    )?,
                    _ => {}
                }
                self.expr(l)?;
                self.expr(r)
            }
            ExprKind::Unary(op, x) => {
                let (operand_ok, result) = match op {
                    UnOp::Neg => (self.p.types.get(x.ty) == &Type::Int, Type::Int),
                    UnOp::Not => (self.p.types.get(x.ty) == &Type::Bool, Type::Bool),
                    UnOp::Size => (matches!(self.p.types.get(x.ty), Type::Set(_)), Type::Int),
                    UnOp::SourceOfKey => (self.p.types.get(x.ty) == &Type::Key, Type::Source),
                };
                self.ensure(operand_ok, Problem::Operator)?;
                self.is(e.ty, &result, Problem::Operator)?;
                self.expr(x)
            }
            ExprKind::Coerce(kind, x) => {
                let from = self.p.types.get(x.ty);
                let to = self.p.types.get(e.ty);
                let ok = match kind {
                    CoerceKind::IntentOf => {
                        matches!(from, Type::HostKey | Type::Modifier) && *to == Type::Intent
                    }
                    CoerceKind::OutputOf => {
                        matches!(from, Type::Intent | Type::Consumer) && *to == Type::Output
                    }
                    CoerceKind::BehaviorOf => *from == Type::Output && *to == Type::Behavior,
                    CoerceKind::SomeOf => *to == Type::Option(x.ty),
                };
                self.ensure(ok, Problem::Coercion)?;
                self.expr(x)
            }
            ExprKind::Field(x, i) => {
                let field = match self.p.types.get(x.ty) {
                    Type::Record { fields, .. } => fields.get(*i as usize).copied(),
                    _ => None,
                };
                self.ensure(field == Some(e.ty), Problem::Field)?;
                self.expr(x)
            }
            ExprKind::Record(_, es) | ExprKind::Variant(_, _, es) | ExprKind::Set(es) => {
                let want: Vec<TypeId> = match (&e.kind, self.p.types.get(e.ty)) {
                    (ExprKind::Record(..), Type::Record { fields, .. }) => fields.clone(),
                    (ExprKind::Variant(_, i, _), Type::Enum { variants, .. }) => {
                        variants.get(*i as usize).cloned().unwrap_or_default()
                    }
                    (ExprKind::Set(_), Type::Set(x)) => vec![*x; es.len()],
                    _ => return self.fail(Problem::Element),
                };
                self.ensure(want.len() == es.len(), Problem::Element)?;
                for (x, t) in es.iter().zip(want) {
                    self.ensure(x.ty == t, Problem::Element)?;
                    self.expr(x)?;
                }
                Ok(())
            }
            ExprKind::If(c, t, o) => {
                self.is(c.ty, &Type::Bool, Problem::Statement)?;
                self.ensure(t.ty == e.ty && o.ty == e.ty, Problem::Branch)?;
                self.expr(c)?;
                self.expr(t)?;
                self.expr(o)
            }
            ExprKind::Match(head, arms) => {
                self.expr(head)?;
                for arm in arms {
                    self.pattern(&arm.pattern, head.ty)?;
                    if let Some(g) = &arm.guard {
                        self.is(g.ty, &Type::Bool, Problem::Statement)?;
                        self.expr(g)?;
                    }
                    self.ensure(arm.body.ty == e.ty, Problem::Branch)?;
                    self.expr(&arm.body)?;
                }
                Ok(())
            }
            ExprKind::Block(stmts, tail) => {
                for s in stmts {
                    self.stmt(s)?;
                }
                match tail {
                    Some(t) => self.expr(t),
                    None => Ok(()),
                }
            }
            ExprKind::While(c, b) => {
                self.expr(c)?;
                self.expr(b)
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                self.local(*var, start.ty)?;
                self.expr(start)?;
                self.expr(end)?;
                self.expr(body)
            }
            // The variable holds an element of the set.
            ExprKind::ForIn { var, set, body, .. } => {
                let Type::Set(x) = self.p.types.get(set.ty) else {
                    return self.fail(Problem::Operator);
                };
                self.local(*var, *x)?;
                self.expr(set)?;
                self.expr(body)
            }
            ExprKind::Intent { key, add, suppress } => {
                self.expr(key)?;
                self.expr(add)?;
                self.expr(suppress)
            }
            ExprKind::Return(x) => {
                if let Some(r) = self.result {
                    self.ensure(x.ty == r, Problem::Return)?;
                }
                self.expr(x)
            }
            ExprKind::Host(_) | ExprKind::SelfSource => Ok(()),
        }
    }

    fn pattern(&self, pat: &Pattern, t: TypeId) -> Result<(), Invalid> {
        match (pat, self.p.types.get(t)) {
            (Pattern::Bind(i), _) => self.local(*i, t),
            (Pattern::Value(vt, v), _) => {
                self.ensure(*vt == t, Problem::Constant)?;
                self.constant(v, t)
            }
            (Pattern::Variant(_, i, ps), Type::Enum { variants, .. }) => {
                let fields = variants.get(*i as usize).map(|v| &v[..]).unwrap_or(&[]);
                for (q, f) in ps.iter().zip(fields) {
                    self.pattern(q, *f)?;
                }
                Ok(())
            }
            (Pattern::Record(_, ps), Type::Record { fields, .. }) => {
                for (q, f) in ps.iter().zip(fields) {
                    self.pattern(q, *f)?;
                }
                Ok(())
            }
            (Pattern::Some(q), Type::Option(x)) => self.pattern(q, *x),
            (Pattern::Or(ps), _) => ps.iter().try_for_each(|q| self.pattern(q, t)),
            // `Key(p)`: `p` is matched against the source's physical key.
            (Pattern::SourceOfKey(q), Type::Source) => {
                match self.p.types.list().iter().position(|x| *x == Type::Key) {
                    Some(key) => self.pattern(q, key as TypeId),
                    None if matches!(**q, Pattern::Wild) => Ok(()),
                    None => self.fail(Problem::Constant),
                }
            }
            (
                Pattern::Variant(..)
                | Pattern::Record(..)
                | Pattern::Some(_)
                | Pattern::SourceOfKey(_),
                _,
            ) => self.fail(Problem::Constant),
            _ => Ok(()),
        }
    }
}
