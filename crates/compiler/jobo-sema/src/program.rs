//! The checked program as the passes after typing read it: the tree, its
//! names, its types, and what typing recorded.

use jobo_syntax::Span;
use jobo_syntax::ast::{Decl, Module, Name, TopItem};

use std::collections::HashMap;

use crate::features::Gate;
use crate::infer::{DeclTy, Typed};
use crate::names::{DeclId, Entity, LocalId, ModuleTable, Resolutions, TypeId};
use crate::test_blocks::Hidden;
use crate::types::{Ty, TyId, TypeInfo, Types};

#[derive(Clone, Copy)]
pub(crate) struct Program<'a> {
    pub module: &'a Module,
    pub gate: &'a Gate,
    pub table: &'a ModuleTable,
    pub res: &'a Resolutions,
    pub info: &'a TypeInfo,
    pub types: &'a Types,
    pub typed: &'a Typed,
    /// The test blocks' hidden declarations, by item index; empty for an
    /// imported module.
    pub hidden_items: &'a HashMap<u32, Hidden>,
}

impl Program<'_> {
    /// What top-level item `i` stands for, if it is a test block's hidden
    /// declaration.
    pub(crate) fn hidden(&self, i: u32) -> Option<Hidden> {
        self.hidden_items.get(&i).copied()
    }

    /// Top-level item `i` as a declaration, if it is one that the gate
    /// lets the passes check.
    pub(crate) fn checked(&self, i: usize) -> Option<&Decl> {
        if self.gate.declaration[i] || self.gate.body[i] {
            return None;
        }
        match &self.module.items[i] {
            TopItem::Decl(d) => Some(d),
            _ => None,
        }
    }

    pub(crate) fn entity(&self, span: Span) -> Entity {
        self.res
            .entities
            .get(&span)
            .copied()
            .unwrap_or(Entity::Error)
    }

    pub(crate) fn local(&self, name: &Name) -> Option<LocalId> {
        match self.res.entities.get(&name.span) {
            Some(Entity::Local(l)) => Some(*l),
            _ => None,
        }
    }

    /// The type typing gave the expression at `span`.
    pub(crate) fn ty_at(&self, span: Span) -> Option<&Ty> {
        self.typed.exprs.get(&span).map(|t| self.types.get(*t))
    }

    pub(crate) fn decl_ty(&self, d: DeclId) -> Option<&DeclTy> {
        self.typed.decls.get(&d.0)
    }

    /// The signature of imported declaration `i` of module `m`, as
    /// typing used it here.
    pub(crate) fn imported_ty(&self, m: u32, i: u32) -> Option<&DeclTy> {
        self.typed.imported.get(&(m, i))
    }

    /// Whether a value of `ty` holds a behavior or a function: `Behavior`
    /// itself, a function type, or a record, enumeration or option with
    /// one in it (Rule 6.3).
    pub(crate) fn holds_behavior(&self, ty: TyId) -> bool {
        let mut seen = Vec::new();
        self.holds(ty, &mut seen)
    }

    /// Whether a value of `ty` holds a behavior, also as the result of a
    /// function it holds (Rule 6.3's excluded parameter types).
    pub(crate) fn contains_behavior(&self, ty: TyId) -> bool {
        let mut seen = Vec::new();
        self.contains(ty, &mut seen)
    }

    fn contains(&self, ty: TyId, seen: &mut Vec<TypeId>) -> bool {
        match self.types.get(ty) {
            Ty::Behavior => true,
            Ty::Fn(_, r) => self.contains(*r, seen),
            Ty::Option(t) | Ty::Set(t) => self.contains(*t, seen),
            Ty::Enum(t) | Ty::Record(t) => {
                if seen.contains(t) {
                    return false;
                }
                seen.push(*t);
                let def = &self.info.defs[t.0 as usize];
                def.variants
                    .iter()
                    .flatten()
                    .any(|v| self.contains(*v, seen))
                    || def.fields.iter().any(|(_, f)| self.contains(*f, seen))
            }
            _ => false,
        }
    }

    fn holds(&self, ty: TyId, seen: &mut Vec<TypeId>) -> bool {
        match self.types.get(ty) {
            Ty::Behavior | Ty::Fn(..) => true,
            Ty::Option(t) | Ty::Set(t) => self.holds(*t, seen),
            Ty::Enum(t) | Ty::Record(t) => {
                if seen.contains(t) {
                    return false;
                }
                seen.push(*t);
                let def = &self.info.defs[t.0 as usize];
                def.variants.iter().flatten().any(|v| self.holds(*v, seen))
                    || def.fields.iter().any(|(_, f)| self.holds(*f, seen))
            }
            _ => false,
        }
    }
}
