//! Lowering an accepted entry module to the IR (`jobo-ir`, design
//! §4.4): functions, base blocks and keymap declarations as functions,
//! behaviors as control-flow graphs, and indicator bindings.

mod behavior;
mod expr;
mod reach;

use std::collections::HashMap;

use jobo_ir as ir;
use jobo_syntax::ast::{Decl, DeclKind, ExprKind, TopItem};

use crate::eval::Value;
use crate::hardware;
use crate::names::{DeclId, Entity};
use crate::program::Program;
use crate::units::Units;
use reach::{Callable, Index};

pub(crate) use expr::Lx;

/// The IR of the program and its symbols, or `None` when it uses
/// something the lowering does not handle yet (it never panics on an
/// accepted program). The IR holds the entry module's functions and
/// behaviors, then the library's that the program reaches (`reach`).
pub(crate) fn lower(
    p: &Program,
    consts: &HashMap<u32, Value>,
    units: &Units,
) -> Option<(ir::Program, ir::Symbols)> {
    let ks = p.table.program_keyset?;
    let keyset = &p.table.keysets[ks.0 as usize];
    let keys = keyset.keys.len() as u16;
    // The numbers of callables: the entry module's functions (with base
    // blocks and keymaps) and behaviors in declaration order, then the
    // library's in the order first reached.
    let mut index = Index::default();
    let entry = |item| Callable { unit: None, item };
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        match d.kind {
            DeclKind::Fn { .. } | DeclKind::Base { .. } | DeclKind::Keymap { .. } => {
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
    let reached = reach::reachable(p, units);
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
    let cx = expr::Names {
        p,
        consts,
        unit: None,
        units,
        index: &index,
        keys,
    };
    let mut program = ir::Program {
        keys,
        encoders: keyset.encoders.len() as u16,
        indicators: keyset.indicators.len() as u16,
        ..ir::Program::default()
    };
    let text = |names: &[jobo_syntax::ast::Name]| names.iter().map(|n| n.text.clone()).collect();
    let mut symbols = ir::Symbols {
        keys: text(&keyset.keys),
        encoders: text(&keyset.encoders),
        indicators: text(&keyset.indicators),
        ..ir::Symbols::default()
    };
    let mut ok = true;
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        ok &= callable(&cx, i as u32, d, None, &mut program, &mut symbols);
    }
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
        };
        let path = unit.path.join(".");
        ok &= match view.checked(c.item as usize) {
            Some(d) => callable(&ucx, c.item, d, Some(&path), &mut program, &mut symbols),
            None => false,
        };
    }
    // The keymap `main` names, and the bindings by indicator.
    program.keymap = main_keymap(p).and_then(|d| index.funcs.get(&entry(d.0)).copied())?;
    let off = ir::Function {
        params: 0,
        locals: 0,
        body: ir::Expr::Const(ir::Value::Bool(false)),
    };
    program.bindings = vec![off; keyset.indicators.len()];
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        if let DeclKind::Bind { target, value } = &d.kind
            && let Entity::Indicator(k, n) = p.entity(target.span)
            && k == ks
        {
            let mut lx = Lx::new(&cx);
            let e = lx.at(value, Some(&crate::types::Ty::Bool));
            ok &= !lx.unsupported;
            program.bindings[n as usize] = ir::Function {
                params: 0,
                locals: lx.next,
                body: e,
            };
        }
    }
    ok.then_some((program, symbols))
}

/// Lowers declaration `item` if it is a callable, adding it and its name
/// (qualified by `path` for a library's); false if it cannot be lowered.
fn callable(
    cx: &expr::Names,
    item: u32,
    d: &Decl,
    path: Option<&str>,
    program: &mut ir::Program,
    symbols: &mut ir::Symbols,
) -> bool {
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
        | DeclKind::Keymap { name: n, .. } => match expr::function(cx, DeclId(item), d) {
            Some(f) => {
                program.functions.push(f);
                symbols.functions.push(name(n));
                true
            }
            None => false,
        },
        DeclKind::Behavior { name: n, .. } => match behavior::behavior(cx, d) {
            Some(b) => {
                program.behaviors.push(b);
                symbols.behaviors.push(name(n));
                true
            }
            None => false,
        },
        _ => true,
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
