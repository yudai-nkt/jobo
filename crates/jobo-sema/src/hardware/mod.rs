//! The hardware layer (ch. 4): boards, connectors and hardware
//! declarations are data (Rule 4.1). They are lowered to plain structs,
//! with every pin reference resolved to an MCU pin (Rule 4.2), and the
//! rules of ch. 4 are checked on those.

mod board;
mod layout;
mod mcu;
mod wiring;

use jobo_syntax::ast::{Expr, ExprKind};

pub(crate) use board::{BoardRef, Boards, boards};
pub(crate) use mcu::{BOOTLOADERS, MCUS};
pub(crate) use wiring::{BoardChoice, Hardware};

use std::collections::HashMap;

use crate::diag::Diagnostic;
use crate::eval::Value;
use crate::names::{Entity, Lookup};
use crate::program::Program;

/// The module's boards, connectors and hardware declarations, lowered.
pub(crate) struct Lowered {
    pub boards: Boards,
    pub hardware: Vec<Hardware>,
}

/// Checks the module's boards, connectors and hardware declarations.
pub(crate) fn check(
    p: &Program,
    units: &crate::units::Units,
    consts: &HashMap<u32, Value>,
    out: &mut Vec<Diagnostic>,
) -> Lowered {
    let boards = board::boards(p, units, out);
    let hardware = wiring::hardware_decls(p, &boards, consts, out);
    Lowered { boards, hardware }
}

/// What the input boundary needs of `main`'s hardware declaration
/// `decl` (Rules 4.9, 4.11, 4.13), scanned by the MCU of `board`, the
/// board `main` chooses, or else of the declaration's own board.
pub(crate) fn boundary(
    lowered: &Lowered,
    decl: crate::names::DeclId,
    board: Option<BoardRef>,
) -> Option<jobo_ir::Hardware> {
    let h = lowered.hardware.iter().find(|h| h.decl == decl)?;
    let scan_period = board
        .and_then(|b| lowered.boards.boards.get(&b))
        .map_or(h.scan_period, |b| b.mcu.scan_period);
    Some(wiring::boundary(h, scan_period))
}

/// Checks the hardware declaration `decl`, written against a connector,
/// on the board `main` chooses (Rule 10.10): what the connector alone
/// could not tell, such as a pin the board reserves. Diagnostics already
/// given are not repeated.
pub(crate) fn check_on_board(
    p: &Program,
    lowered: &Lowered,
    consts: &HashMap<u32, Value>,
    decl: crate::names::DeclId,
    board: BoardRef,
    out: &mut Vec<Diagnostic>,
) {
    let mut found = Vec::new();
    wiring::on_board(p, &lowered.boards, consts, decl, board, &mut found);
    for d in found {
        if !out
            .iter()
            .any(|e| e.span == d.span && e.kind.code() == d.kind.code())
        {
            out.push(d);
        }
    }
}

/// What a module-level name refers to, if it is not ambiguous.
fn lookup(p: &Program, name: &str) -> Option<Entity> {
    match p.table.lookup(name)? {
        Lookup::Found(e) => Some(e),
        _ => None,
    }
}

/// What a name or a qualified name (`mcu.Virtual`) refers to.
pub(crate) fn entity_of(p: &Program, e: &Expr) -> Option<Entity> {
    match &e.kind {
        ExprKind::Name(n) => lookup(p, &n.text),
        ExprKind::Field { expr, name } => p.table.qualified(entity_of(p, expr)?, &name.text),
        _ => None,
    }
}
