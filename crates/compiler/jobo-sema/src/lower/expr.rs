//! Lowering expressions, patterns and functions. Coercions (Rule 7.7)
//! become explicit `Coerce` nodes where an expression's type differs from
//! its site's.

use std::cell::RefCell;
use std::collections::HashMap;

use jobo_ir as ir;
use jobo_syntax::Span;
use jobo_syntax::ast::{
    Arg, AssignOp, BinOp, Block, Cell, Decl, DeclKind, Expr, ExprKind, Grid, KeymapForm, MatchBody,
    MatchItemKind, Part, PartKind, Pattern, PatternKind, PrefixOp, Stmt, TopItem,
};

use crate::builtins::{Constant, HOST_FIELDS, Limit, Vocab};
use crate::eval::{FnRef, Value};
use crate::features::Feature;
use crate::infer::{DeclTy, ParamTy};
use crate::lower::reach::{self, Callable, Index};
use crate::names::{DeclId, Entity, LocalId, TypeId};
use crate::program::Program;
use crate::types::Ty;
use crate::units::{UnitId, Units};

/// What every lowering context shares: the module being lowered (the
/// entry module, or a unit), and the numbers of every callable.
pub(crate) struct Names<'a, 'p> {
    pub p: &'a Program<'p>,
    /// The module's constants.
    pub consts: &'a HashMap<u32, Value>,
    /// The unit `p` is; `None` for the entry module.
    pub unit: Option<UnitId>,
    pub units: &'a Units,
    pub index: &'a Index,
    pub keys: u16,
    /// The IR's number of each shared state variable, by item (Rule
    /// 3.6); empty for a unit, whose state is not lowered.
    pub states: &'a HashMap<u32, u32>,
    /// The program's IR types, shared by every module lowered.
    pub types: &'a RefCell<ir::Types>,
    /// Where each behavior construction is, by its `site` number: the
    /// module (`None` for the entry module) and the span.
    pub sites: &'a RefCell<Vec<(Option<UnitId>, Span)>>,
}

/// An expression of IR type `ty`.
pub(crate) fn mk(ty: ir::TypeId, kind: ir::ExprKind) -> ir::Expr {
    ir::Expr { ty, kind }
}

impl Names<'_, '_> {
    /// The IR type of `t`, interned; `None` for a type no run-time value
    /// has (an error, an unresolved variable, `Firmware`).
    pub(crate) fn ir_type(&self, t: &Ty) -> Option<ir::TypeId> {
        let of = |id: crate::types::TyId| self.ir_type(self.p.types.get(id));
        let t = match t {
            Ty::Bool => ir::Type::Bool,
            Ty::Int => ir::Type::Int,
            Ty::Duration => ir::Type::Duration,
            Ty::Unit => ir::Type::Unit,
            Ty::HostKey => ir::Type::HostKey,
            Ty::Modifier => ir::Type::Modifier,
            Ty::ConsumerControl => ir::Type::Consumer,
            Ty::KeyIntent => ir::Type::Intent,
            Ty::Output => ir::Type::Output,
            Ty::HostLed => ir::Type::HostLed,
            Ty::PhysicalKey(_) => ir::Type::Key,
            Ty::InputSource(_) => ir::Type::Source,
            Ty::Half(_) => ir::Type::Half,
            Ty::Behavior => ir::Type::Behavior,
            Ty::Fn(..) => ir::Type::Function,
            Ty::Set(x) => ir::Type::Set(of(*x)?),
            Ty::Option(x) => ir::Type::Option(of(*x)?),
            Ty::Enum(d) => {
                let def = &self.p.info.defs[d.0 as usize];
                let mut variants = Vec::new();
                for v in &def.variants {
                    variants.push(v.iter().map(|x| of(*x)).collect::<Option<Vec<_>>>()?);
                }
                ir::Type::Enum {
                    id: self.type_number(*d),
                    variants,
                }
            }
            Ty::Record(d) => {
                let def = &self.p.info.defs[d.0 as usize];
                ir::Type::Record {
                    id: self.type_number(*d),
                    fields: def
                        .fields
                        .iter()
                        .map(|(_, x)| of(*x))
                        .collect::<Option<_>>()?,
                }
            }
            Ty::Firmware | Ty::Var(_) | Ty::Error => return None,
        };
        Some(self.types.borrow_mut().intern(t))
    }

    /// The IR type of `t`, or `()`'s for one no run-time value has.
    pub(crate) fn t(&self, t: &Ty) -> ir::TypeId {
        self.ir_type(t)
            .unwrap_or_else(|| self.types.borrow_mut().intern(ir::Type::Unit))
    }

    /// A new site number for a behavior construction at `span`.
    pub(crate) fn site(&self, span: Span) -> u32 {
        let mut sites = self.sites.borrow_mut();
        sites.push((self.unit, span));
        sites.len() as u32 - 1
    }

    /// The interned IR type `t`.
    pub(crate) fn it(&self, t: ir::Type) -> ir::TypeId {
        self.types.borrow_mut().intern(t)
    }

    /// The IR's number of the function (`false`) or behavior (`true`)
    /// declared as item `item` of this module.
    fn number(&self, behavior: bool, item: u32) -> Option<u32> {
        self.callable_number(
            behavior,
            Callable {
                unit: self.unit,
                item,
            },
        )
    }

    /// The IR's number of user type `t` of this module: program-wide,
    /// a mirror's being that of the type it stands for.
    pub(crate) fn type_number(&self, t: TypeId) -> u32 {
        let (unit, own) = match self.p.table.types[t.0 as usize].origin {
            Some(o) => (Some(o.unit), o.ty),
            None => (self.unit, t),
        };
        self.index.type_base.get(&unit).copied().unwrap_or(0) + own.0
    }

    /// The IR's number of function `i` of `table.imported[m]`.
    fn imported_function(&self, m: u32, i: u32) -> Option<u32> {
        let unit = self.units.of(self.p.table, m)?;
        self.callable_number(
            false,
            Callable {
                unit: Some(unit),
                item: i,
            },
        )
    }

    fn callable_number(&self, behavior: bool, c: Callable) -> Option<u32> {
        let list = if behavior {
            &self.index.behaviors
        } else {
            &self.index.funcs
        };
        list.get(&c).copied()
    }
}

/// Lowering one function or behavior: its local slots.
pub(crate) struct Lx<'c, 'a, 'p> {
    pub n: &'c Names<'a, 'p>,
    slots: HashMap<LocalId, u32>,
    pub next: u32,
    /// Each slot's IR type, where known.
    slot_types: Vec<Option<ir::TypeId>>,
    /// Where the lowering met something it does not handle (Rule 7.26),
    /// with what to call it.
    pub gaps: Vec<(Span, Feature)>,
    /// The construct being lowered: where a gap is.
    pub here: Span,
    /// The function's result type, the site of its `return`s.
    ret: Option<Ty>,
}

/// A function, a base block or a keymap declaration, as a function.
pub(crate) fn function(
    n: &Names,
    id: DeclId,
    d: &Decl,
) -> Result<ir::Function, Vec<(Span, Feature)>> {
    let mut lx = Lx::new(n);
    lx.here = d.span;
    // The names are the symbols' (`lower::lower`).
    let source = n.p.table.program_keyset.map(Ty::InputSource);
    let (_name, body, params, ret) = match &d.kind {
        DeclKind::Fn {
            name, params, body, ..
        } => {
            for q in params {
                lx.param(q.name.span);
            }
            let ret = match n.p.decl_ty(id) {
                Some(DeclTy::Callable { ret, .. }) => Some(n.p.types.get(*ret).clone()),
                _ => None,
            };
            lx.ret = ret.clone();
            let body = lx.block(body, ret.as_ref());
            (name, body, params.len() as u32, ret)
        }
        DeclKind::Base { name, param, body } | DeclKind::Layer { name, param, body } => {
            match param {
                Some(q) => lx.param(q.name.span),
                None => {
                    lx.fresh(source.as_ref().and_then(|t| n.ir_type(t)));
                }
            }
            // `Behavior` for a base block, `Option<Behavior>` for a layer
            // block (Rules 8.5, 8.6).
            let ret = match n.p.decl_ty(id) {
                Some(DeclTy::Callable { ret, .. }) => n.p.types.get(*ret).clone(),
                _ => Ty::Behavior,
            };
            let body = lx.entries(body, &ret);
            (name, body, 1, Some(ret))
        }
        DeclKind::Keymap { name, form } => match form {
            KeymapForm::Match { param, body } => {
                match param {
                    Some(q) => lx.param(q.name.span),
                    None => {
                        lx.fresh(source.as_ref().and_then(|t| n.ir_type(t)));
                    }
                }
                let body = lx.entries(body, &Ty::Behavior);
                (name, body, 1, Some(Ty::Behavior))
            }
            KeymapForm::Expr { params, value } => {
                for q in params {
                    lx.param(q.name.span);
                }
                let body = lx.at(value, Some(&Ty::Behavior));
                (name, body, params.len() as u32, Some(Ty::Behavior))
            }
        },
        _ => return Err(vec![(d.span, Feature::NotRun)]),
    };
    if !lx.gaps.is_empty() {
        return Err(lx.gaps);
    }
    let result = ret.map_or(body.ty, |r| n.t(&r));
    Ok(ir::Function {
        params,
        locals: lx.next,
        local_types: lx.local_types(),
        result,
        body,
    })
}

/// An anonymous function of the entry module, as a function (Rule
/// 7.13): its parameters take slots `0..k`, its locals follow.
pub(crate) fn anonymous(n: &Names, e: &Expr) -> Result<ir::Function, Vec<(Span, Feature)>> {
    let ExprKind::AnonFn { params, body, .. } = &e.kind else {
        return Err(vec![(e.span, Feature::NotRun)]);
    };
    let mut lx = Lx::new(n);
    lx.here = e.span;
    for q in params {
        lx.param(q.name.span);
    }
    let ret = match n.p.ty_at(e.span) {
        Some(Ty::Fn(_, r)) => Some(n.p.types.get(*r).clone()),
        _ => None,
    };
    lx.ret = ret.clone();
    let body = lx.block(body, ret.as_ref());
    if !lx.gaps.is_empty() {
        return Err(lx.gaps);
    }
    let result = ret.map_or(body.ty, |r| n.t(&r));
    Ok(ir::Function {
        params: params.len() as u32,
        locals: lx.next,
        local_types: lx.local_types(),
        result,
        body,
    })
}

impl<'c, 'a, 'p> Lx<'c, 'a, 'p> {
    pub(crate) fn new(n: &'c Names<'a, 'p>) -> Self {
        Lx {
            n,
            slots: HashMap::new(),
            next: 0,
            slot_types: Vec::new(),
            gaps: Vec::new(),
            here: Span::new(0, 0),
            ret: None,
        }
    }

    fn p(&self) -> &'a Program<'p> {
        self.n.p
    }

    /// The next slot, for the parameter declared at `span`.
    pub(crate) fn param(&mut self, span: jobo_syntax::Span) {
        if let Entity::Local(l) = self.p().entity(span) {
            self.slot(l);
        } else {
            self.fresh(None);
        }
    }

    pub(crate) fn slot(&mut self, l: LocalId) -> u32 {
        if let Some(&s) = self.slots.get(&l) {
            return s;
        }
        let ty = self
            .p()
            .typed
            .locals
            .get(&l)
            .and_then(|t| self.n.ir_type(self.p().types.get(*t)));
        let s = self.fresh(ty);
        self.slots.insert(l, s);
        s
    }

    /// A new slot of IR type `ty`, which no name refers to.
    pub(crate) fn fresh(&mut self, ty: Option<ir::TypeId>) -> u32 {
        let s = self.next;
        self.next += 1;
        self.slot_types.resize(s as usize, None);
        self.slot_types.push(ty);
        s
    }

    /// Each slot's IR type; `()`'s for one whose type is not known.
    pub(crate) fn local_types(&self) -> Vec<ir::TypeId> {
        let unit = self.n.it(ir::Type::Unit);
        (0..self.next as usize)
            .map(|i| self.slot_types.get(i).copied().flatten().unwrap_or(unit))
            .collect()
    }

    /// The IR type of the slot `s`.
    fn slot_ty(&self, s: u32) -> ir::TypeId {
        self.slot_types
            .get(s as usize)
            .copied()
            .flatten()
            .unwrap_or_else(|| self.n.it(ir::Type::Unit))
    }

    /// The IR type of shared state variable `n`.
    fn state_ty(&self, n: u32) -> ir::TypeId {
        let decl = self
            .n
            .states
            .iter()
            .find(|(_, v)| **v == n)
            .map(|(d, _)| DeclId(*d));
        match decl.and_then(|d| self.p().decl_ty(d)) {
            Some(DeclTy::Value(t)) => self.n.t(self.p().types.get(*t)),
            _ => self.n.it(ir::Type::Unit),
        }
    }

    /// The IR type of the source expression `e`.
    fn ty_ir(&self, e: &Expr) -> ir::TypeId {
        match self.ty(e) {
            Some(t) => self.n.t(&t),
            None => self.n.it(ir::Type::Unit),
        }
    }

    /// The IR's number of the state variable `e` names; a gap if it
    /// names none this lowering numbers.
    fn state_of(&mut self, e: &Expr) -> Option<u32> {
        let n = match (&e.kind, self.p().entity(e.span)) {
            (ExprKind::Name(_), Entity::State(d)) => self.n.states.get(&d.0).copied(),
            _ => None,
        };
        if n.is_none() {
            self.gap();
        }
        n
    }

    fn slot_of(&mut self, name: &jobo_syntax::ast::Name) -> u32 {
        match self.p().local(name) {
            Some(l) => self.slot(l),
            None => {
                self.gap();
                0
            }
        }
    }

    /// Notes a gap at the construct being lowered.
    pub(crate) fn gap(&mut self) {
        self.gap_as(Feature::NotRun);
    }

    fn gap_as(&mut self, feature: Feature) {
        let here = self.here;
        if !self.gaps.iter().any(|(s, _)| *s == here) {
            self.gaps.push((here, feature));
        }
    }

    fn give_up(&mut self) -> ir::Expr {
        self.gap();
        self.unit()
    }

    /// `()`.
    pub(crate) fn unit(&self) -> ir::Expr {
        mk(
            self.n.it(ir::Type::Unit),
            ir::ExprKind::Const(ir::Value::Unit),
        )
    }

    fn ty(&self, e: &Expr) -> Option<Ty> {
        self.p().ty_at(e.span).cloned()
    }

    /// `e` at a site of type `want`: coercions are made explicit.
    pub(crate) fn at(&mut self, e: &Expr, want: Option<&Ty>) -> ir::Expr {
        let outer = std::mem::replace(&mut self.here, e.span);
        let lowered = self.at_here(e, want);
        self.here = outer;
        lowered
    }

    fn at_here(&mut self, e: &Expr, want: Option<&Ty>) -> ir::Expr {
        match &e.kind {
            // The site reaches the branches and the block's value.
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let c = self.at(cond, Some(&Ty::Bool));
                let mut t = self.block(then, want);
                let mut o = match otherwise {
                    Some(o) => self.at(o, want),
                    None => self.unit(),
                };
                // A branch that returns has no value: the `if` has the
                // type of the other, or of its site.
                let ty = match (want, returns(&t), returns(&o)) {
                    (Some(w), _, _) => self.n.t(w),
                    (None, true, false) => o.ty,
                    _ => t.ty,
                };
                for b in [&mut t, &mut o] {
                    if returns(b) {
                        b.ty = ty;
                    }
                }
                mk(ty, ir::ExprKind::If(Box::new(c), Box::new(t), Box::new(o)))
            }
            ExprKind::Block(b) => self.block(b, want),
            ExprKind::Match { head, body } => {
                let head_ty = self.ty(head);
                let h = self.expr(head);
                let mut arms = self.arms(body, head_ty.as_ref(), want);
                let ty = match want {
                    Some(w) => self.n.t(w),
                    None => self.ty_ir(e),
                };
                // An arm that returns has no value (as in `if`).
                for arm in &mut arms {
                    if returns(&arm.body) {
                        arm.body.ty = ty;
                    }
                }
                mk(ty, ir::ExprKind::Match(Box::new(h), arms))
            }
            ExprKind::Call { callee, args }
                if matches!(self.p().entity(callee.span), Entity::Vocab(Vocab::Some))
                    && matches!(want, Some(Ty::Option(_)))
                    && args.len() == 1 =>
            {
                let Some(Ty::Option(t)) = want else {
                    unreachable!()
                };
                let inner = self.p().types.get(*t).clone();
                let x = self.at(&args[0].value, Some(&inner));
                let ty = self.n.it(ir::Type::Option(x.ty));
                mk(
                    ty,
                    ir::ExprKind::Coerce(ir::CoerceKind::SomeOf, Box::new(x)),
                )
            }
            _ => {
                let lowered = self.expr(e);
                // `bootloader(…)` and `reset()` have no type (Rule 6.9),
                // and the analysis records them at their site's: at a
                // site they stand for a behavior, which a layer block's
                // `Option<Behavior>` makes `Some` (Rule 8.4).
                let behavior = self.n.it(ir::Type::Behavior);
                let from = if lowered.ty == behavior {
                    Some(Ty::Behavior)
                } else {
                    self.ty(e)
                };
                match (from, want) {
                    (Some(from), Some(to)) => self.coerce(lowered, &from, to),
                    _ => lowered,
                }
            }
        }
    }

    /// Rule 7.7's (and 8.4's) coercions from `from` to `to`.
    pub(crate) fn coerce(&self, e: ir::Expr, from: &Ty, to: &Ty) -> ir::Expr {
        use ir::CoerceKind::*;
        let wrap = |k, e: ir::Expr| {
            let ty = self.n.it(match k {
                IntentOf => ir::Type::Intent,
                OutputOf => ir::Type::Output,
                BehaviorOf => ir::Type::Behavior,
                SomeOf => ir::Type::Option(e.ty),
            });
            mk(ty, ir::ExprKind::Coerce(k, Box::new(e)))
        };
        if from == to {
            return e;
        }
        match (from, to) {
            (Ty::Option(_), _) | (Ty::Error | Ty::Var(_), _) | (_, Ty::Error | Ty::Var(_)) => e,
            (_, Ty::Option(t)) => {
                let inner = self.p().types.get(*t).clone();
                wrap(SomeOf, self.coerce(e, from, &inner))
            }
            (Ty::HostKey | Ty::Modifier, Ty::KeyIntent) => wrap(IntentOf, e),
            (Ty::HostKey | Ty::Modifier, Ty::Output) => wrap(OutputOf, wrap(IntentOf, e)),
            (Ty::KeyIntent | Ty::ConsumerControl, Ty::Output) => wrap(OutputOf, e),
            (
                Ty::HostKey | Ty::Modifier | Ty::KeyIntent | Ty::ConsumerControl | Ty::Output,
                Ty::Behavior,
            ) => wrap(BehaviorOf, self.coerce(e, from, &Ty::Output)),
            _ => e,
        }
    }

    /// A block: its statements, and its last expression statement as
    /// its value (at the site `want`).
    pub(crate) fn block(&mut self, b: &Block, want: Option<&Ty>) -> ir::Expr {
        // A statement has no span of its own: a gap in one is the block's.
        let outer = std::mem::replace(&mut self.here, b.span);
        let mut stmts = Vec::new();
        let last = b.items.len().checked_sub(1);
        let mut tail = None;
        for (i, item) in b.items.iter().enumerate() {
            match &item.stmt {
                Stmt::Expr(e) if Some(i) == last => tail = Some(Box::new(self.at(e, want))),
                s => {
                    if let Some(st) = self.stmt(s) {
                        stmts.push(st);
                    }
                }
            }
        }
        self.here = outer;
        let ty = match &tail {
            Some(t) => t.ty,
            None => self.n.it(ir::Type::Unit),
        };
        mk(ty, ir::ExprKind::Block(stmts, tail))
    }

    /// A statement of a function body.
    pub(crate) fn stmt(&mut self, s: &Stmt) -> Option<ir::Stmt> {
        Some(match s {
            Stmt::Let { name, value, .. } => {
                let want = self
                    .p()
                    .local(name)
                    .and_then(|l| self.p().typed.locals.get(&l))
                    .map(|t| self.p().types.get(*t).clone());
                let v = self.at(value, want.as_ref());
                ir::Stmt::Let(self.slot_of(name), v)
            }
            Stmt::Assign { place, value, .. } => {
                let want = self.ty(place);
                let v = self.at(value, want.as_ref());
                if let ExprKind::Name(name) = &place.kind {
                    return Some(match self.p().entity(name.span) {
                        Entity::State(_) => ir::Stmt::Write(self.state_of(place)?, v),
                        _ => ir::Stmt::Assign(self.slot_of(name), v),
                    });
                }
                self.field_assign(place, v)?
            }
            Stmt::Scoped { place, op, value } => {
                let want = self.ty(place);
                let v = self.at(value, want.as_ref());
                let n = self.state_of(place)?;
                match op {
                    AssignOp::Set => ir::Stmt::Scoped(n, v),
                    AssignOp::Union => ir::Stmt::ScopedAdd(n, v),
                }
            }
            Stmt::Expr(e) => ir::Stmt::Eval(self.expr(e)),
            Stmt::Return(Some(e), _) => {
                let ret = self.ret.clone();
                let x = self.at(e, ret.as_ref());
                ir::Stmt::Eval(mk(
                    self.n.it(ir::Type::Unit),
                    ir::ExprKind::Return(Box::new(x)),
                ))
            }
            Stmt::Return(None, _) => {
                let x = self.unit();
                ir::Stmt::Eval(mk(x.ty, ir::ExprKind::Return(Box::new(x))))
            }
            Stmt::Elided(_) => return None,
            // Claims, taps and takes are the reaction's, wherever its code
            // runs them: in a behavior or in a function it calls.
            Stmt::Claim(e) => ir::Stmt::Claim(self.at(e, Some(&Ty::Output))),
            Stmt::End(e) => ir::Stmt::End(self.at(e, Some(&Ty::Output))),
            Stmt::Take(_) => ir::Stmt::Take,
            Stmt::Tap(e) => ir::Stmt::Tap(self.at(e, Some(&Ty::Output))),
            _ => {
                self.gap();
                return None;
            }
        })
    }

    /// `place := v` for a field `place`: the value first, then the
    /// variable, read once; the variable gets a copy with the field
    /// replaced (Rule 7.5). For shared state the copy is of the base
    /// value, since a plain write changes only that (Rule 6.7).
    fn field_assign(&mut self, place: &Expr, v: ir::Expr) -> Option<ir::Stmt> {
        let mut path = Vec::new();
        let Some(root) = self.field_path(place, &mut path) else {
            self.gap();
            return None;
        };
        let ExprKind::Name(name) = &root.kind else {
            self.gap();
            return None;
        };
        let state = match self.p().entity(name.span) {
            Entity::State(_) => Some(self.state_of(root)?),
            _ => None,
        };
        let read = match state {
            Some(n) => mk(self.state_ty(n), ir::ExprKind::BaseValue(n)),
            None => {
                let s = self.slot_of(name);
                mk(self.slot_ty(s), ir::ExprKind::Local(s))
            }
        };
        let value = self.fresh(Some(v.ty));
        let old = self.fresh(Some(read.ty));
        let new = self.rebuild(
            mk(read.ty, ir::ExprKind::Local(old)),
            &path,
            mk(v.ty, ir::ExprKind::Local(value)),
        );
        let set = match state {
            Some(n) => ir::Stmt::Write(n, new),
            None => ir::Stmt::Assign(self.slot_of(name), new),
        };
        Some(ir::Stmt::Eval(mk(
            self.n.it(ir::Type::Unit),
            ir::ExprKind::Block(
                vec![ir::Stmt::Let(value, v), ir::Stmt::Let(old, read), set],
                None,
            ),
        )))
    }

    /// The variable at the root of the place `place`, with the record
    /// types and field positions from it to `place`, in that order.
    fn field_path<'e>(
        &mut self,
        place: &'e Expr,
        path: &mut Vec<(TypeId, u32)>,
    ) -> Option<&'e Expr> {
        match &place.kind {
            ExprKind::Name(_) => Some(place),
            ExprKind::Field { expr, name } => {
                let root = self.field_path(expr, path)?;
                let Some(Ty::Record(t)) = self.ty(expr) else {
                    return None;
                };
                let at = self.p().info.defs[t.0 as usize]
                    .fields
                    .iter()
                    .position(|(f, _)| *f == name.text)?;
                path.push((t, at as u32));
                Some(root)
            }
            _ => None,
        }
    }

    /// `cur` with the field at the end of `path` replaced by `v`.
    fn rebuild(&self, cur: ir::Expr, path: &[(TypeId, u32)], v: ir::Expr) -> ir::Expr {
        let Some(&(t, at)) = path.first() else {
            return v;
        };
        let defs = self.p().info.defs[t.0 as usize].fields.clone();
        let fields = defs
            .iter()
            .enumerate()
            .map(|(i, (_, fty))| {
                let ty = self.n.t(self.p().types.get(*fty));
                let field = mk(ty, ir::ExprKind::Field(Box::new(cur.clone()), i as u32));
                if i as u32 == at {
                    self.rebuild(field, &path[1..], v.clone())
                } else {
                    field
                }
            })
            .collect();
        mk(cur.ty, ir::ExprKind::Record(self.n.type_number(t), fields))
    }

    /// A layer chain as Rule 8.7 defines it: from the last entry up,
    /// entry *i* is `match (if vᵢ in S { eᵢ } else { None }) { Some(x)
    /// => x; _ => Rᵢ₊₁ }`, with `eᵢ` at `Option<Behavior>`, so a behavior
    /// is made `Some` before the `match` (TV 8.42), and `over` at
    /// `Behavior`.
    fn chain(
        &mut self,
        head: &Expr,
        entries: &[(jobo_syntax::ast::Name, Expr)],
        over: &Expr,
    ) -> ir::Expr {
        let p = self.p();
        let set_ty = self.ty_ir(head);
        let elem_ty = match self.n.types.borrow().get(set_ty) {
            ir::Type::Set(e) => Some(*e),
            _ => None,
        };
        let layer = match self.ty(head) {
            Some(Ty::Set(elem)) => match p.types.get(elem) {
                Ty::Enum(t) => Some(self.n.type_number(*t)),
                _ => None,
            },
            _ => None,
        };
        let option = p.types.find(&Ty::Behavior).map(Ty::Option);
        let (Some(layer), Some(option), Some(elem_ty)) = (layer, option, elem_ty) else {
            return self.give_up();
        };
        let Some(set) = self.state_of(head) else {
            return self.unit();
        };
        let bool_ = self.n.it(ir::Type::Bool);
        let behavior = self.n.it(ir::Type::Behavior);
        let opt_behavior = self.n.it(ir::Type::Option(behavior));
        let mut rest = self.at(over, Some(&Ty::Behavior));
        for (name, value) in entries.iter().rev() {
            let Some(&v) = self.p().typed.layers.get(&name.span) else {
                return self.give_up();
            };
            let e = self.at(value, Some(&option));
            let guard = mk(
                bool_,
                ir::ExprKind::Binary(
                    ir::BinOp::In,
                    Box::new(mk(
                        elem_ty,
                        ir::ExprKind::Const(ir::Value::Variant(layer, v, Vec::new())),
                    )),
                    Box::new(mk(set_ty, ir::ExprKind::State(set))),
                ),
            );
            let tried = mk(
                opt_behavior,
                ir::ExprKind::If(
                    Box::new(guard),
                    Box::new(e),
                    Box::new(mk(
                        opt_behavior,
                        ir::ExprKind::Const(ir::Value::Option(None)),
                    )),
                ),
            );
            let slot = self.fresh(Some(behavior));
            rest = mk(
                behavior,
                ir::ExprKind::Match(
                    Box::new(tried),
                    vec![
                        ir::Arm {
                            pattern: ir::Pattern::Some(Box::new(ir::Pattern::Bind(slot))),
                            guard: None,
                            body: mk(behavior, ir::ExprKind::Local(slot)),
                        },
                        ir::Arm {
                            pattern: ir::Pattern::Wild,
                            guard: None,
                            body: rest,
                        },
                    ],
                ),
            );
        }
        rest
    }

    /// The branches of a keymap's or block's `match` on its first
    /// parameter, each at `want`, as a function body (Rules 8.1, 8.5,
    /// 8.6).
    fn entries(&mut self, body: &MatchBody, want: &Ty) -> ir::Expr {
        let head_ty = self.p().table.program_keyset.map(Ty::InputSource);
        let arms = self.arms(body, head_ty.as_ref(), Some(want));
        let head = mk(self.slot_ty(0), ir::ExprKind::Local(0));
        mk(self.n.t(want), ir::ExprKind::Match(Box::new(head), arms))
    }

    /// A `match`'s arms; grids stand for one arm per cell (Rule 8.3).
    pub(crate) fn arms(
        &mut self,
        body: &MatchBody,
        head: Option<&Ty>,
        want: Option<&Ty>,
    ) -> Vec<ir::Arm> {
        let mut arms = Vec::new();
        for item in &body.items {
            match &item.kind {
                MatchItemKind::Branch(b) => {
                    let pattern = self.pattern(&b.pattern, head);
                    let guard = b.guard.as_ref().map(|g| self.at(g, Some(&Ty::Bool)));
                    let body = match &b.body {
                        Stmt::Expr(e) => self.at(e, want),
                        s => {
                            let st = self.stmt(s);
                            mk(
                                self.n.it(ir::Type::Unit),
                                ir::ExprKind::Block(st.into_iter().collect(), None),
                            )
                        }
                    };
                    arms.push(ir::Arm {
                        pattern,
                        guard,
                        body,
                    });
                }
                MatchItemKind::Grid(g) => {
                    let source = matches!(head, Some(Ty::InputSource(_)));
                    let key_ty = match head {
                        Some(h) => self.n.t(h),
                        None => self.n.it(ir::Type::Unit),
                    };
                    for (key, cell) in self.grid(g) {
                        let pattern = if source {
                            ir::Pattern::SourceKey(key)
                        } else {
                            ir::Pattern::Value(key_ty, ir::Value::Key(key))
                        };
                        let body = self.at(cell, want);
                        arms.push(ir::Arm {
                            pattern,
                            guard: None,
                            body,
                        });
                    }
                }
                MatchItemKind::Elided(_) => self.gap(),
            }
        }
        arms
    }

    /// A grid's cells with the keys at their places in the layout (the
    /// shape was checked, Rule 8.3).
    fn grid<'g>(&mut self, g: &'g Grid) -> Vec<(u16, &'g Expr)> {
        let p = self.p();
        // Outside the entry module a grid has no layout (Rule 10.8): an
        // error of that module, which is lowered all the same.
        let Some(ks) = p
            .table
            .program_keyset
            .filter(|k| !p.table.keysets[k.0 as usize].opaque)
        else {
            self.gap();
            return Vec::new();
        };
        let info = &p.table.keysets[ks.0 as usize];
        let parts: &[Part] = match &p.module.items[info.decl.0 as usize] {
            TopItem::Decl(d) => match &d.kind {
                DeclKind::Hardware { parts, .. } | DeclKind::Keyset { parts, .. } => parts,
                _ => &[],
            },
            _ => &[],
        };
        let layout = parts.iter().find_map(|part| match &part.kind {
            PartKind::Section {
                name,
                second,
                parts,
            } if name.text == "layout"
                && g.name
                    .as_ref()
                    .is_none_or(|n| second.as_ref().is_some_and(|s| s.text == n.text)) =>
            {
                Some(parts)
            }
            _ => None,
        });
        let Some(layout) = layout else {
            self.gap();
            return Vec::new();
        };
        let rows = layout.iter().filter_map(|part| match &part.kind {
            PartKind::Row(cells) => Some(cells),
            _ => None,
        });
        let mut out = Vec::new();
        for (layout_row, grid_row) in rows.zip(&g.rows) {
            for (l, c) in layout_row.iter().zip(grid_row) {
                if let (Cell::Expr(l), Cell::Expr(c)) = (l, c)
                    && let ExprKind::Name(n) = &l.kind
                    && let Some(i) = info.keys.iter().position(|k| k.text == n.text)
                {
                    out.push((i as u16, c));
                }
            }
        }
        out
    }

    /// An expression, without a site.
    pub(crate) fn expr(&mut self, e: &Expr) -> ir::Expr {
        let outer = std::mem::replace(&mut self.here, e.span);
        let lowered = self.expr_here(e);
        self.here = outer;
        lowered
    }

    fn expr_here(&mut self, e: &Expr) -> ir::Expr {
        let p = self.p();
        let ty = self.ty_ir(e);
        let n = self.n;
        match &e.kind {
            ExprKind::Int(i) => mk(
                n.it(ir::Type::Int),
                ir::ExprKind::Const(ir::Value::Int(i32::try_from(*i).unwrap_or(i32::MAX))),
            ),
            ExprKind::Duration(d) => mk(
                n.it(ir::Type::Duration),
                ir::ExprKind::Const(ir::Value::Duration(*d)),
            ),
            ExprKind::Bool(b) => mk(
                n.it(ir::Type::Bool),
                ir::ExprKind::Const(ir::Value::Bool(*b)),
            ),
            ExprKind::Unit => self.unit(),
            ExprKind::SelfValue => mk(n.it(ir::Type::Source), ir::ExprKind::SelfSource),
            ExprKind::Name(_) => self.name(e.span),
            ExprKind::Chain {
                head,
                entries,
                over,
            } => self.chain(head, entries, over),
            ExprKind::Field { expr, name } => {
                if p.res.entities.contains_key(&e.span) {
                    return self.name(e.span);
                }
                match p.entity(expr.span) {
                    Entity::Vocab(Vocab::Host) => {
                        let bool_ = n.it(ir::Type::Bool);
                        match HOST_FIELDS.iter().position(|f| *f == name.text) {
                            Some(5) => mk(bool_, ir::ExprKind::Host(ir::HostRead::Suspended)),
                            Some(i) => mk(bool_, ir::ExprKind::Host(ir::HostRead::Led(i as u8))),
                            None => self.give_up(),
                        }
                    }
                    Entity::Encoder(_, i) => {
                        let ccw = u16::from(name.text == "ccw");
                        mk(
                            n.it(ir::Type::Source),
                            ir::ExprKind::Const(ir::Value::Source(n.keys + 2 * i as u16 + ccw)),
                        )
                    }
                    _ => match self.ty(expr) {
                        Some(Ty::Record(t)) => {
                            let fields = &p.info.defs[t.0 as usize].fields;
                            match fields.iter().position(|(f, _)| *f == name.text) {
                                Some(i) => {
                                    let x = self.expr(expr);
                                    mk(ty, ir::ExprKind::Field(Box::new(x), i as u32))
                                }
                                None => self.give_up(),
                            }
                        }
                        _ => self.give_up(),
                    },
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let intent = matches!(self.ty(e), Some(Ty::KeyIntent)) && *op == BinOp::Add;
                let side = |lx: &mut Self, x: &Expr| {
                    if intent {
                        lx.at(x, Some(&Ty::KeyIntent))
                    } else {
                        lx.expr(x)
                    }
                };
                let l = side(self, lhs);
                let r = side(self, rhs);
                mk(ty, ir::ExprKind::Binary(bin(*op), Box::new(l), Box::new(r)))
            }
            ExprKind::Prefix { op, expr } => {
                let op = match op {
                    PrefixOp::Neg => ir::UnOp::Neg,
                    PrefixOp::Not => ir::UnOp::Not,
                };
                let x = self.expr(expr);
                mk(ty, ir::ExprKind::Unary(op, Box::new(x)))
            }
            ExprKind::Call { callee, args } => self.call(e, callee, args),
            // A function value (Rule 7.13): its function's number.
            ExprKind::AnonFn { .. } => match self.n.index.anons.get(&(self.n.unit, e.span.start)) {
                Some(&f) => mk(
                    n.it(ir::Type::Function),
                    ir::ExprKind::Const(ir::Value::Function(f)),
                ),
                None => self.give_up(),
            },
            ExprKind::Set(es) => {
                let elem = match self.ty(e) {
                    Some(Ty::Set(t)) => Some(p.types.get(t).clone()),
                    _ => None,
                };
                let es = es.iter().map(|x| self.at(x, elem.as_ref())).collect();
                mk(ty, ir::ExprKind::Set(es))
            }
            ExprKind::Record { fields, .. } => {
                let Some(Ty::Record(t)) = self.ty(e) else {
                    return self.give_up();
                };
                let defs = p.info.defs[t.0 as usize].fields.clone();
                let mut vals = Vec::new();
                for (f, fty) in &defs {
                    match fields.iter().find(|(l, _)| l.text == *f) {
                        Some((_, x)) => {
                            let want = p.types.get(*fty).clone();
                            vals.push(self.at(x, Some(&want)));
                        }
                        None => return self.give_up(),
                    }
                }
                mk(ty, ir::ExprKind::Record(n.type_number(t), vals))
            }
            ExprKind::Block(_) | ExprKind::If { .. } | ExprKind::Match { .. } => self.at(e, None),
            ExprKind::While { cond, body } => {
                let c = self.at(cond, Some(&Ty::Bool));
                let b = self.block(body, None);
                mk(
                    n.it(ir::Type::Unit),
                    ir::ExprKind::While(Box::new(c), Box::new(b)),
                )
            }
            ExprKind::For {
                var,
                start,
                end: Some(end),
                body,
            } => {
                let v = self.slot_of(var);
                let s = self.expr(start);
                let t = self.expr(end);
                let b = self.block(body, None);
                mk(
                    n.it(ir::Type::Unit),
                    ir::ExprKind::For {
                        var: v,
                        start: Box::new(s),
                        end: Box::new(t),
                        body: Box::new(b),
                        site: n.site(e.span),
                    },
                )
            }
            // Over a set (Rule 7.16).
            ExprKind::For {
                var,
                start: set,
                end: None,
                body,
            } => {
                let v = self.slot_of(var);
                let s = self.expr(set);
                let b = self.block(body, None);
                mk(
                    n.it(ir::Type::Unit),
                    ir::ExprKind::ForIn {
                        var: v,
                        set: Box::new(s),
                        body: Box::new(b),
                        site: n.site(e.span),
                    },
                )
            }
            _ => self.give_up(),
        }
    }

    /// A name, or a qualified name, as a value.
    fn name(&mut self, span: jobo_syntax::Span) -> ir::Expr {
        let p = self.p();
        let n = self.n;
        let here = match p.ty_at(span) {
            Some(t) => n.t(t),
            None => n.it(ir::Type::Unit),
        };
        // A constant typed as the evaluator gives it, or else as the
        // name is.
        let constant = |v: ir::Value| {
            let ty = value_ty(&v).map_or(here, |t| n.t(&t));
            mk(ty, ir::ExprKind::Const(v))
        };
        match p.entity(span) {
            Entity::Local(l) => {
                let s = self.slot(l);
                mk(self.slot_ty(s), ir::ExprKind::Local(s))
            }
            Entity::Const(d) => match n.consts.get(&d.0).and_then(|v| value(v, n)) {
                Some(v) => {
                    let declared = match p.decl_ty(d) {
                        Some(DeclTy::Value(t)) => Some(p.types.get(*t).clone()),
                        _ => None,
                    };
                    match (value_ty(&v), declared) {
                        (Some(from), Some(to)) => self.coerce(constant(v), &from, &to),
                        _ => constant(v),
                    }
                }
                None => self.give_up(),
            },
            Entity::Variant(t, i) => constant(ir::Value::Variant(n.type_number(t), i, Vec::new())),
            Entity::Fn(d) => match n.number(false, d.0) {
                Some(f) => mk(
                    n.it(ir::Type::Function),
                    ir::ExprKind::Const(ir::Value::Function(f)),
                ),
                None => self.give_up(),
            },
            Entity::State(d) => match n.states.get(&d.0) {
                Some(v) => mk(self.state_ty(*v), ir::ExprKind::State(*v)),
                None => self.give_up(),
            },
            Entity::Constant(c) => constant(self::constant(c)),
            Entity::Limit(l) => constant(match l {
                Limit::IntMin => ir::Value::Int(i32::MIN),
                Limit::IntMax => ir::Value::Int(i32::MAX),
                Limit::DurationMax => ir::Value::Duration(ir::arith::DURATION_MAX),
            }),
            Entity::Key(_, i) => mk(
                n.it(ir::Type::Key),
                ir::ExprKind::Const(ir::Value::Key(i as u16)),
            ),
            Entity::Vocab(Vocab::None) => mk(here, ir::ExprKind::Const(ir::Value::Option(None))),
            // A function name is a value (Rule 7.13).
            Entity::Imported(m, i)
                if matches!(
                    p.table.imported[m as usize].decl(i).map(|d| &d.kind),
                    Some(DeclKind::Fn { .. })
                ) =>
            {
                match n.imported_function(m, i) {
                    Some(f) => mk(
                        n.it(ir::Type::Function),
                        ir::ExprKind::Const(ir::Value::Function(f)),
                    ),
                    None => {
                        self.gap_as(Feature::Imported);
                        self.unit()
                    }
                }
            }
            Entity::Imported(m, i) => match self.imported_const(m, i) {
                Some((v, Some(to))) => match value_ty(&v) {
                    Some(from) => self.coerce(constant(v), &from, &to),
                    None => constant(v),
                },
                Some((v, None)) => constant(v),
                // A library constant with an error is reported where it
                // is used (Rule 9.1).
                None => {
                    self.gap_as(Feature::Imported);
                    self.unit()
                }
            },
            _ => self.give_up(),
        }
    }

    /// The value of imported constant `i` of module `m`, from the unit
    /// that declares it, with its declared type if it is a scalar one.
    fn imported_const(&self, m: u32, i: u32) -> Option<(ir::Value, Option<Ty>)> {
        let u = self.n.units.of(self.p().table, m)?;
        let unit = &self.n.units.list[u.0 as usize];
        if unit.has_error_in(unit.module.decl(i)?.span) {
            return None;
        }
        let view = unit.checked.view(&unit.module.tree);
        // Its value in its own module's numbering, which is
        // program-wide.
        let own = Names {
            p: &view,
            consts: &unit.consts,
            unit: Some(u),
            units: self.n.units,
            index: self.n.index,
            keys: self.n.keys,
            states: self.n.states,
            types: self.n.types,
            sites: self.n.sites,
        };
        let v = value(unit.consts.get(&i)?, &own)?;
        let declared = match view.decl_ty(DeclId(i)) {
            Some(DeclTy::Value(t)) => Some(view.types.get(*t).clone()),
            _ => None,
        };
        // A type of the unit's own (a user type, an option or a set)
        // means nothing in this module's types.
        let declared = declared.filter(|t| {
            matches!(
                t,
                Ty::Int
                    | Ty::Duration
                    | Ty::Bool
                    | Ty::HostKey
                    | Ty::Modifier
                    | Ty::ConsumerControl
                    | Ty::KeyIntent
                    | Ty::Output
            )
        });
        Some((v, declared))
    }

    fn call(&mut self, e: &Expr, callee: &Expr, args: &[Arg]) -> ir::Expr {
        let p = self.p();
        let ty = self.ty_ir(e);
        let n = self.n;
        let named = match &callee.kind {
            ExprKind::Name(_) => !matches!(
                p.entity(callee.span),
                Entity::Local(_) | Entity::Const(_) | Entity::State(_)
            ),
            ExprKind::Field { .. } => p.res.entities.contains_key(&callee.span),
            _ => false,
        };
        if !named {
            return self.call_value(callee, args);
        }
        match p.entity(callee.span) {
            Entity::Fn(d) | Entity::Block(d) | Entity::Keymap(d) => {
                let Some(func) = self.n.number(false, d.0) else {
                    return self.give_up();
                };
                let Some(args) = self.arguments(p.decl_ty(d), args) else {
                    return self.give_up();
                };
                mk(ty, ir::ExprKind::Call { func, args })
            }
            Entity::Behavior(d) => {
                let Some(id) = self.n.number(true, d.0) else {
                    return self.give_up();
                };
                let Some(args) = self.arguments(p.decl_ty(d), args) else {
                    return self.give_up();
                };
                let site = n.site(e.span);
                mk(
                    n.it(ir::Type::Behavior),
                    ir::ExprKind::Behavior { id, args, site },
                )
            }
            Entity::Imported(m, i) => {
                let Some(u) = self.n.units.of(p.table, m) else {
                    return self.give_up();
                };
                let Some(behavior) = reach::kind(self.n.units, u, i) else {
                    return self.give_up();
                };
                let c = Callable {
                    unit: Some(u),
                    item: i,
                };
                let Some(n) = self.n.callable_number(behavior, c) else {
                    return self.give_up();
                };
                let Some(args) = self.arguments(p.imported_ty(m, i), args) else {
                    return self.give_up();
                };
                if behavior {
                    let site = self.n.site(e.span);
                    mk(
                        self.n.it(ir::Type::Behavior),
                        ir::ExprKind::Behavior { id: n, args, site },
                    )
                } else {
                    mk(ty, ir::ExprKind::Call { func: n, args })
                }
            }
            Entity::Variant(t, i) => {
                let tys = p.info.defs[t.0 as usize].variants[i as usize].clone();
                let vals = args
                    .iter()
                    .zip(&tys)
                    .map(|(a, ty)| {
                        let want = p.types.get(*ty).clone();
                        self.at(&a.value, Some(&want))
                    })
                    .collect();
                mk(ty, ir::ExprKind::Variant(n.type_number(t), i, vals))
            }
            Entity::Vocab(v) => {
                let first = args.first().map(|a| &a.value);
                match (v, first) {
                    (Vocab::Some, Some(x)) => {
                        let inner = self.expr(x);
                        let ty = n.it(ir::Type::Option(inner.ty));
                        mk(
                            ty,
                            ir::ExprKind::Coerce(ir::CoerceKind::SomeOf, Box::new(inner)),
                        )
                    }
                    (Vocab::Kb | Vocab::Consumer, Some(x)) => self.at(x, Some(&Ty::Output)),
                    (Vocab::Key, Some(x)) => {
                        let x = self.expr(x);
                        mk(
                            n.it(ir::Type::Source),
                            ir::ExprKind::Unary(ir::UnOp::SourceOfKey, Box::new(x)),
                        )
                    }
                    (Vocab::BaseValue, Some(x)) => match self.state_of(x) {
                        Some(v) => mk(self.state_ty(v), ir::ExprKind::BaseValue(v)),
                        None => self.unit(),
                    },
                    (Vocab::Size, Some(x)) => {
                        let x = self.expr(x);
                        mk(
                            n.it(ir::Type::Int),
                            ir::ExprKind::Unary(ir::UnOp::Size, Box::new(x)),
                        )
                    }
                    (Vocab::Intent, _) => {
                        let host_key = n.it(ir::Type::HostKey);
                        let modifier = n.it(ir::Type::Modifier);
                        let key_ty = n.it(ir::Type::Option(host_key));
                        let mods = n.it(ir::Type::Set(modifier));
                        let mut key = mk(key_ty, ir::ExprKind::Const(ir::Value::Option(None)));
                        let mut add = mk(mods, ir::ExprKind::Const(ir::Value::Set(Vec::new())));
                        let mut suppress =
                            mk(mods, ir::ExprKind::Const(ir::Value::Set(Vec::new())));
                        for (i, a) in args.iter().enumerate() {
                            match (i, a.label.as_ref().map(|l| l.text.as_str())) {
                                (0, None) => {
                                    let ty = self.ty(&a.value);
                                    let lowered = self.expr(&a.value);
                                    key = match ty {
                                        Some(Ty::Option(_)) | None => lowered,
                                        Some(_) => mk(
                                            key_ty,
                                            ir::ExprKind::Coerce(
                                                ir::CoerceKind::SomeOf,
                                                Box::new(lowered),
                                            ),
                                        ),
                                    };
                                }
                                (_, Some("add")) => add = self.expr(&a.value),
                                (_, Some("suppress")) => suppress = self.expr(&a.value),
                                _ => return self.give_up(),
                            }
                        }
                        mk(
                            n.it(ir::Type::Intent),
                            ir::ExprKind::Intent {
                                key: Box::new(key),
                                add: Box::new(add),
                                suppress: Box::new(suppress),
                            },
                        )
                    }
                    (Vocab::Bootloader, None) => mk(
                        n.it(ir::Type::Behavior),
                        ir::ExprKind::Const(ir::Value::Behavior(ir::BehaviorValue::Bootloader)),
                    ),
                    (Vocab::Reset, None) => mk(
                        n.it(ir::Type::Behavior),
                        ir::ExprKind::Const(ir::Value::Behavior(ir::BehaviorValue::Reset)),
                    ),
                    _ => {
                        let _ = e;
                        self.give_up()
                    }
                }
            }
            _ => self.give_up(),
        }
    }

    /// A call through a value of function type (Rule 7.13): positional
    /// arguments, each at its parameter's type.
    fn call_value(&mut self, callee: &Expr, args: &[Arg]) -> ir::Expr {
        let p = self.p();
        let Some(Ty::Fn(params, ret)) = self.ty(callee) else {
            return self.give_up();
        };
        let ty = self.n.t(p.types.get(ret));
        if params.len() != args.len() {
            return self.give_up();
        }
        let f = self.expr(callee);
        let args = args
            .iter()
            .zip(&params)
            .map(|(a, t)| {
                let want = p.types.get(*t).clone();
                self.at(&a.value, Some(&want))
            })
            .collect();
        mk(
            ty,
            ir::ExprKind::CallValue {
                callee: Box::new(f),
                args,
            },
        )
    }

    /// The arguments of a call of a callable whose type is `ty`, in
    /// parameter order, each at its parameter's type (Rule 11.12:
    /// positional first, then named).
    fn arguments(&mut self, ty: Option<&DeclTy>, args: &[Arg]) -> Option<Vec<ir::Expr>> {
        let p = self.p();
        let Some(DeclTy::Callable { params, .. }) = ty else {
            return None;
        };
        let params: Vec<ParamTy> = params.clone();
        let mut slots: Vec<Option<ir::Expr>> = vec![None; params.len()];
        let mut next = 0;
        for a in args {
            let i = match &a.label {
                None => {
                    next += 1;
                    next - 1
                }
                Some(l) => params.iter().position(|q| q.label == l.text)?,
            };
            let want = p.types.get(params.get(i)?.ty).clone();
            *slots.get_mut(i)? = Some(self.at(&a.value, Some(&want)));
        }
        slots.into_iter().collect()
    }

    /// A pattern on a value of type `head`.
    pub(crate) fn pattern(&mut self, pat: &Pattern, head: Option<&Ty>) -> ir::Pattern {
        let outer = std::mem::replace(&mut self.here, pat.span);
        let lowered = self.pattern_here(pat, head);
        self.here = outer;
        lowered
    }

    fn pattern_here(&mut self, pat: &Pattern, head: Option<&Ty>) -> ir::Pattern {
        let p = self.p();
        // A value pattern's type is the matched value's.
        let vt = match head {
            Some(h) => self.n.t(h),
            None => self.n.it(ir::Type::Unit),
        };
        match &pat.kind {
            PatternKind::Wildcard => ir::Pattern::Wild,
            PatternKind::Bind(name) => ir::Pattern::Bind(self.slot_of(name)),
            PatternKind::Int(n) => {
                ir::Pattern::Value(vt, ir::Value::Int(i32::try_from(*n).unwrap_or(i32::MAX)))
            }
            PatternKind::Duration(d) => ir::Pattern::Value(vt, ir::Value::Duration(*d)),
            PatternKind::Bool(b) => ir::Pattern::Value(vt, ir::Value::Bool(*b)),
            PatternKind::Unit => ir::Pattern::Value(vt, ir::Value::Unit),
            PatternKind::Or(ps) => {
                ir::Pattern::Or(ps.iter().map(|q| self.pattern(q, head)).collect())
            }
            PatternKind::Record { fields, .. } => {
                let Some(Ty::Record(t)) = head else {
                    self.gap();
                    return ir::Pattern::Wild;
                };
                let defs = p.info.defs[t.0 as usize].fields.clone();
                let subs = defs
                    .iter()
                    .map(|(f, fty)| match fields.iter().find(|(l, _)| l.text == *f) {
                        Some((_, Some(q))) => {
                            let ty = p.types.get(*fty).clone();
                            self.pattern(q, Some(&ty))
                        }
                        Some((l, None)) => ir::Pattern::Bind(self.slot_of(l)),
                        None => ir::Pattern::Wild,
                    })
                    .collect();
                ir::Pattern::Record(self.n.type_number(*t), subs)
            }
            PatternKind::Path { path, args } => {
                let none: &[Pattern] = &[];
                let args = args.as_deref().unwrap_or(none);
                match p.entity(pat.span) {
                    Entity::Variant(t, i) => {
                        let tys = p.info.defs[t.0 as usize].variants[i as usize].clone();
                        let subs = tys
                            .iter()
                            .enumerate()
                            .map(|(j, ty)| match args.get(j) {
                                Some(a) => {
                                    let ty = p.types.get(*ty).clone();
                                    self.pattern(a, Some(&ty))
                                }
                                None => ir::Pattern::Wild,
                            })
                            .collect();
                        ir::Pattern::Variant(self.n.type_number(t), i, subs)
                    }
                    Entity::Key(_, i) => match head {
                        Some(Ty::InputSource(_)) => ir::Pattern::SourceKey(i as u16),
                        _ => ir::Pattern::Value(vt, ir::Value::Key(i as u16)),
                    },
                    Entity::Encoder(_, e) => {
                        let at = |ccw: u16| {
                            ir::Pattern::Value(
                                vt,
                                ir::Value::Source(self.n.keys + 2 * e as u16 + ccw),
                            )
                        };
                        match path.last().map(|n| n.text.as_str()) {
                            Some("cw") => at(0),
                            Some("ccw") => at(1),
                            _ => ir::Pattern::Or(vec![at(0), at(1)]),
                        }
                    }
                    Entity::Constant(c) => ir::Pattern::Value(vt, constant(c)),
                    Entity::Const(d) => {
                        match self.n.consts.get(&d.0).and_then(|v| value(v, self.n)) {
                            Some(v) => ir::Pattern::Value(vt, v),
                            None => {
                                self.gap();
                                ir::Pattern::Wild
                            }
                        }
                    }
                    Entity::Imported(m, i) => match self.imported_const(m, i) {
                        Some((v, _)) => ir::Pattern::Value(vt, v),
                        None => {
                            self.gap();
                            ir::Pattern::Wild
                        }
                    },
                    Entity::Vocab(Vocab::None) => ir::Pattern::None,
                    // `Key(p)` over an input source (Rule 7.19).
                    Entity::Vocab(Vocab::Key) => {
                        let key = match head {
                            Some(Ty::InputSource(k)) => Some(Ty::PhysicalKey(*k)),
                            _ => None,
                        };
                        let sub = match args.first() {
                            Some(a) => self.pattern(a, key.as_ref()),
                            None => ir::Pattern::Wild,
                        };
                        ir::Pattern::SourceOfKey(Box::new(sub))
                    }
                    Entity::Vocab(Vocab::Some) => {
                        let inner = match head {
                            Some(Ty::Option(t)) => Some(p.types.get(*t).clone()),
                            _ => None,
                        };
                        match args.first() {
                            Some(a) => ir::Pattern::Some(Box::new(self.pattern(a, inner.as_ref()))),
                            None => ir::Pattern::Some(Box::new(ir::Pattern::Wild)),
                        }
                    }
                    _ => {
                        self.gap();
                        ir::Pattern::Wild
                    }
                }
            }
            PatternKind::Elided | PatternKind::Error => {
                self.gap();
                ir::Pattern::Wild
            }
        }
    }
}

fn bin(op: BinOp) -> ir::BinOp {
    use ir::BinOp as B;
    match op {
        BinOp::Or => B::Or,
        BinOp::And => B::And,
        BinOp::Eq => B::Eq,
        BinOp::Ne => B::Ne,
        BinOp::Lt => B::Lt,
        BinOp::Le => B::Le,
        BinOp::Gt => B::Gt,
        BinOp::Ge => B::Ge,
        BinOp::In => B::In,
        BinOp::Union => B::Union,
        BinOp::Inter => B::Inter,
        BinOp::Add => B::Add,
        BinOp::Sub => B::Sub,
        BinOp::Mul => B::Mul,
        BinOp::Div => B::Div,
        BinOp::Rem => B::Rem,
    }
}

/// A built-in constant (Rule 7.3) as a value.
fn constant(c: Constant) -> ir::Value {
    match c {
        Constant::HostKey(k) => ir::Value::HostKey(k as u8),
        Constant::Modifier(m) => ir::Value::Modifier(m),
        Constant::Consumer(c) => ir::Value::Consumer(u16::from(c)),
        Constant::HostLed(l) => ir::Value::HostLed(l),
    }
}

/// A compile-time value as a run-time one; `None` for a behavior, whose
/// structure only the evaluator knows.
pub(crate) fn value(v: &Value, n: &Names) -> Option<ir::Value> {
    Some(match v {
        Value::Int(i) => ir::Value::Int(*i),
        Value::Duration(d) => ir::Value::Duration(*d),
        Value::Bool(b) => ir::Value::Bool(*b),
        Value::Unit => ir::Value::Unit,
        Value::HostKey(k) => ir::Value::HostKey(*k as u8),
        Value::Modifier(m) => ir::Value::Modifier(*m),
        Value::Consumer(c) => ir::Value::Consumer(u16::from(*c)),
        Value::HostLed(l) => ir::Value::HostLed(*l),
        Value::KeyIntent { key, add, suppress } => ir::Value::Intent {
            key: key.map(|k| k as u8),
            add: *add,
            suppress: *suppress,
        },
        Value::Output(inner) => ir::Value::Output(match value(inner, n)? {
            ir::Value::Intent { key, add, suppress } => {
                ir::OutputItem::Intent { key, add, suppress }
            }
            ir::Value::HostKey(k) => ir::OutputItem::Intent {
                key: Some(k),
                add: 0,
                suppress: 0,
            },
            ir::Value::Modifier(m) => ir::OutputItem::Intent {
                key: None,
                add: 1 << m,
                suppress: 0,
            },
            ir::Value::Consumer(c) => ir::OutputItem::Consumer(c),
            _ => return None,
        }),
        Value::Variant(t, i, vs) => ir::Value::Variant(
            n.type_number(*t),
            *i,
            vs.iter().map(|x| value(x, n)).collect::<Option<_>>()?,
        ),
        Value::Record(t, vs) => ir::Value::Record(
            n.type_number(*t),
            vs.iter().map(|x| value(x, n)).collect::<Option<_>>()?,
        ),
        Value::Set(vs) => ir::Value::Set(vs.iter().map(|x| value(x, n)).collect::<Option<_>>()?),
        Value::Option(o) => ir::Value::Option(match o {
            Some(x) => Some(Box::new(value(x, n)?)),
            None => None,
        }),
        Value::Key(_, i) => ir::Value::Key(*i as u16),
        Value::SourceKey(_, i) => ir::Value::Source(*i as u16),
        Value::SourceStep(_, e, cw) => ir::Value::Source(n.keys + 2 * *e as u16 + u16::from(!cw)),
        // Function values are program-wide (Rule 7.13).
        Value::Function(FnRef::Decl(f)) => ir::Value::Function(n.callable_number(
            false,
            Callable {
                unit: f.unit,
                item: f.item,
            },
        )?),
        Value::Function(FnRef::Anon { unit, start }) => {
            ir::Value::Function(*n.index.anons.get(&(*unit, *start))?)
        }
        Value::Behavior => return None,
    })
}

/// The type a scalar run-time value has as the evaluator gives it, for
/// coercing a constant to its declared type.
pub(crate) fn value_ty(v: &ir::Value) -> Option<Ty> {
    Some(match v {
        ir::Value::Int(_) => Ty::Int,
        ir::Value::Duration(_) => Ty::Duration,
        ir::Value::Bool(_) => Ty::Bool,
        ir::Value::HostKey(_) => Ty::HostKey,
        ir::Value::Modifier(_) => Ty::Modifier,
        ir::Value::Consumer(_) => Ty::ConsumerControl,
        ir::Value::Intent { .. } => Ty::KeyIntent,
        ir::Value::Output(_) => Ty::Output,
        _ => return None,
    })
}

/// Whether `e` always ends in `return`, and so has no value: a
/// `return`, or a block whose last statement or tail does.
fn returns(e: &ir::Expr) -> bool {
    match &e.kind {
        ir::ExprKind::Return(_) => true,
        ir::ExprKind::Block(stmts, tail) => match (stmts.last(), tail) {
            (_, Some(t)) => returns(t),
            (Some(ir::Stmt::Eval(x)), None) => returns(x),
            _ => false,
        },
        _ => false,
    }
}
