//! Type declarations (Rule 7.2) and every written type of the module,
//! each lowered once so that each problem is reported once.

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use super::{Lowerer, Ty, TyId, Types, type_span};
use crate::diag::{DiagKind, Diagnostic};
use crate::features::Gate;
use crate::names::{DeclId, ModuleTable, TypeId};
use crate::units::Units;

/// A user-defined type's parts, lowered.
#[derive(Debug, Clone, Default)]
pub(crate) struct TypeDef {
    /// Per variant, the types of its values (enumerations).
    pub variants: Vec<Vec<TyId>>,
    /// The fields (records).
    pub fields: Vec<(String, TyId)>,
}

#[derive(Debug, Default)]
pub(crate) struct TypeInfo {
    /// Per [`TypeId`].
    pub defs: Vec<TypeDef>,
    /// Every written type outside type declarations, by its span.
    pub annotations: HashMap<Span, TyId>,
}

impl TypeInfo {
    /// Rule 7.12: every type but `Behavior`, function types and types
    /// that contain either.
    pub(crate) fn has_equality(&self, types: &Types, ty: TyId) -> bool {
        let mut seen = Vec::new();
        self.equality(types, ty, &mut seen)
    }

    fn equality(&self, types: &Types, ty: TyId, seen: &mut Vec<TypeId>) -> bool {
        match types.get(ty) {
            Ty::Behavior | Ty::Fn(..) => false,
            Ty::Set(t) | Ty::Option(t) => self.equality(types, *t, seen),
            Ty::Enum(t) | Ty::Record(t) => {
                if seen.contains(t) {
                    return true;
                }
                seen.push(*t);
                let def = &self.defs[t.0 as usize];
                def.variants
                    .iter()
                    .flatten()
                    .all(|v| self.equality(types, *v, seen))
                    && def
                        .fields
                        .iter()
                        .all(|(_, f)| self.equality(types, *f, seen))
            }
            _ => true,
        }
    }
}

pub(crate) fn lower_all(
    module: &Module,
    gate: &Gate,
    table: &ModuleTable,
    units: &Units,
    types: &mut Types,
    out: &mut Vec<Diagnostic>,
) -> TypeInfo {
    let mut info = TypeInfo {
        defs: vec![TypeDef::default(); table.types.len()],
        ..TypeInfo::default()
    };
    super::import::mirror_defs(units, table, types, &mut info.defs);
    let mut l = Lowerer { table, types, out };
    let mut names: Vec<(TypeId, Span)> = Vec::new();
    for (i, item) in module.items.iter().enumerate() {
        let TopItem::Decl(d) = item else { continue };
        if gate.declaration[i] || gate.body[i] {
            continue;
        }
        match &d.kind {
            DeclKind::Type { name, body } => {
                let Some(t) = table
                    .types
                    .iter()
                    .position(|u| u.decl == Some(DeclId(i as u32)))
                else {
                    continue;
                };
                let def = &mut info.defs[t];
                match body {
                    TypeBody::Variants(vs) => {
                        def.variants = vs
                            .iter()
                            .map(|v| v.fields.iter().map(|f| l.lower(f)).collect())
                            .collect();
                    }
                    TypeBody::Record(fs) => {
                        def.fields = fs
                            .iter()
                            .map(|f| (f.label.text.clone(), l.lower(&f.ty)))
                            .collect();
                    }
                }
                names.push((TypeId(t as u32), name.span));
            }
            _ => annotations(d, &mut l, &mut info.annotations),
        }
    }
    // A type must not contain itself (Rule 7.2).
    for (t, span) in names {
        if contains(l.types, &info, t, t, &mut Vec::new()) {
            l.out.push(Diagnostic::new(span, DiagKind::RecursiveType));
        }
    }
    info
}

/// Whether `from`'s parts reach `target`, through fields, variant values,
/// `Set` and `Option`.
fn contains(
    types: &Types,
    info: &TypeInfo,
    from: TypeId,
    target: TypeId,
    seen: &mut Vec<TypeId>,
) -> bool {
    if seen.contains(&from) {
        return false;
    }
    seen.push(from);
    let def = &info.defs[from.0 as usize];
    def.variants
        .iter()
        .flatten()
        .chain(def.fields.iter().map(|(_, t)| t))
        .any(|&ty| reaches(types, info, ty, target, seen))
}

fn reaches(
    types: &Types,
    info: &TypeInfo,
    ty: TyId,
    target: TypeId,
    seen: &mut Vec<TypeId>,
) -> bool {
    match types.get(ty) {
        Ty::Set(t) | Ty::Option(t) => reaches(types, info, *t, target, seen),
        Ty::Enum(t) | Ty::Record(t) => *t == target || contains(types, info, *t, target, seen),
        _ => false,
    }
}

/// Lowers every written type of a declaration outside a type
/// declaration: annotations of constants, parameters, results and
/// local variables, wherever they are in a body.
fn annotations(d: &Decl, l: &mut Lowerer, out: &mut HashMap<Span, TyId>) {
    let mut w = Annotations { l, out };
    match &d.kind {
        DeclKind::Const { ty, value, .. } => {
            if let Some(t) = ty {
                w.put(t);
            }
            w.expr(value);
        }
        DeclKind::State { ty, value, .. } => {
            w.put(ty);
            w.expr(value);
        }
        DeclKind::Fn {
            params, ret, body, ..
        } => {
            w.params(params);
            if let Some(t) = ret {
                w.put(t);
            }
            w.block(body);
        }
        DeclKind::Behavior { params, body, .. } => {
            w.params(params);
            w.block(body);
        }
        DeclKind::Keymap { form, .. } => match form {
            KeymapForm::Match { param, body } => {
                w.params(param.as_slice());
                w.match_body(body);
            }
            KeymapForm::Expr { params, value } => {
                w.params(params);
                w.expr(value);
            }
        },
        DeclKind::Base { param, body, .. } | DeclKind::Layer { param, body, .. } => {
            w.params(param.as_slice());
            w.match_body(body);
        }
        DeclKind::Bind { target, value } => {
            w.expr(target);
            w.expr(value);
        }
        DeclKind::Main { value } => w.expr(value),
        _ => {}
    }
}

struct Annotations<'a, 'b> {
    l: &'a mut Lowerer<'b>,
    out: &'a mut HashMap<Span, TyId>,
}

impl Annotations<'_, '_> {
    fn put(&mut self, t: &Type) {
        let ty = self.l.lower(t);
        self.out.insert(type_span(t), ty);
    }

    fn params(&mut self, params: &[Param]) {
        params
            .iter()
            .filter_map(|p| p.ty.as_ref())
            .for_each(|t| self.put(t));
    }

    fn block(&mut self, b: &Block) {
        for item in &b.items {
            self.stmt(&item.stmt);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { ty, value, .. } => {
                if let Some(t) = ty {
                    self.put(t);
                }
                self.expr(value);
            }
            Stmt::Assign { place, value, .. } | Stmt::Scoped { place, value, .. } => {
                self.expr(place);
                self.expr(value);
            }
            Stmt::Tap(e)
            | Stmt::Become { target: e, .. }
            | Stmt::Claim(e)
            | Stmt::End(e)
            | Stmt::Expr(e) => self.expr(e),
            Stmt::Return(Some(e), _) => self.expr(e),
            Stmt::Return(None, _) | Stmt::Take(_) | Stmt::Elided(_) => {}
        }
    }

    fn match_body(&mut self, body: &MatchBody) {
        for item in &body.items {
            match &item.kind {
                MatchItemKind::Branch(b) => {
                    if let Some(g) = &b.guard {
                        self.expr(g);
                    }
                    self.stmt(&b.body);
                }
                MatchItemKind::Grid(g) => {
                    for cell in g.rows.iter().flatten() {
                        if let Cell::Expr(e) = cell {
                            self.expr(e);
                        }
                    }
                }
                MatchItemKind::Elided(_) => {}
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Binary { lhs, rhs, .. } => {
                self.expr(lhs);
                self.expr(rhs);
            }
            ExprKind::Prefix { expr, .. }
            | ExprKind::Field { expr, .. }
            | ExprKind::Annotated { expr, .. } => self.expr(expr),
            ExprKind::Call { callee, args } => {
                self.expr(callee);
                args.iter().for_each(|a| self.expr(&a.value));
            }
            ExprKind::Set(xs) | ExprKind::List(xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Record { fields, .. } => fields.iter().for_each(|(_, v)| self.expr(v)),
            ExprKind::Block(b) | ExprKind::Loop(b) => self.block(b),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                self.expr(cond);
                self.block(then);
                if let Some(o) = otherwise {
                    self.expr(o);
                }
            }
            ExprKind::Match { head, body } => {
                self.expr(head);
                self.match_body(body);
            }
            ExprKind::Wait { branches, .. } => {
                for b in branches {
                    for o in &b.outcomes {
                        if let Outcome::After(d) = o {
                            self.expr(d);
                        }
                    }
                    if let Some(g) = &b.guard {
                        self.expr(g);
                    }
                    self.stmt(&b.body);
                }
            }
            ExprKind::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            ExprKind::For {
                start, end, body, ..
            } => {
                self.expr(start);
                if let Some(end) = end {
                    self.expr(end);
                }
                self.block(body);
            }
            ExprKind::Chain {
                head,
                entries,
                over,
            } => {
                self.expr(head);
                entries.iter().for_each(|(_, v)| self.expr(v));
                self.expr(over);
            }
            ExprKind::AnonFn { params, ret, body } => {
                self.params(params);
                if let Some(t) = ret {
                    self.put(t);
                }
                self.block(body);
            }
            ExprKind::Int(_)
            | ExprKind::Duration(_)
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Name(_)
            | ExprKind::SelfValue
            | ExprKind::Elided
            | ExprKind::Error => {}
        }
    }
}
