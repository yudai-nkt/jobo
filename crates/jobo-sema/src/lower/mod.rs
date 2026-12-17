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
use crate::test_blocks::{KeymapRef, TestBlocks};
use crate::units::{UnitId, Units};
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
/// if `tests`; also the callables' numbers. Its stages: numbering
/// ([`number`]), lowering the callables ([`lower_callables`]), and the
/// keymap and bindings ([`keymap_and_bindings`]).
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
    let n = number(p, consts, units, tests);
    let types = std::cell::RefCell::new(ir::Types::default());
    let sites = std::cell::RefCell::new(Vec::new());
    let cx = expr::Names {
        p,
        consts,
        unit: None,
        units,
        index: &n.index,
        keys,
        states: &n.states,
        types: &types,
        sites: &sites,
    };
    let mut program = ir::Program {
        keys,
        encoders: keyset.map_or(0, |k| k.encoders.len() as u16),
        indicators: keyset.map_or(0, |k| k.indicators.len() as u16),
        halves: keyset.map_or(0, |k| k.halves.len() as u16),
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
    let mut ok = lower_callables(&cx, &n, tests, &mut program, &mut symbols, out);
    ok &= keymap_and_bindings(&cx, tests, &mut program, out)?;
    program.types = types.take();
    // Behavior values are finite (Rule 7.10); a place in a library is
    // reported at `main`.
    let main = p.module.items.iter().find_map(|item| match item {
        TopItem::Decl(d) if matches!(d.kind, DeclKind::Main { .. }) => Some(d.span),
        _ => None,
    });
    ok &= crate::structures::check(
        &mut program,
        &sites.borrow(),
        main.unwrap_or(Span::new(0, 0)),
        out,
    );
    // The claims an activation holds are counted through the bounds of
    // `for` loops (Rule 7.27); a loop that claims, whose bound the count
    // cannot evaluate at some use, is left out (Rule 7.26), reported at
    // the loop, or at `main` for a loop in a library.
    if ok && let Err(ir::ForBound { site }) = ir::bounds(&program) {
        let at = match sites.borrow().get(site as usize) {
            Some((None, span)) => *span,
            _ => main.unwrap_or(Span::new(0, 0)),
        };
        not_run(vec![(at, Feature::ClaimLoopBound)], out);
        ok = false;
    }
    let index = n.index;
    ok.then_some((program, symbols, index))
}

/// What [`number`] gives: the numbers of everything the lowering names,
/// and what the later stages need to report failures.
struct Numbering<'a> {
    /// Callables (the entry module's in declaration order, then the
    /// library's in the order first reached), anonymous functions and
    /// type bases.
    index: Index,
    /// The shared state variables, in declaration order (Rule 3.6).
    states: HashMap<u32, u32>,
    /// The library callables the program reaches.
    reached: Vec<Callable>,
    /// The entry module's anonymous functions, in source order.
    anons: Vec<&'a jobo_syntax::ast::Expr>,
    /// The library's anonymous functions the program reaches, in order.
    library_anons: Vec<(UnitId, &'a jobo_syntax::ast::Expr)>,
    /// The callables that reach each library anonymous function: one
    /// that fails fails them all.
    anon_users: HashMap<(UnitId, u32), Vec<Callable>>,
    /// Where the entry module's constants hold each library anonymous
    /// function: a failure is reported there.
    anon_sites: HashMap<(UnitId, u32), Vec<Span>>,
}

/// Whether the entry module's item `i` is lowered: a test block's
/// hidden declaration only with the tests.
fn shown(p: &Program, i: usize, tests: bool) -> bool {
    tests || p.hidden(i as u32).is_none()
}

/// The first stage: numbers for the entry module's callables and states,
/// the library callables reached, the anonymous functions (the entry
/// module's, then the library's), and the type bases.
fn number<'a>(
    p: &'a Program,
    consts: &HashMap<u32, Value>,
    units: &'a Units,
    tests: bool,
) -> Numbering<'a> {
    let mut index = Index::default();
    let entry = |item| Callable { unit: None, item };
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i).filter(|_| shown(p, i, tests)) else {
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
        let Some(d) = p.checked(i).filter(|_| shown(p, i, tests)) else {
            continue;
        };
        anonymous_in(d, &mut anons);
    }
    for e in &anons {
        let n = (index.funcs.len() + index.anons.len()) as u32;
        index.anons.insert((None, e.span.start), n);
    }
    let mut library_anons: Vec<(UnitId, &jobo_syntax::ast::Expr)> = Vec::new();
    let mut anon_users: HashMap<(UnitId, u32), Vec<Callable>> = HashMap::new();
    for c in &reached {
        let Some(u) = c.unit else { continue };
        let module = &units.list[u.0 as usize].module;
        let Some(d) = module.decl(c.item) else {
            continue;
        };
        let mut found: Vec<(UnitId, &jobo_syntax::ast::Expr)> = Vec::new();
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
    let mut anon_sites: HashMap<(UnitId, u32), Vec<Span>> = HashMap::new();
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
    // `type_number` relies on a module's own types coming before its
    // mirrors, as declarations come before imports in the table.
    let ordered = |table: &crate::names::ModuleTable| {
        table
            .types
            .iter()
            .skip_while(|t| t.origin.is_none())
            .all(|t| t.origin.is_some())
    };
    debug_assert!(ordered(p.table));
    debug_assert!(units.list.iter().all(|u| ordered(&u.checked.table)));
    let own = |table: &crate::names::ModuleTable| {
        table.types.iter().filter(|t| t.origin.is_none()).count() as u32
    };
    let mut next_type = own(p.table);
    index.type_base.insert(None, 0);
    for (i, unit) in units.list.iter().enumerate() {
        index.type_base.insert(Some(UnitId(i as u32)), next_type);
        next_type += own(&unit.checked.table);
    }
    Numbering {
        index,
        states,
        reached,
        anons,
        library_anons,
        anon_users,
        anon_sites,
    }
}

/// The second stage: the entry module's callables and states' initial
/// values, then the library callables reached, then the anonymous
/// functions. A library callable fails, and is reported where the
/// program uses it, if it has an error, if it calls one that fails, or
/// if an anonymous function it reaches fails (Rule 9.1). Whether all
/// lowered.
fn lower_callables(
    cx: &expr::Names,
    n: &Numbering,
    tests: bool,
    program: &mut ir::Program,
    symbols: &mut ir::Symbols,
    out: &mut Vec<Diagnostic>,
) -> bool {
    let (p, units, keys) = (cx.p, cx.units, cx.keys);
    let mut ok = true;
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i).filter(|_| shown(p, i, tests)) else {
            continue;
        };
        if let Err(spans) = callable(cx, i as u32, d, None, program, symbols) {
            not_run(spans, out);
            ok = false;
        }
    }
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        if let DeclKind::State { name, .. } = &d.kind {
            match initial(cx, i as u32) {
                Some(v) => {
                    let ty = match cx.p.decl_ty(DeclId(i as u32)) {
                        Some(crate::infer::DeclTy::Value(t)) => cx.t(cx.p.types.get(*t)),
                        _ => cx.it(ir::Type::Unit),
                    };
                    program.states.push(v);
                    program.state_types.push(ty);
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
    for c in &n.reached {
        let Some(u) = c.unit else { continue };
        let unit = &units.list[u.0 as usize];
        let view = unit.checked.view(&unit.module.tree);
        let ucx = expr::Names {
            p: &view,
            consts: &unit.consts,
            unit: Some(u),
            units,
            index: &n.index,
            keys,
            states: &no_states,
            types: cx.types,
            sites: cx.sites,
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
                callable(&ucx, c.item, d, Some(&path), program, symbols).is_ok() && !has_error
            }
            None => false,
        };
        if !fine {
            failed.push(*c);
        }
    }
    // A library anonymous function that fails fails its callable.
    let mut library_functions = Vec::new();
    for &(u, e) in &n.library_anons {
        let unit = &units.list[u.0 as usize];
        let view = unit.checked.view(&unit.module.tree);
        let ucx = expr::Names {
            p: &view,
            consts: &unit.consts,
            unit: Some(u),
            units,
            index: &n.index,
            keys,
            states: &no_states,
            types: cx.types,
            sites: cx.sites,
        };
        match expr::anonymous(&ucx, e) {
            Ok(f) => library_functions.push(f),
            Err(_) => {
                let unit = Lx::new(cx).unit();
                library_functions.push(ir::Function {
                    params: 0,
                    locals: 0,
                    local_types: Vec::new(),
                    result: unit.ty,
                    body: unit,
                });
                for c in n.anon_users.get(&(u, e.span.start)).into_iter().flatten() {
                    if !failed.contains(c) {
                        failed.push(*c);
                    }
                }
                for span in n.anon_sites.get(&(u, e.span.start)).into_iter().flatten() {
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
        let more: Vec<Callable> = n
            .reached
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
    for e in &n.anons {
        match expr::anonymous(cx, e) {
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
    ok
}

/// The last stage: the keymap `main` names, and the bindings by
/// indicator (Rule 4.25). `None` if the program has no keymap to run;
/// otherwise whether all lowered.
fn keymap_and_bindings(
    cx: &expr::Names,
    tests: bool,
    program: &mut ir::Program,
    out: &mut Vec<Diagnostic>,
) -> Option<bool> {
    let p = cx.p;
    let entry = |item| Callable { unit: None, item };
    program.keymap = match main_keymap(p) {
        Some(d) => cx.index.funcs.get(&entry(d.0)).copied()?,
        // Without `main`, only assertions run, and no keymap.
        None if tests => 0,
        None => return None,
    };
    let bool_ = cx.it(ir::Type::Bool);
    let off = ir::Function {
        params: 0,
        locals: 0,
        local_types: Vec::new(),
        result: bool_,
        body: expr::mk(bool_, ir::ExprKind::Const(ir::Value::Bool(false))),
    };
    program.bindings = vec![off; program.indicators as usize];
    let mut ok = true;
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        if let DeclKind::Bind { target, value } = &d.kind
            && let Entity::Indicator(k, n) = p.entity(target.span)
            && Some(k) == p.table.program_keyset
        {
            let mut lx = Lx::new(cx);
            lx.here = value.span;
            let e = lx.at(value, Some(&crate::types::Ty::Bool));
            if !lx.gaps.is_empty() {
                not_run(std::mem::take(&mut lx.gaps), out);
                ok = false;
            }
            program.bindings[n as usize] = ir::Function {
                params: 0,
                locals: lx.next,
                local_types: lx.local_types(),
                result: bool_,
                body: e,
            };
        }
    }
    Some(ok)
}

/// The initial value of state `item`, at its declared type (Rule 3.6).
fn initial(cx: &expr::Names, item: u32) -> Option<ir::Value> {
    let v = expr::value(cx.consts.get(&item)?, cx)?;
    let declared = match cx.p.decl_ty(DeclId(item)) {
        Some(crate::infer::DeclTy::Value(t)) => cx.p.types.get(*t).clone(),
        _ => return None,
    };
    let lx = Lx::new(cx);
    let constant = |v| expr::mk(cx.it(ir::Type::Unit), ir::ExprKind::Const(v));
    let e = match expr::value_ty(&v) {
        Some(from) => lx.coerce(constant(v), &from, &declared),
        None => constant(v),
    };
    fold(e)
}

/// A constant made of coercions of a value, as that value.
fn fold(e: ir::Expr) -> Option<ir::Value> {
    match e.kind {
        ir::ExprKind::Const(v) => Some(v),
        ir::ExprKind::Coerce(k, x) => fold(*x).map(|v| v.coerced(k)),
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
