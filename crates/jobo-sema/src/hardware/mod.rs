//! The hardware layer (ch. 4): boards, connectors and hardware
//! declarations are data (Rule 4.1). They are lowered to plain structs,
//! with every pin reference resolved to an MCU pin (Rule 4.2), and the
//! rules of ch. 4 are checked on those.

mod board;
mod layout;
mod mcu;
mod wiring;

use jobo_syntax::ast::{Expr, ExprKind};

pub(crate) use mcu::MCUS;

use std::collections::HashMap;

use crate::diag::Diagnostic;
use crate::eval::Value;
use crate::names::{Entity, Lookup};
use crate::program::Program;

/// Checks the module's boards, connectors and hardware declarations.
pub(crate) fn check(p: &Program, consts: &HashMap<u32, Value>, out: &mut Vec<Diagnostic>) {
    let boards = board::boards(p, out);
    wiring::hardware_decls(p, &boards, consts, out);
}

/// What a module-level name refers to, if it is not ambiguous.
fn lookup(p: &Program, name: &str) -> Option<Entity> {
    match p.table.lookup(name)? {
        Lookup::Found(e) => Some(e),
        _ => None,
    }
}

/// What a name or a qualified name (`mcu.Virtual`) refers to.
fn entity_of(p: &Program, e: &Expr) -> Option<Entity> {
    match &e.kind {
        ExprKind::Name(n) => lookup(p, &n.text),
        ExprKind::Field { expr, name } => p.table.qualified(entity_of(p, expr)?, &name.text),
        _ => None,
    }
}
