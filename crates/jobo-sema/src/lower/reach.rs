//! The library functions and behaviors a program reaches: only these
//! are lowered, so an unused library declaration costs nothing.

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::DeclKind;

use crate::eval::{FnId, FnRef, Value};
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
    /// The anonymous functions, by module (`None` for the entry module)
    /// and their span's start: numbered among the functions after every
    /// named one (Rule 7.13), the entry module's first.
    pub anons: HashMap<(Option<UnitId>, u32), u32>,
    /// The IR's first type number of each module's own types: the entry
    /// module's from 0, then each unit's in unit order. A mirror takes
    /// the number of the type it stands for.
    pub type_base: HashMap<Option<UnitId>, u32>,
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

/// The library callables the entry module `p` (with its constants'
/// values `consts`) reaches, in the order first reached, each once; from
/// its test blocks too if `tests` (Rule 10.15).
pub(crate) fn reachable(
    p: &Program,
    consts: &HashMap<u32, Value>,
    units: &Units,
    tests: bool,
) -> Vec<Callable> {
    let mut found = Vec::new();
    let skip = if tests { Vec::new() } else { hidden_spans(p) };
    uses(p, None, &skip, None, units, &mut found);
    for (f, _) in held_in(p, consts, &[None], units) {
        if let FnRef::Decl(f) = f
            && let Some(c) = library_function(f)
            && !found.contains(&c)
        {
            found.push(c);
        }
    }
    let mut next = 0;
    while next < found.len() {
        let c = found[next];
        next += 1;
        for callee in callees(c, units) {
            if !found.contains(&callee) {
                found.push(callee);
            }
        }
    }
    found
}

/// The library callables that library callable `c` refers to, in source
/// order; nothing for one of the entry module.
pub(crate) fn callees(c: Callable, units: &Units) -> Vec<Callable> {
    let mut found = Vec::new();
    let Some(u) = c.unit else { return found };
    let unit = &units.list[u.0 as usize];
    let Some(decl) = unit.module.decl(c.item) else {
        return found;
    };
    let view = unit.checked.view(&unit.module.tree);
    uses(&view, Some(decl.span), &[], Some(u), units, &mut found);
    // The functions the constants it refers to name (Rule 7.13), and
    // those their values hold.
    for k in constants(c, units) {
        if let Some(d) = unit.module.decl(k) {
            uses(&view, Some(d.span), &[], Some(u), units, &mut found);
        }
    }
    for (f, _) in held(c, units) {
        if let FnRef::Decl(f) = f
            && let Some(c) = library_function(f)
            && !found.contains(&c)
        {
            found.push(c);
        }
    }
    found
}

/// Function `f` as a library callable; `None` for one of the entry
/// module, which is lowered anyway.
fn library_function(f: FnId) -> Option<Callable> {
    f.unit.map(|u| Callable {
        unit: Some(u),
        item: f.item,
    })
}

/// The functions in a compile-time value (Rule 7.13).
pub(crate) fn functions_in(v: &Value, out: &mut Vec<FnRef>) {
    match v {
        Value::Function(f) => out.push(*f),
        Value::Variant(_, _, vs) | Value::Record(_, vs) | Value::Set(vs) => {
            vs.iter().for_each(|x| functions_in(x, out));
        }
        Value::Option(Some(x)) | Value::Output(x) => functions_in(x, out),
        _ => {}
    }
}

/// The functions that the values of the constants library callable `c`
/// refers to hold, its own module's (through other constants too) and
/// imported ones, each with the span of the reference.
pub(crate) fn held(c: Callable, units: &Units) -> Vec<(FnRef, Span)> {
    let Some(u) = c.unit else { return Vec::new() };
    let unit = &units.list[u.0 as usize];
    let view = unit.checked.view(&unit.module.tree);
    let mut within: Vec<Option<Span>> = unit
        .module
        .decl(c.item)
        .map(|d| Some(d.span))
        .into_iter()
        .collect();
    for k in constants(c, units) {
        if let Some(d) = unit.module.decl(k) {
            within.push(Some(d.span));
        }
    }
    held_in(&view, &unit.consts, &within, units)
}

/// The functions that the values of the constants `p` refers to inside
/// `within` (everywhere, for `None`) hold: its own, with values
/// `consts`, and imported ones; each with the reference's span.
pub(crate) fn held_in(
    p: &Program,
    consts: &HashMap<u32, Value>,
    within: &[Option<Span>],
    units: &Units,
) -> Vec<(FnRef, Span)> {
    let mut refs: Vec<(Span, Entity)> = p
        .res
        .entities
        .iter()
        .filter(|(s, _)| {
            within
                .iter()
                .any(|w| w.is_none_or(|w| w.start <= s.start && s.end <= w.end))
        })
        .map(|(s, e)| (*s, *e))
        .collect();
    refs.sort_by_key(|(s, _)| (s.start, s.end));
    let mut out = Vec::new();
    for (s, e) in refs {
        let value = match e {
            Entity::Const(d) => consts.get(&d.0),
            Entity::Imported(m, i) => units
                .of(p.table, m)
                .and_then(|u| units.list[u.0 as usize].consts.get(&i)),
            _ => None,
        };
        let mut fs = Vec::new();
        if let Some(v) = value {
            functions_in(v, &mut fs);
        }
        out.extend(fs.into_iter().map(|f| (f, s)));
    }
    out
}

/// The constants of its own module that library callable `c` refers to,
/// directly or through other constants, each once; none for one of the
/// entry module, whose constants are all lowered.
pub(crate) fn constants(c: Callable, units: &Units) -> Vec<u32> {
    let mut found: Vec<u32> = Vec::new();
    let Some(u) = c.unit else { return found };
    let unit = &units.list[u.0 as usize];
    let view = unit.checked.view(&unit.module.tree);
    let mut spans: Vec<Span> = unit
        .module
        .decl(c.item)
        .map(|d| d.span)
        .into_iter()
        .collect();
    while let Some(within) = spans.pop() {
        for (s, e) in &view.res.entities {
            if let Entity::Const(d) = *e
                && within.start <= s.start
                && s.end <= within.end
                && !found.contains(&d.0)
                && let Some(decl) = unit.module.decl(d.0)
            {
                found.push(d.0);
                spans.push(decl.span);
            }
        }
    }
    found.sort_unstable();
    found
}

/// The entry module's references to library callables, with their
/// spans, in source order; in its test blocks too if `tests`.
pub(crate) fn entry_uses(p: &Program, units: &Units, tests: bool) -> Vec<(Span, Callable)> {
    let skip = if tests { Vec::new() } else { hidden_spans(p) };
    let mut refs: Vec<(Span, Callable)> = p
        .res
        .entities
        .iter()
        .filter(|(s, _)| !within_any(&skip, **s))
        .filter_map(|(s, e)| match *e {
            Entity::Imported(m, i) => {
                let u = units.of(p.table, m)?;
                kind(units, u, i)?;
                Some((
                    *s,
                    Callable {
                        unit: Some(u),
                        item: i,
                    },
                ))
            }
            _ => None,
        })
        .collect();
    refs.sort_by_key(|(s, _)| (s.start, s.end));
    refs
}

/// Adds the library callables that `p` (of `unit`) refers to inside
/// `within` (everywhere, if `None`), in source order.
fn uses(
    p: &Program,
    within: Option<Span>,
    skip: &[Span],
    unit: Option<UnitId>,
    units: &Units,
    found: &mut Vec<Callable>,
) {
    let mut refs: Vec<(Span, Entity)> = p
        .res
        .entities
        .iter()
        .filter(|(s, _)| within.is_none_or(|w| w.start <= s.start && s.end <= w.end))
        .filter(|(s, _)| !within_any(skip, **s))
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

/// The spans of the test blocks' hidden declarations in `p`.
fn hidden_spans(p: &Program) -> Vec<Span> {
    p.module
        .items
        .iter()
        .filter_map(|i| match i {
            jobo_syntax::ast::TopItem::Decl(d) if crate::test_blocks::hidden(d).is_some() => {
                Some(d.span)
            }
            _ => None,
        })
        .collect()
}

/// Whether `s` lies within one of `spans`.
fn within_any(spans: &[Span], s: Span) -> bool {
    spans.iter().any(|w| w.start <= s.start && s.end <= w.end)
}
