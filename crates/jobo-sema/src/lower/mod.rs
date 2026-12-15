//! Lowering an accepted entry module to the IR (`jobo-ir`, design
//! §4.4): functions, base blocks and keymap declarations as functions,
//! behaviors as control-flow graphs, and indicator bindings.

mod behavior;
mod expr;
mod reach;

use std::collections::HashMap;

use jobo_ir as ir;
use jobo_syntax::Span;
use jobo_syntax::ast::{Decl, DeclKind, ExprKind, TopItem};

use crate::diag::{DiagKind, Diagnostic};
use crate::eval::Value;
use crate::features::Feature;
use crate::hardware;
use crate::names::{DeclId, Entity};
use crate::program::Program;
use crate::test_blocks::{self, KeymapRef, TestBlocks};
use crate::units::Units;
use reach::{Callable, Index};

pub(crate) use expr::Lx;

/// The library anonymous function `f` is, with its unit.
fn library_anonymous(
    f: crate::eval::FnRef,
    units: &Units,
) -> Option<(crate::units::UnitId, &jobo_syntax::ast::Expr)> {
    let crate::eval::FnRef::Anon {
        unit: Some(u),
        start,
    } = f
    else {
        return None;
    };
    let module = &units.list[u.0 as usize].module;
    let mut found = Vec::new();
    for item in &module.tree.items {
        if let TopItem::Decl(d) = item {
            anonymous_in(d, &mut found);
        }
    }
    found
        .into_iter()
        .find(|e| e.span.start == start)
        .map(|e| (u, e))
}

/// The anonymous functions in `d`, in source order.
fn anonymous_in<'d>(d: &'d Decl, found: &mut Vec<&'d jobo_syntax::ast::Expr>) {
    crate::walk::decl(d, &mut |n| {
        if let crate::walk::Node::Expr(e) = n
            && matches!(e.kind, ExprKind::AnonFn { .. })
        {
            found.push(e);
        }
    });
}

/// The IR of the program and its symbols, or `None` when it uses
/// something the lowering does not handle yet (it never panics on an
/// accepted program). The IR holds the entry module's functions and
/// behaviors, then the library's that the program reaches (`reach`).
/// Test blocks are not part of it (Rule 10.15).
pub(crate) fn lower(
    p: &Program,
    consts: &HashMap<u32, Value>,
    units: &Units,
    out: &mut Vec<Diagnostic>,
) -> Option<(ir::Program, ir::Symbols)> {
    lower_with(p, consts, units, false, out).map(|(program, symbols, _)| (program, symbols))
}

/// The module's tests (Rule 6.12): the program with the test blocks'
/// hidden declarations, and each block. A module without `main` gives
/// one too: its blocks are assertions, which need no keymap.
pub(crate) fn lower_tests(
    p: &Program,
    consts: &HashMap<u32, Value>,
    units: &Units,
    blocks: &TestBlocks,
    out: &mut Vec<Diagnostic>,
) -> Option<ir::Tests> {
    let (program, symbols, index) = lower_with(p, consts, units, true, out)?;
    let entry = |item| Callable { unit: None, item };
    let mut tests = Vec::new();
    let mut ok = true;
    for b in &blocks.blocks {
        let kind = match &b.scenario {
            None => ir::TestKind::Assertions(
                b.assertions
                    .iter()
                    .map(|&(item, span)| {
                        Some(ir::Assertion {
                            function: *index.funcs.get(&entry(item))?,
                            at: span.start,
                        })
                    })
                    .collect::<Option<Vec<_>>>()?,
            ),
            Some(s) => {
                let keymap = match s.keymap {
                    Some(KeymapRef::Hidden(i) | KeymapRef::Named(i)) => {
                        *index.funcs.get(&entry(i))?
                    }
                    None => program.keymap,
                };
                let mut found = Vec::new();
                let lines = crate::scenario::lines(&symbols, &s.lines, b.name.span, &mut found);
                if !found.is_empty() {
                    out.append(&mut found);
                    ok = false;
                }
                ir::TestKind::Scenario {
                    keymap,
                    deferral_capacity: s.deferral_capacity.unwrap_or(program.deferral_capacity),
                    scenario: ir::Scenario { lines },
                }
            }
        };
        tests.push(ir::Test {
            name: b.name.text.clone(),
            kind,
        });
    }
    ok.then_some(ir::Tests {
        program,
        symbols,
        tests,
    })
}

/// The lowering of [`lower`], with the test blocks' hidden declarations
/// if `tests`; also the callables' numbers.
fn lower_with(
    p: &Program,
    consts: &HashMap<u32, Value>,
    units: &Units,
    tests: bool,
    out: &mut Vec<Diagnostic>,
) -> Option<(ir::Program, ir::Symbols, Index)> {
    // A module without `main` has no program keyset; only its tests are
    // lowered, and they name no key.
    let ks = p.table.program_keyset;
    if ks.is_none() && !tests {
        return None;
    }
    let keyset = ks.map(|k| &p.table.keysets[k.0 as usize]);
    let keys = keyset.map_or(0, |k| k.keys.len() as u16);
    // Whether declaration `d` is lowered: a test block's hidden one only
    // with the tests.
    let shown = |d: &Decl| tests || test_blocks::hidden(d).is_none();
    // The numbers of callables: the entry module's functions (with base
    // blocks and keymaps) and behaviors in declaration order, then the
    // library's in the order first reached.
    let mut index = Index::default();
    let entry = |item| Callable { unit: None, item };
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i).filter(|d| shown(d)) else {
            continue;
        };
        match d.kind {
            DeclKind::Fn { .. }
            | DeclKind::Base { .. }
            | DeclKind::Layer { .. }
            | DeclKind::Keymap { .. } => {
                let n = index.funcs.len() as u32;
                index.funcs.insert(entry(i as u32), n);
            }
            DeclKind::Behavior { .. } => {
                let n = index.behaviors.len() as u32;
                index.behaviors.insert(entry(i as u32), n);
            }
            _ => {}
        }
    }
    // The shared state variables, in declaration order (Rule 3.6).
    let mut states = HashMap::new();
    for i in 0..p.module.items.len() {
        if let Some(d) = p.checked(i)
            && let DeclKind::State { .. } = d.kind
        {
            let n = states.len() as u32;
            states.insert(i as u32, n);
        }
    }
    let reached = reach::reachable(p, consts, units, tests);
    for c in &reached {
        let Some(u) = c.unit else { continue };
        let list = match reach::kind(units, u, c.item) {
            Some(true) => &mut index.behaviors,
            Some(false) => &mut index.funcs,
            None => continue,
        };
        let n = list.len() as u32;
        list.insert(*c, n);
    }
    // The anonymous functions, after every named one: the entry
    // module's in source order, then those of the library callables
    // reached, in the order reached.
    let mut anons: Vec<&jobo_syntax::ast::Expr> = Vec::new();
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i).filter(|d| shown(d)) else {
            continue;
        };
        anonymous_in(d, &mut anons);
    }
    for e in &anons {
        let n = (index.funcs.len() + index.anons.len()) as u32;
        index.anons.insert((None, e.span.start), n);
    }
    let mut library_anons: Vec<(crate::units::UnitId, &jobo_syntax::ast::Expr)> = Vec::new();
    // The callables that reach each library anonymous function: one that
    // fails fails them all.
    let mut anon_users: HashMap<(crate::units::UnitId, u32), Vec<Callable>> = HashMap::new();
    for c in &reached {
        let Some(u) = c.unit else { continue };
        let module = &units.list[u.0 as usize].module;
        let Some(d) = module.decl(c.item) else {
            continue;
        };
        let mut found: Vec<(crate::units::UnitId, &jobo_syntax::ast::Expr)> = Vec::new();
        let mut written = Vec::new();
        anonymous_in(d, &mut written);
        found.extend(written.into_iter().map(|e| (u, e)));
        // And those the values of the constants it refers to hold (Rule
        // 7.13).
        for (f, _) in reach::held(*c, units) {
            if let Some(x) = library_anonymous(f, units) {
                found.push(x);
            }
        }
        for (v, e) in found {
            anon_users.entry((v, e.span.start)).or_default().push(*c);
            if index.anons.contains_key(&(Some(v), e.span.start)) {
                continue;
            }
            let n = (index.funcs.len() + index.anons.len()) as u32;
            index.anons.insert((Some(v), e.span.start), n);
            library_anons.push((v, e));
        }
    }
    // Those the values of the entry module's constants hold, with where
    // the entry module refers to them: a failure is reported there.
    let mut anon_sites: HashMap<(crate::units::UnitId, u32), Vec<Span>> = HashMap::new();
    for (f, span) in reach::held_in(p, consts, &[None], units) {
        let Some((v, e)) = library_anonymous(f, units) else {
            continue;
        };
        anon_sites.entry((v, e.span.start)).or_default().push(span);
        if index.anons.contains_key(&(Some(v), e.span.start)) {
            continue;
        }
        let n = (index.funcs.len() + index.anons.len()) as u32;
        index.anons.insert((Some(v), e.span.start), n);
        library_anons.push((v, e));
    }
    // Type numbers: the entry module's own types, then each unit's.
    let own = |table: &crate::names::ModuleTable| {
        table.types.iter().filter(|t| t.origin.is_none()).count() as u32
    };
    let mut next_type = own(p.table);
    index.type_base.insert(None, 0);
    for (i, unit) in units.list.iter().enumerate() {
        index
            .type_base
            .insert(Some(crate::units::UnitId(i as u32)), next_type);
        next_type += own(&unit.checked.table);
    }
    let cx = expr::Names {
        p,
        consts,
        unit: None,
        units,
        index: &index,
        keys,
        states: &states,
    };
    let mut program = ir::Program {
        keys,
        encoders: keyset.map_or(0, |k| k.encoders.len() as u16),
        indicators: keyset.map_or(0, |k| k.indicators.len() as u16),
        deferral_capacity: crate::assembly::deferral_capacity(p, consts)?,
        ..ir::Program::default()
    };
    let text = |names: &[jobo_syntax::ast::Name]| names.iter().map(|n| n.text.clone()).collect();
    let mut symbols = ir::Symbols {
        keys: keyset.map_or(Vec::new(), |k| text(&k.keys)),
        encoders: keyset.map_or(Vec::new(), |k| text(&k.encoders)),
        indicators: keyset.map_or(Vec::new(), |k| text(&k.indicators)),
        ..ir::Symbols::default()
    };
    let mut ok = true;
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i).filter(|d| shown(d)) else {
            continue;
        };
        if let Err(spans) = callable(&cx, i as u32, d, None, &mut program, &mut symbols) {
            not_run(spans, out);
            ok = false;
        }
    }
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        if let DeclKind::State { name, .. } = &d.kind {
            match initial(&cx, i as u32) {
                Some(v) => {
                    program.states.push(v);
                    symbols.states.push(name.text.clone());
                }
                None => {
                    not_run(vec![(name.span, Feature::NotRun)], out);
                    ok = false;
                }
            }
        }
    }
    let no_states = HashMap::new();
    let mut failed: Vec<Callable> = Vec::new();
    for c in &reached {
        let Some(u) = c.unit else { continue };
        let unit = &units.list[u.0 as usize];
        let view = unit.checked.view(&unit.module.tree);
        let ucx = expr::Names {
            p: &view,
            consts: &unit.consts,
            unit: Some(u),
            units,
            index: &index,
            keys,
            states: &no_states,
        };
        let path = unit.path.join(".");
        // A library declaration is trusted (Rule 9.1): one that has an
        // error or a gap fails, and is reported where it is used.
        let fine = match view.checked(c.item as usize) {
            Some(d) => {
                // An error in it, or in a constant it refers to.
                let has_error = unit.has_error_in(d.span)
                    || reach::constants(*c, units)
                        .iter()
                        .filter_map(|&k| unit.module.decl(k))
                        .any(|k| unit.has_error_in(k.span));
                callable(&ucx, c.item, d, Some(&path), &mut program, &mut symbols).is_ok()
                    && !has_error
            }
            None => false,
        };
        if !fine {
            failed.push(*c);
        }
    }
    // A library anonymous function that fails fails its callable.
    let mut library_functions = Vec::new();
    for &(u, e) in &library_anons {
        let unit = &units.list[u.0 as usize];
        let view = unit.checked.view(&unit.module.tree);
        let ucx = expr::Names {
            p: &view,
            consts: &unit.consts,
            unit: Some(u),
            units,
            index: &index,
            keys,
            states: &no_states,
        };
        match expr::anonymous(&ucx, e) {
            Ok(f) => library_functions.push(f),
            Err(_) => {
                library_functions.push(ir::Function {
                    params: 0,
                    locals: 0,
                    body: ir::Expr::Const(ir::Value::Unit),
                });
                for c in anon_users.get(&(u, e.span.start)).into_iter().flatten() {
                    if !failed.contains(c) {
                        failed.push(*c);
                    }
                }
                for span in anon_sites.get(&(u, e.span.start)).into_iter().flatten() {
                    out.push(Diagnostic::new(
                        *span,
                        DiagKind::LeftOut {
                            feature: Feature::Imported,
                        },
                    ));
                    ok = false;
                }
            }
        }
    }
    // A library callable that calls a failed one fails too.
    loop {
        let more: Vec<Callable> = reached
            .iter()
            .filter(|c| !failed.contains(c))
            .filter(|c| {
                reach::callees(**c, units)
                    .iter()
                    .any(|x| failed.contains(x))
            })
            .copied()
            .collect();
        if more.is_empty() {
            break;
        }
        failed.extend(more);
    }
    for e in anons {
        match expr::anonymous(&cx, e) {
            Ok(f) => {
                program.functions.push(f);
                symbols.functions.push(String::from("<anonymous>"));
            }
            Err(spans) => {
                not_run(spans, out);
                ok = false;
            }
        }
    }
    for f in library_functions {
        program.functions.push(f);
        symbols.functions.push(String::from("<anonymous>"));
    }
    for (span, c) in reach::entry_uses(p, units, tests) {
        if failed.contains(&c) {
            out.push(Diagnostic::new(
                span,
                DiagKind::LeftOut {
                    feature: Feature::Imported,
                },
            ));
            ok = false;
        }
    }
    // The keymap `main` names, and the bindings by indicator.
    program.keymap = match main_keymap(p) {
        Some(d) => index.funcs.get(&entry(d.0)).copied()?,
        // Without `main`, only assertions run, and no keymap.
        None if tests => 0,
        None => return None,
    };
    let off = ir::Function {
        params: 0,
        locals: 0,
        body: ir::Expr::Const(ir::Value::Bool(false)),
    };
    program.bindings = vec![off; program.indicators as usize];
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        if let DeclKind::Bind { target, value } = &d.kind
            && let Entity::Indicator(k, n) = p.entity(target.span)
            && Some(k) == ks
        {
            let mut lx = Lx::new(&cx);
            lx.here = value.span;
            let e = lx.at(value, Some(&crate::types::Ty::Bool));
            if !lx.gaps.is_empty() {
                not_run(std::mem::take(&mut lx.gaps), out);
                ok = false;
            }
            program.bindings[n as usize] = ir::Function {
                params: 0,
                locals: lx.next,
                body: e,
            };
        }
    }
    ok.then_some((program, symbols, index))
}

/// The initial value of state `item`, at its declared type (Rule 3.6).
fn initial(cx: &expr::Names, item: u32) -> Option<ir::Value> {
    let v = expr::value(cx.consts.get(&item)?, cx)?;
    let declared = match cx.p.decl_ty(DeclId(item)) {
        Some(crate::infer::DeclTy::Value(t)) => cx.p.types.get(*t).clone(),
        _ => return None,
    };
    let lx = Lx::new(cx);
    let e = match expr::value_ty(&v) {
        Some(from) => lx.coerce(ir::Expr::Const(v), &from, &declared),
        None => ir::Expr::Const(v),
    };
    fold(e)
}

/// A constant made of coercions of a value, as that value.
fn fold(e: ir::Expr) -> Option<ir::Value> {
    match e {
        ir::Expr::Const(v) => Some(v),
        ir::Expr::Coerce(k, x) => fold(*x).map(|v| v.coerced(k)),
        _ => None,
    }
}

/// What the lowering cannot handle is left out (Rule 7.26).
fn not_run(gaps: Vec<(Span, Feature)>, out: &mut Vec<Diagnostic>) {
    for (span, feature) in gaps {
        out.push(Diagnostic::new(span, DiagKind::LeftOut { feature }));
    }
}

/// Lowers declaration `item` if it is a callable, adding it and its name
/// (qualified by `path` for a library's); the spans of its gaps if it
/// cannot be lowered.
fn callable(
    cx: &expr::Names,
    item: u32,
    d: &Decl,
    path: Option<&str>,
    program: &mut ir::Program,
    symbols: &mut ir::Symbols,
) -> Result<(), Vec<(Span, Feature)>> {
    let name = |n: &jobo_syntax::ast::Name| match path {
        Some(path) => {
            let mut s = String::from(path);
            s.push('.');
            s.push_str(&n.text);
            s
        }
        None => n.text.clone(),
    };
    match &d.kind {
        DeclKind::Fn { name: n, .. }
        | DeclKind::Base { name: n, .. }
        | DeclKind::Layer { name: n, .. }
        | DeclKind::Keymap { name: n, .. } => match expr::function(cx, DeclId(item), d) {
            Ok(f) => {
                program.functions.push(f);
                symbols.functions.push(name(n));
                Ok(())
            }
            Err(spans) => Err(spans),
        },
        DeclKind::Behavior { name: n, .. } => {
            let b = behavior::behavior(cx, d)?;
            program.behaviors.push(b);
            symbols.behaviors.push(name(n));
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The keymap declaration `main` names.
fn main_keymap(p: &Program) -> Option<DeclId> {
    p.module.items.iter().find_map(|item| match item {
        TopItem::Decl(d) => match &d.kind {
            DeclKind::Main { value } => match &value.kind {
                ExprKind::Record { fields, .. } => fields.iter().find_map(|(l, e)| {
                    match (l.text.as_str(), hardware::entity_of(p, e)) {
                        ("keymap", Some(Entity::Keymap(d))) => Some(d),
                        _ => None,
                    }
                }),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    })
}
