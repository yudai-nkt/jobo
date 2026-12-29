//! Typing (Rules 7.6, 7.7): each declaration is typed on its own, given
//! the types of what it refers to (typed first, on demand). Constraints
//! other than coercion sites are equalities, solved by unification;
//! what still depends on an undetermined type (a field, an operator) is
//! deferred to the end of the declaration. Coercion sites are recorded
//! and checked last (`coerce`).

mod coerce;
mod expr;
mod stmt;

use std::collections::{HashMap, HashSet};

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use crate::diag::{DiagKind, Diagnostic, TypeDesc};
use crate::features::Gate;
use crate::names::{DeclId, Entity, LocalId, ModuleTable, Resolutions};
use crate::types::{Ty, TyId, TypeInfo, Types};
use crate::units::{UnitId, Units};

/// What a declaration gives the code that refers to it.
#[derive(Debug, Clone)]
pub(crate) enum DeclTy {
    /// A constant of this type.
    Value(TyId),
    /// A function, behavior or base block.
    Callable { params: Vec<ParamTy>, ret: TyId },
    /// Nothing typing uses (or not typed: a left-out construct, or a
    /// call cycle, which Rule 7.16 reports).
    Other,
}

/// The types a declaration gives: its parameters' and result's, or a
/// constant's.
pub(crate) fn decl_tys(d: &DeclTy) -> Vec<TyId> {
    match d {
        DeclTy::Value(t) => vec![*t],
        DeclTy::Callable { params, ret } => params.iter().map(|p| p.ty).chain([*ret]).collect(),
        DeclTy::Other => Vec::new(),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ParamTy {
    /// The name a named argument uses: the label, or the name.
    pub label: String,
    pub name_span: Span,
    pub ty: TyId,
}

enum DeclState {
    InProgress,
    Done(DeclTy),
}

/// What typing leaves for the later passes.
#[derive(Debug, Default)]
pub(crate) struct Typed {
    /// The type of each expression typed, by span, with no variable left.
    pub exprs: HashMap<Span, TyId>,
    /// The type of each parameter and local variable.
    pub locals: HashMap<LocalId, TyId>,
    /// What each declaration gives, for those typed.
    pub decls: HashMap<u32, DeclTy>,
    /// The calls of `bootloader(…)` and `reset()` typed as statements:
    /// they perform the effect (Rule 6.9). Elsewhere they stand for a
    /// behavior, or are a type error.
    pub actions: std::collections::HashSet<Span>,
    /// The variant of each layer chain entry, by its name's span (Rule
    /// 8.7).
    pub layers: HashMap<Span, u32>,
    /// The signature of each imported function or behavior called, by
    /// its module (in this module's table) and item, in this module's
    /// types.
    pub imported: HashMap<(u32, u32), DeclTy>,
}

pub(crate) struct Ctx<'a> {
    pub module: &'a Module,
    /// The modules this one imports, checked.
    pub units: &'a Units,
    pub gate: &'a Gate,
    pub table: &'a ModuleTable,
    pub res: &'a Resolutions,
    pub info: &'a TypeInfo,
    pub types: &'a mut Types,
    pub out: &'a mut Vec<Diagnostic>,
    /// The binding of each inference variable.
    vars: Vec<Option<TyId>>,
    decls: HashMap<u32, DeclState>,
    pub typed: Typed,
}

/// A position whose type a written type fixes (Rule 7.7).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Site {
    pub ty: TyId,
    pub want: TyId,
    pub span: Span,
}

/// A constraint that waits for a type to be determined.
#[derive(Debug, Clone)]
enum Deferred {
    Field {
        base: TyId,
        name: String,
        result: TyId,
        span: Span,
    },
    Op {
        op: BinOp,
        l: TyId,
        r: TyId,
        result: TyId,
        span: Span,
    },
    Equality {
        ty: TyId,
        span: Span,
    },
}

/// The state of typing one declaration.
#[derive(Default)]
pub(crate) struct Body {
    locals: HashMap<LocalId, TyId>,
    /// Locals whose type is written (assigning them is a coercion site).
    written: HashSet<LocalId>,
    sites: Vec<Site>,
    deferred: Vec<Deferred>,
    /// Variables with a name to report when undetermined.
    origins: Vec<(TyId, Span)>,
    /// The result type of the function being typed.
    ret: Option<TyId>,
    /// The element types of set literals typed without a site, checked to
    /// be enumerable at the end (Rule 7.11).
    sets: Vec<(TyId, Span)>,
    /// The type of each expression typed, recorded at the end.
    exprs: Vec<(Span, TyId)>,
}

/// Types every declaration that is not left out.
pub(crate) fn infer_all(cx: &mut Ctx) {
    for i in 0..cx.module.items.len() {
        if cx.gate.declaration[i] || cx.gate.body[i] {
            continue;
        }
        let TopItem::Decl(d) = &cx.module.items[i] else {
            continue;
        };
        match &d.kind {
            DeclKind::Bind { target, value } => bind(cx, target, value),
            _ => {
                cx.decl_ty(DeclId(i as u32));
            }
        }
    }
}

/// What typing reads and does not change: the module, what naming found,
/// and the modules it imports.
pub(crate) struct Inputs<'a> {
    pub module: &'a Module,
    pub units: &'a Units,
    pub gate: &'a Gate,
    pub table: &'a ModuleTable,
    pub res: &'a Resolutions,
    pub info: &'a TypeInfo,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(i: Inputs<'a>, types: &'a mut Types, out: &'a mut Vec<Diagnostic>) -> Self {
        Ctx {
            module: i.module,
            units: i.units,
            gate: i.gate,
            table: i.table,
            res: i.res,
            info: i.info,
            types,
            out,
            vars: Vec::new(),
            decls: HashMap::new(),
            typed: Typed::default(),
        }
    }

    /// Ends typing: what the later passes read.
    pub(crate) fn finish(mut self) -> Typed {
        for (d, state) in std::mem::take(&mut self.decls) {
            if let DeclState::Done(t) = state {
                self.typed.decls.insert(d, t);
            }
        }
        self.typed
    }

    /// What item `i` of `table.imported[m]` gives, as its unit typed it,
    /// with the unit.
    pub(crate) fn imported_decl(&self, m: u32, i: u32) -> Option<(UnitId, DeclTy)> {
        let u = self.units.of(self.table, m)?;
        let d = self.units.list[u.0 as usize].checked.typed.decls.get(&i)?;
        Some((u, d.clone()))
    }

    /// `ty`, a type of unit `u`, in this module's types.
    pub(crate) fn translate(&mut self, u: UnitId, ty: TyId) -> TyId {
        crate::types::translate(self.units, u, ty, self.table, self.types)
    }

    pub(crate) fn intern(&mut self, ty: Ty) -> TyId {
        self.types.intern(ty)
    }

    pub(crate) fn error_ty(&mut self) -> TyId {
        self.types.error()
    }

    pub(crate) fn report(&mut self, span: Span, kind: DiagKind) {
        self.out.push(Diagnostic::new(span, kind));
    }

    pub(crate) fn fresh(&mut self) -> TyId {
        let v = self.vars.len() as u32;
        self.vars.push(None);
        self.intern(Ty::Var(v))
    }

    /// `ty` with its outermost bound variables followed.
    pub(crate) fn shallow(&self, mut ty: TyId) -> TyId {
        while let Ty::Var(v) = self.types.get(ty) {
            match self.vars[*v as usize] {
                Some(t) => ty = t,
                None => break,
            }
        }
        ty
    }

    /// `ty` with every bound variable replaced.
    pub(crate) fn zonk(&mut self, ty: TyId) -> TyId {
        let ty = self.shallow(ty);
        match self.types.get(ty).clone() {
            Ty::Set(t) => {
                let t = self.zonk(t);
                self.intern(Ty::Set(t))
            }
            Ty::Option(t) => {
                let t = self.zonk(t);
                self.intern(Ty::Option(t))
            }
            Ty::Fn(ps, r) => {
                let ps = ps.iter().map(|p| self.zonk(*p)).collect();
                let r = self.zonk(r);
                self.intern(Ty::Fn(ps, r))
            }
            _ => ty,
        }
    }

    pub(crate) fn is_var(&self, ty: TyId) -> bool {
        matches!(self.types.get(self.shallow(ty)), Ty::Var(_))
    }

    pub(crate) fn is_error(&self, ty: TyId) -> bool {
        matches!(self.types.get(self.shallow(ty)), Ty::Error)
    }

    /// Whether `ty` still contains an undetermined variable.
    pub(crate) fn has_var(&self, ty: TyId) -> bool {
        let ty = self.shallow(ty);
        match self.types.get(ty) {
            Ty::Var(_) => true,
            Ty::Set(t) | Ty::Option(t) => self.has_var(*t),
            Ty::Fn(ps, r) => ps.iter().any(|p| self.has_var(*p)) || self.has_var(*r),
            _ => false,
        }
    }

    /// Makes `a` and `b` one type; false when they cannot be. An error
    /// type unifies with anything, so it is never reported again.
    pub(crate) fn unify(&mut self, a: TyId, b: TyId) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b {
            return true;
        }
        match (self.types.get(a).clone(), self.types.get(b).clone()) {
            (Ty::Var(v), _) => self.bind(v, b),
            (_, Ty::Var(v)) => self.bind(v, a),
            (Ty::Error, _) | (_, Ty::Error) => true,
            (Ty::Set(x), Ty::Set(y)) | (Ty::Option(x), Ty::Option(y)) => self.unify(x, y),
            (Ty::Fn(px, rx), Ty::Fn(py, ry)) if px.len() == py.len() => {
                let mut ok = true;
                for (x, y) in px.iter().zip(&py) {
                    ok &= self.unify(*x, *y);
                }
                ok && self.unify(rx, ry)
            }
            _ => false,
        }
    }

    /// Replaces every undetermined variable in `ty` by the error type.
    pub(crate) fn ground(&mut self, ty: TyId) {
        let ty = self.shallow(ty);
        match self.types.get(ty).clone() {
            Ty::Var(v) => {
                let e = self.error_ty();
                self.vars[v as usize] = Some(e);
            }
            Ty::Set(t) | Ty::Option(t) => self.ground(t),
            Ty::Fn(ps, r) => {
                ps.iter().for_each(|p| self.ground(*p));
                self.ground(r);
            }
            _ => {}
        }
    }

    fn bind(&mut self, v: u32, ty: TyId) -> bool {
        if self.occurs(v, ty) {
            return false;
        }
        self.vars[v as usize] = Some(ty);
        true
    }

    fn occurs(&self, v: u32, ty: TyId) -> bool {
        let ty = self.shallow(ty);
        match self.types.get(ty) {
            Ty::Var(w) => *w == v,
            Ty::Set(t) | Ty::Option(t) => self.occurs(v, *t),
            Ty::Fn(ps, r) => ps.iter().any(|p| self.occurs(v, *p)) || self.occurs(v, *r),
            _ => false,
        }
    }

    /// How a message names `ty`.
    pub(crate) fn describe(&mut self, ty: TyId) -> TypeDesc {
        let ty = self.zonk(ty);
        self.desc(ty)
    }

    fn desc(&self, ty: TyId) -> TypeDesc {
        // The program's keyset outside the entry module has no name
        // (Rule 10.8).
        let keyset = |k: crate::names::KeysetId| {
            let info = &self.table.keysets[k.0 as usize];
            (!info.opaque).then(|| decl_name_span(self.module, info.decl))
        };
        match self.types.get(ty) {
            Ty::Bool => TypeDesc::Bool,
            Ty::Int => TypeDesc::Int,
            Ty::Duration => TypeDesc::Duration,
            Ty::Unit => TypeDesc::Unit,
            Ty::HostKey => TypeDesc::HostKey,
            Ty::Modifier => TypeDesc::Modifier,
            Ty::ConsumerControl => TypeDesc::ConsumerControl,
            Ty::KeyIntent => TypeDesc::KeyIntent,
            Ty::Output => TypeDesc::Output,
            Ty::HostLed => TypeDesc::HostLed,
            Ty::Firmware => TypeDesc::Firmware,
            Ty::Behavior => TypeDesc::Behavior,
            Ty::PhysicalKey(k) => TypeDesc::PhysicalKey { keyset: keyset(*k) },
            Ty::InputSource(k) => TypeDesc::InputSource { keyset: keyset(*k) },
            Ty::Half(k) => TypeDesc::Half { keyset: keyset(*k) },
            Ty::Enum(t) | Ty::Record(t) => {
                let u = &self.table.types[t.0 as usize];
                match u.decl {
                    Some(d) => TypeDesc::Named {
                        name: decl_name_span(self.module, d),
                    },
                    None => TypeDesc::Imported {
                        module: u
                            .origin
                            .and_then(|o| self.units.list.get(o.unit.0 as usize))
                            .map(|unit| unit.path.join("."))
                            .unwrap_or_default(),
                        name: u.name.clone(),
                    },
                }
            }
            Ty::Set(t) => TypeDesc::Set(Box::new(self.desc(*t))),
            Ty::Option(t) => TypeDesc::Option(Box::new(self.desc(*t))),
            Ty::Fn(ps, r) => TypeDesc::Fn(
                ps.iter().map(|p| self.desc(*p)).collect(),
                Box::new(self.desc(*r)),
            ),
            Ty::Var(_) | Ty::Error => TypeDesc::Unknown,
        }
    }

    pub(crate) fn mismatch(&mut self, span: Span, expected: TyId, found: TyId) {
        let expected = self.describe(expected);
        let found = self.describe(found);
        self.report(span, DiagKind::TypeMismatch { expected, found });
    }

    /// Requires `found` to be `expected`, reporting at `span` otherwise.
    pub(crate) fn expect(&mut self, span: Span, expected: TyId, found: TyId) {
        if !self.unify(expected, found) {
            self.mismatch(span, expected, found);
        }
    }

    /// What declaration `d` gives, typing it first if needed.
    pub(crate) fn decl_ty(&mut self, d: DeclId) -> DeclTy {
        match self.decls.get(&d.0) {
            Some(DeclState::Done(t)) => return t.clone(),
            Some(DeclState::InProgress) => return DeclTy::Other,
            None => {}
        }
        if self.gate.declaration[d.0 as usize] || self.gate.body[d.0 as usize] {
            return DeclTy::Other;
        }
        self.decls.insert(d.0, DeclState::InProgress);
        let TopItem::Decl(decl) = &self.module.items[d.0 as usize] else {
            return DeclTy::Other;
        };
        let t = match &decl.kind {
            DeclKind::Const { name, ty, value } => constant(self, name, ty.as_ref(), value),
            // Its initializer is a coercion site of its type (Rule 7.7).
            DeclKind::State { name, ty, value } => constant(self, name, Some(ty), value),
            DeclKind::Fn {
                name,
                params,
                ret,
                body,
                ..
            } => function(self, name, params, ret.as_ref(), body),
            DeclKind::Behavior { params, body, .. } => behavior(self, params, body),
            DeclKind::Base { param, body, .. } => block(self, param.as_ref(), body, false),
            DeclKind::Layer { param, body, .. } => block(self, param.as_ref(), body, true),
            DeclKind::Keymap { form, .. } => keymap(self, form),
            _ => DeclTy::Other,
        };
        self.decls.insert(d.0, DeclState::Done(t.clone()));
        t
    }

    /// The type a written type was lowered to.
    pub(crate) fn annotation(&mut self, t: &Type) -> TyId {
        let span = crate::types::type_span(t);
        match self.info.annotations.get(&span) {
            Some(&ty) => ty,
            None => {
                debug_assert!(false, "a written type that was not lowered");
                self.error_ty()
            }
        }
    }

    /// The program keyset's `InputSource`, or an error type without one.
    pub(crate) fn program_input_source(&mut self) -> TyId {
        match self.table.program_keyset {
            Some(k) => self.intern(Ty::InputSource(k)),
            None => self.error_ty(),
        }
    }

    pub(crate) fn entity(&self, span: Span) -> Entity {
        self.res
            .entities
            .get(&span)
            .copied()
            .unwrap_or(Entity::Error)
    }

    pub(crate) fn local_of(&self, name: &Name) -> Option<LocalId> {
        match self.res.entities.get(&name.span) {
            Some(Entity::Local(l)) => Some(*l),
            _ => None,
        }
    }
}

fn decl_name_span(module: &Module, d: DeclId) -> Span {
    let TopItem::Decl(decl) = &module.items[d.0 as usize] else {
        return Span::default();
    };
    match &decl.kind {
        DeclKind::Type { name, .. }
        | DeclKind::Hardware { name, .. }
        | DeclKind::Keyset { name, .. } => name.span,
        _ => decl.span,
    }
}

impl Body {
    /// Declares the parameters, each of its written type or a variable to
    /// be determined by the body.
    fn params(&mut self, cx: &mut Ctx, params: &[Param]) -> Vec<ParamTy> {
        self.params_or(cx, params, None)
    }

    /// Like `params`, but a parameter without a written type has type
    /// `default` when given (a keymap's or base block's input source).
    fn params_or(&mut self, cx: &mut Ctx, params: &[Param], default: Option<TyId>) -> Vec<ParamTy> {
        params
            .iter()
            .map(|p| {
                let ty = match (&p.ty, default) {
                    (Some(t), _) => cx.annotation(t),
                    (None, Some(d)) => d,
                    (None, None) => {
                        let v = cx.fresh();
                        self.origins.push((v, p.name.span));
                        v
                    }
                };
                if let Some(l) = cx.local_of(&p.name) {
                    self.locals.insert(l, ty);
                }
                ParamTy {
                    label: p.label.as_ref().unwrap_or(&p.name).text.clone(),
                    name_span: p.name.span,
                    ty,
                }
            })
            .collect()
    }

    pub(crate) fn site(&mut self, ty: TyId, want: TyId, span: Span) {
        self.sites.push(Site { ty, want, span });
    }

    /// Ends the declaration: deferred constraints, then coercion sites,
    /// then what is still undetermined.
    fn finish(mut self, cx: &mut Ctx) {
        // Fields are guessed from records only after the coercion sites
        // have decided what they can (a site may determine the type).
        self.solve_deferred(cx, false);
        let sites = std::mem::take(&mut self.sites);
        coerce::check_sites(cx, &mut self, sites);
        self.solve_deferred(cx, true);
        self.report_leftovers(cx);
        // Parameters, the result, then locals, in that order: a type
        // that one of them shares is reported once, at the first.
        for (v, span) in std::mem::take(&mut self.origins) {
            if cx.has_var(v) {
                cx.report(span, DiagKind::UndeterminedType);
                cx.ground(v);
            }
        }
        // Nothing undetermined leaves the declaration (Rule 7.6: its
        // types do not depend on how it is used).
        for t in self.locals.values().copied().collect::<Vec<_>>() {
            cx.ground(t);
        }
        if let Some(r) = self.ret {
            cx.ground(r);
        }
        for (l, t) in std::mem::take(&mut self.locals) {
            let t = cx.zonk(t);
            cx.typed.locals.insert(l, t);
        }
        for (span, t) in std::mem::take(&mut self.exprs) {
            cx.ground(t);
            let t = cx.zonk(t);
            cx.typed.exprs.insert(span, t);
        }
        for (elem, span) in std::mem::take(&mut self.sets) {
            let t = cx.zonk(elem);
            if !cx.is_error(t)
                && !cx.has_var(t)
                && !crate::types::is_enumerable(cx.types, cx.table, t)
            {
                cx.report(span, DiagKind::NotEnumerable);
            }
        }
    }

    fn solve_deferred(&mut self, cx: &mut Ctx, guess: bool) {
        loop {
            let before = self.deferred.len();
            let pending = std::mem::take(&mut self.deferred);
            for d in pending {
                if !expr::try_deferred(cx, &d) {
                    self.deferred.push(d);
                }
            }
            if self.deferred.len() == before {
                // A field on an undetermined type: one record with every
                // field asked for determines it (Rule 7.6).
                if !guess || !self.guess_records(cx) {
                    break;
                }
            }
        }
    }

    /// For each undetermined type whose fields are asked for, the record
    /// types that have all of them; exactly one determines it.
    fn guess_records(&mut self, cx: &mut Ctx) -> bool {
        let mut by_base: Vec<(TyId, Vec<String>, Span)> = Vec::new();
        for d in &self.deferred {
            if let Deferred::Field {
                base, name, span, ..
            } = d
            {
                let b = cx.shallow(*base);
                if !cx.is_var(b) {
                    continue;
                }
                match by_base.iter_mut().find(|(x, _, _)| *x == b) {
                    Some((_, names, _)) => names.push(name.clone()),
                    None => by_base.push((b, vec![name.clone()], *span)),
                }
            }
        }
        if let Some((base, names, span)) = by_base.into_iter().next() {
            let candidates: Vec<usize> = (0..cx.table.types.len())
                .filter(|&t| {
                    cx.table.types[t].is_record
                        && names
                            .iter()
                            .all(|n| cx.info.defs[t].fields.iter().any(|(f, _)| f == n))
                })
                .collect();
            if let [t] = candidates[..] {
                let rec = cx.intern(Ty::Record(crate::names::TypeId(t as u32)));
                cx.unify(base, rec);
                return true;
            }
            let kind = if candidates.is_empty() {
                DiagKind::UnknownField
            } else {
                DiagKind::AmbiguousField
            };
            cx.report(span, kind);
            let e = cx.error_ty();
            cx.unify(base, e);
            // The parameter's own "undetermined" would say it again.
            self.origins.retain(|(v, _)| cx.has_var(*v));
            return true;
        }
        false
    }

    fn report_leftovers(&mut self, cx: &mut Ctx) {
        for d in std::mem::take(&mut self.deferred) {
            let (span, ty) = match d {
                Deferred::Field { span, base, .. } => (span, base),
                Deferred::Op { span, l, .. } => (span, l),
                Deferred::Equality { span, ty } => (span, ty),
            };
            // A variable with a name says it at its name; others here.
            let named = self
                .origins
                .iter()
                .any(|(v, _)| cx.shallow(*v) == cx.shallow(ty));
            if !named && cx.has_var(ty) {
                cx.report(span, DiagKind::UndeterminedType);
            }
        }
    }
}

fn constant(cx: &mut Ctx, name: &Name, ty: Option<&Type>, value: &Expr) -> DeclTy {
    let mut b = Body::default();
    let t = match ty {
        Some(t) => {
            let want = cx.annotation(t);
            b.expr_at(cx, value, want);
            want
        }
        None => {
            let t = b.expr(cx, value);
            b.origins.push((t, name.span));
            t
        }
    };
    b.finish(cx);
    cx.ground(t);
    let t = cx.zonk(t);
    DeclTy::Value(t)
}

fn function(
    cx: &mut Ctx,
    name: &Name,
    params: &[Param],
    ret: Option<&Type>,
    body: &Block,
) -> DeclTy {
    let mut b = Body::default();
    let params = b.params(cx, params);
    let ret = match ret {
        Some(t) => {
            let r = cx.annotation(t);
            b.ret = Some(r);
            b.block_at(cx, body, r);
            r
        }
        None => {
            let r = cx.fresh();
            b.origins.push((r, name.span));
            b.ret = Some(r);
            let t = b.block(cx, body);
            cx.expect(body.span, r, t);
            r
        }
    };
    b.finish(cx);
    let params = params
        .into_iter()
        .map(|p| ParamTy {
            ty: cx.zonk(p.ty),
            ..p
        })
        .collect();
    let ret = cx.zonk(ret);
    DeclTy::Callable { params, ret }
}

fn behavior(cx: &mut Ctx, params: &[Param], body: &Block) -> DeclTy {
    let mut b = Body::default();
    let params = b.params(cx, params);
    b.block_unit(cx, body);
    b.finish(cx);
    let params = params
        .into_iter()
        .map(|p| ParamTy {
            ty: cx.zonk(p.ty),
            ..p
        })
        .collect();
    let ret = cx.intern(Ty::Behavior);
    DeclTy::Callable { params, ret }
}

/// A base block is a function from an input source to a behavior (Rule
/// 8.5): its entries are coercion sites of type `Behavior`. A layer
/// block (`layer`) gives an `Option<Behavior>` instead (Rule 8.6).
fn block(cx: &mut Ctx, param: Option<&Param>, body: &MatchBody, layer: bool) -> DeclTy {
    let mut b = Body::default();
    let source = cx.program_input_source();
    let mut params = b.params_or(
        cx,
        param.map(std::slice::from_ref).unwrap_or(&[]),
        Some(source),
    );
    if params.is_empty() {
        // Written without one, it takes the input source implicitly.
        params.push(ParamTy {
            label: String::new(),
            name_span: body.span,
            ty: source,
        });
    }
    let head = params[0].ty;
    let behavior = cx.intern(Ty::Behavior);
    let ret = if layer {
        cx.intern(Ty::Option(behavior))
    } else {
        behavior
    };
    b.match_entries(cx, body, head, ret);
    b.finish(cx);
    let params = params
        .into_iter()
        .map(|p| ParamTy {
            ty: cx.zonk(p.ty),
            ..p
        })
        .collect();
    DeclTy::Callable { params, ret }
}

/// The keymap gives a `Behavior` for each input source (Rule 7.19).
/// A keymap declaration: a callable from its input source, and any
/// compile-time parameters, to a behavior (Rules 8.1, 10.12).
fn keymap(cx: &mut Ctx, form: &KeymapForm) -> DeclTy {
    let mut b = Body::default();
    let behavior = cx.intern(Ty::Behavior);
    let source = cx.program_input_source();
    let mut params = match form {
        KeymapForm::Match { param, body } => {
            let params = b.params_or(cx, param.as_slice(), Some(source));
            let head = params.first().map(|p| p.ty).unwrap_or(source);
            b.match_entries(cx, body, head, behavior);
            params
        }
        KeymapForm::Expr { params, value } => {
            // The input source, then parameters typed by their use.
            let (first, rest) = params.split_at(params.len().min(1));
            let mut typed = b.params_or(cx, first, Some(source));
            typed.extend(b.params_or(cx, rest, None));
            b.expr_at(cx, value, behavior);
            typed
        }
    };
    if params.is_empty() {
        params.push(ParamTy {
            label: String::new(),
            name_span: Span::default(),
            ty: source,
        });
    }
    b.finish(cx);
    let params = params
        .into_iter()
        .map(|p| ParamTy {
            ty: cx.zonk(p.ty),
            ..p
        })
        .collect();
    DeclTy::Callable {
        params,
        ret: behavior,
    }
}

/// An indicator binding is a `Bool` (Rule 7.19).
fn bind(cx: &mut Ctx, target: &Expr, value: &Expr) {
    let mut b = Body::default();
    if !matches!(
        cx.entity(target.span),
        Entity::Indicator(..) | Entity::Error
    ) {
        cx.report(target.span, DiagKind::NotAValue);
    }
    let want = cx.intern(Ty::Bool);
    b.expr_at(cx, value, want);
    b.finish(cx);
}
