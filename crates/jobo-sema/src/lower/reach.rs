//! The library functions and behaviors a program reaches: only these
//! are lowered, so an unused library declaration costs nothing.

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::DeclKind;

use crate::names::Entity;
use crate::program::Program;
use crate::units::{UnitId, Units};

/// A function or behavior: of the entry module (`unit` is `None`) or of
/// a unit, by its item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Callable {
    pub unit: Option<UnitId>,
    pub item: u32,
}

/// The IR's number of each callable: functions and behaviors apart.
#[derive(Debug, Default)]
pub(crate) struct Index {
    pub funcs: HashMap<Callable, u32>,
    pub behaviors: HashMap<Callable, u32>,
}

/// Whether item `item` of unit `u` is a behavior (`Some(true)`) or a
/// function (`Some(false)`).
pub(crate) fn kind(units: &Units, u: UnitId, item: u32) -> Option<bool> {
    match units.list[u.0 as usize].module.decl(item).map(|d| &d.kind) {
        Some(DeclKind::Behavior { .. }) => Some(true),
        Some(DeclKind::Fn { .. }) => Some(false),
        _ => None,
    }
}

/// The library callables the entry module `p` reaches, in the order
/// first reached, each once.
pub(crate) fn reachable(p: &Program, units: &Units) -> Vec<Callable> {
    let mut found = Vec::new();
    uses(p, None, None, units, &mut found);
    let mut next = 0;
    while next < found.len() {
        let c = found[next];
        next += 1;
        let Some(u) = c.unit else { continue };
        let unit = &units.list[u.0 as usize];
        let Some(decl) = unit.module.decl(c.item) else {
            continue;
        };
        let view = unit.checked.view(&unit.module.tree);
        uses(&view, Some(decl.span), Some(u), units, &mut found);
    }
    found
}

/// Adds the library callables that `p` (of `unit`) refers to inside
/// `within` (everywhere, if `None`), in source order.
fn uses(
    p: &Program,
    within: Option<Span>,
    unit: Option<UnitId>,
    units: &Units,
    found: &mut Vec<Callable>,
) {
    let mut refs: Vec<(Span, Entity)> = p
        .res
        .entities
        .iter()
        .filter(|(s, _)| within.is_none_or(|w| w.start <= s.start && s.end <= w.end))
        .map(|(s, e)| (*s, *e))
        .collect();
    refs.sort_by_key(|(s, _)| (s.start, s.end));
    for (_, e) in refs {
        let c = match e {
            Entity::Fn(d) | Entity::Behavior(d) if unit.is_some() => Callable { unit, item: d.0 },
            Entity::Imported(m, i) => match units.of(p.table, m) {
                Some(u) if kind(units, u, i).is_some() => Callable {
                    unit: Some(u),
                    item: i,
                },
                _ => continue,
            },
            _ => continue,
        };
        if !found.contains(&c) {
            found.push(c);
        }
    }
}
