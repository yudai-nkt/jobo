//! A type of an imported module in the types of the module that imports
//! it (plan 3d): its user types become this module's mirrors, and the
//! program's types of an opaque keyset (Rule 10.8) this module's own.

use super::{Ty, TyId, TypeDef, Types};
use crate::names::{ModuleTable, mirror_origin};
use crate::units::{UnitId, Units};

/// `ty`, a type of unit `u`, as the module whose table is `table` sees
/// it.
pub(crate) fn translate(
    units: &Units,
    u: UnitId,
    ty: TyId,
    table: &ModuleTable,
    types: &mut Types,
) -> TyId {
    let unit = &units.list[u.0 as usize];
    let theirs = unit.checked.types.get(ty).clone();
    let program = |types: &mut Types,
                   k: crate::names::KeysetId,
                   f: fn(crate::names::KeysetId) -> Ty| {
        match table.program_keyset {
            Some(own) if unit.checked.table.keysets[k.0 as usize].opaque => types.intern(f(own)),
            _ => types.error(),
        }
    };
    match theirs {
        Ty::Enum(t) | Ty::Record(t) => {
            let o = mirror_origin(units, u, t);
            match table.mirrors.get(&o) {
                Some(&m) if matches!(theirs, Ty::Enum(_)) => types.intern(Ty::Enum(m)),
                Some(&m) => types.intern(Ty::Record(m)),
                None => types.error(),
            }
        }
        Ty::PhysicalKey(k) => program(types, k, Ty::PhysicalKey),
        Ty::InputSource(k) => program(types, k, Ty::InputSource),
        Ty::Half(k) => program(types, k, Ty::Half),
        Ty::Set(t) => {
            let t = translate(units, u, t, table, types);
            types.intern(Ty::Set(t))
        }
        Ty::Option(t) => {
            let t = translate(units, u, t, table, types);
            types.intern(Ty::Option(t))
        }
        Ty::Fn(ps, r) => {
            let ps = ps
                .iter()
                .map(|p| translate(units, u, *p, table, types))
                .collect();
            let r = translate(units, u, r, table, types);
            types.intern(Ty::Fn(ps, r))
        }
        Ty::Var(_) | Ty::Error => types.error(),
        simple => types.intern(simple),
    }
}

/// The parts of each mirror in `table`, translated from the type it
/// stands for.
pub(crate) fn mirror_defs(
    units: &Units,
    table: &ModuleTable,
    types: &mut Types,
    defs: &mut [TypeDef],
) {
    for (i, ut) in table.types.iter().enumerate() {
        let Some(o) = ut.origin else { continue };
        let theirs = &units.list[o.unit.0 as usize].checked.info.defs[o.ty.0 as usize];
        defs[i] = TypeDef {
            variants: theirs
                .variants
                .iter()
                .map(|vs| {
                    vs.iter()
                        .map(|v| translate(units, o.unit, *v, table, types))
                        .collect()
                })
                .collect(),
            fields: theirs
                .fields
                .iter()
                .map(|(n, f)| (n.clone(), translate(units, o.unit, *f, table, types)))
                .collect(),
        };
    }
}
