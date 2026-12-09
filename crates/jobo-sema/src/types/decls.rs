//! Type declarations (Rule 7.2) and every written type of the module,
//! each lowered once so that each problem is reported once.

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use super::{Lowerer, Ty, TyId, Types, type_span};
use crate::diag::{DiagKind, Diagnostic};
use crate::features::Gate;
use crate::names::{ModuleTable, TypeId};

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

// Used by typing (plan 3a, Task 7).
#[allow(dead_code)]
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
    types: &mut Types,
    out: &mut Vec<Diagnostic>,
) -> TypeInfo {
    let mut info = TypeInfo {
        defs: vec![TypeDef::default(); table.types.len()],
        ..TypeInfo::default()
    };
    let mut l = Lowerer { table, types, out };
    let mut names: Vec<(TypeId, Span)> = Vec::new();
    for (i, item) in module.items.iter().enumerate() {
        let TopItem::Decl(d) = item else { continue };
        if gate.declaration[i] || gate.body[i] {
            continue;
        }
        match &d.kind {
            DeclKind::Type { name, body } => {
                let Some(t) = table.types.iter().position(|u| u.decl.0 as usize == i) else {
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
/// local variables.
fn annotations(d: &Decl, l: &mut Lowerer, out: &mut HashMap<Span, TyId>) {
    let mut put = |l: &mut Lowerer, t: &Type| {
        let ty = l.lower(t);
        out.insert(type_span(t), ty);
    };
    match &d.kind {
        DeclKind::Const { ty, value, .. } => {
            if let Some(t) = ty {
                put(l, t);
            }
            expr_lets(value, l, &mut put);
        }
        DeclKind::Fn {
            params, ret, body, ..
        } => {
            params
                .iter()
                .filter_map(|p| p.ty.as_ref())
                .for_each(|t| put(l, t));
            if let Some(t) = ret {
                put(l, t);
            }
            block_lets(body, l, &mut put);
        }
        DeclKind::Behavior { params, body, .. } => {
            params
                .iter()
                .filter_map(|p| p.ty.as_ref())
                .for_each(|t| put(l, t));
            block_lets(body, l, &mut put);
        }
        DeclKind::Keymap { form, .. } => match form {
            KeymapForm::Match { param, .. } => param
                .iter()
                .filter_map(|p| p.ty.as_ref())
                .for_each(|t| put(l, t)),
            KeymapForm::Expr { params, .. } => params
                .iter()
                .filter_map(|p| p.ty.as_ref())
                .for_each(|t| put(l, t)),
        },
        DeclKind::Base { param, .. } => param
            .iter()
            .filter_map(|p| p.ty.as_ref())
            .for_each(|t| put(l, t)),
        _ => {}
    }
}

type Put<'a> = dyn FnMut(&mut Lowerer, &Type) + 'a;

fn block_lets(b: &Block, l: &mut Lowerer, put: &mut Put) {
    for item in &b.items {
        if let Stmt::Let { ty, value, .. } = &item.stmt {
            if let Some(t) = ty {
                put(l, t);
            }
            expr_lets(value, l, put);
        } else if let Stmt::Expr(e) = &item.stmt {
            expr_lets(e, l, put);
        }
    }
}

/// The `let`s in blocks nested in an expression.
fn expr_lets(e: &Expr, l: &mut Lowerer, put: &mut Put) {
    match &e.kind {
        ExprKind::Block(b) | ExprKind::Loop(b) => block_lets(b, l, put),
        ExprKind::If {
            then, otherwise, ..
        } => {
            block_lets(then, l, put);
            if let Some(o) = otherwise {
                expr_lets(o, l, put);
            }
        }
        ExprKind::While { body, .. } | ExprKind::For { body, .. } => block_lets(body, l, put),
        ExprKind::Match { body, .. } => {
            for item in &body.items {
                if let MatchItemKind::Branch(b) = &item.kind
                    && let Stmt::Expr(e) = &b.body
                {
                    expr_lets(e, l, put);
                }
            }
        }
        ExprKind::Wait { branches, .. } => {
            for b in branches {
                if let Stmt::Expr(e) = &b.body {
                    expr_lets(e, l, put);
                }
            }
        }
        _ => {}
    }
}
