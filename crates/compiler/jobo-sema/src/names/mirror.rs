//! Mirrors: the types of imported modules as a module sees them (plan
//! 3d). A module has one mirror per type it reaches, whichever way it
//! reaches it, so a type keeps its identity across modules.

use super::{DeclId, ModuleTable, Origin, TypeId, UserType};
use crate::types::{Ty, TyId, Types};
use crate::units::{UnitId, Units};
use jobo_syntax::ast::{DeclKind, TopItem};

/// Mirrors the types `table.imported[m]` (unit `u`) exports, and the
/// types its exported declarations and those types reach.
pub(super) fn module(table: &mut ModuleTable, units: &Units, m: u32, u: UnitId) {
    let unit = &units.list[u.0 as usize];
    for (item, top) in unit.module.tree.items.iter().enumerate() {
        let TopItem::Decl(d) = top else { continue };
        if !d.export {
            continue;
        }
        let item = item as u32;
        match d.kind {
            DeclKind::Type { .. } => {
                let own = unit
                    .checked
                    .table
                    .types
                    .iter()
                    .position(|t| t.decl == Some(DeclId(item)));
                if let Some(t) = own {
                    let mirror = of(table, units, origin(units, u, TypeId(t as u32)));
                    table.imported_types.insert((m, item), mirror);
                }
            }
            _ => {
                if let Some(decl) = unit.checked.typed.decls.get(&item) {
                    for ty in crate::infer::decl_tys(decl) {
                        reach(table, units, u, ty);
                    }
                }
            }
        }
    }
}

/// The type `t` of unit `u` stands for, where it is declared.
pub(crate) fn origin(units: &Units, u: UnitId, t: TypeId) -> Origin {
    units.list[u.0 as usize].checked.table.types[t.0 as usize]
        .origin
        .unwrap_or(Origin { unit: u, ty: t })
}

/// The mirror of `o`, made with those of the types its parts reach.
pub(crate) fn of(table: &mut ModuleTable, units: &Units, o: Origin) -> TypeId {
    if let Some(&t) = table.mirrors.get(&o) {
        return t;
    }
    let unit = &units.list[o.unit.0 as usize];
    let theirs = &unit.checked.table.types[o.ty.0 as usize];
    let t = TypeId(table.types.len() as u32);
    table.types.push(UserType {
        decl: None,
        name: theirs.name.clone(),
        origin: Some(o),
        variants: theirs.variants.clone(),
        has_values: theirs.has_values,
        is_record: theirs.is_record,
    });
    table.mirrors.insert(o, t);
    let def = &unit.checked.info.defs[o.ty.0 as usize];
    let parts: Vec<TyId> = def
        .variants
        .iter()
        .flatten()
        .copied()
        .chain(def.fields.iter().map(|(_, f)| *f))
        .collect();
    for ty in parts {
        reach(table, units, o.unit, ty);
    }
    t
}

/// Mirrors the user types in `ty`, a type of unit `u`.
fn reach(table: &mut ModuleTable, units: &Units, u: UnitId, ty: TyId) {
    let types: &Types = &units.list[u.0 as usize].checked.types;
    match types.get(ty) {
        Ty::Enum(t) | Ty::Record(t) => {
            of(table, units, origin(units, u, *t));
        }
        Ty::Set(t) | Ty::Option(t) => reach(table, units, u, *t),
        Ty::Fn(ps, r) => {
            for p in ps.clone() {
                reach(table, units, u, p);
            }
            reach(table, units, u, *r);
        }
        _ => {}
    }
}
