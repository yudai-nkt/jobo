//! Lowering an accepted entry module to the IR (`jobo-ir`, design
//! §4.4): functions, base blocks and keymap declarations as functions,
//! behaviors as control-flow graphs, and indicator bindings.

mod behavior;
mod expr;

use std::collections::HashMap;

use jobo_ir as ir;
use jobo_syntax::ast::{DeclKind, ExprKind, TopItem};

use crate::eval::Value;
use crate::hardware::{self, Lowered};
use crate::names::{DeclId, Entity};
use crate::program::Program;

pub(crate) use expr::Lx;

/// The IR of the program, or `None` when it uses something the lowering
/// does not handle yet (it never panics on an accepted program).
pub(crate) fn lower(
    p: &Program,
    consts: &HashMap<u32, Value>,
    _hw: &Lowered,
) -> Option<ir::Program> {
    let ks = p.table.program_keyset?;
    let keyset = &p.table.keysets[ks.0 as usize];
    let keys = keyset.keys.len() as u16;
    // Indices of callables: functions (with base blocks and keymaps) and
    // behaviors, in declaration order.
    let mut funcs: HashMap<u32, u32> = HashMap::new();
    let mut behaviors: HashMap<u32, u32> = HashMap::new();
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        match d.kind {
            DeclKind::Fn { .. } | DeclKind::Base { .. } | DeclKind::Keymap { .. } => {
                let n = funcs.len() as u32;
                funcs.insert(i as u32, n);
            }
            DeclKind::Behavior { .. } => {
                let n = behaviors.len() as u32;
                behaviors.insert(i as u32, n);
            }
            _ => {}
        }
    }
    let cx = expr::Names {
        p,
        consts,
        funcs: &funcs,
        behaviors: &behaviors,
        keys,
    };
    let mut program = ir::Program {
        keys,
        encoders: keyset.encoders.len() as u16,
        indicators: keyset.indicators.len() as u16,
        ..ir::Program::default()
    };
    let mut ok = true;
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        match &d.kind {
            DeclKind::Fn { .. } | DeclKind::Base { .. } | DeclKind::Keymap { .. } => {
                match expr::function(&cx, DeclId(i as u32), d) {
                    Some(f) => program.functions.push(f),
                    None => ok = false,
                }
            }
            DeclKind::Behavior { .. } => match behavior::behavior(&cx, d) {
                Some(b) => program.behaviors.push(b),
                None => ok = false,
            },
            _ => {}
        }
    }
    // The keymap `main` names, and the bindings by indicator.
    program.keymap = main_keymap(p).and_then(|d| funcs.get(&d.0).copied())?;
    let off = ir::Function {
        name: String::new(),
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
                name: String::new(),
                params: 0,
                locals: lx.next,
                body: e,
            };
        }
    }
    ok.then_some(program)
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
