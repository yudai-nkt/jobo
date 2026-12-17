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

/// What the input boundary, delivery and the engine need of `main`'s
/// hardware declaration `decl` (Rules 4.9, 4.11, 4.13), on `board`, the
/// board `main` chooses, or else the declaration's own board; and the
/// target that board names (`jobo_bytecode::target`). A declaration
/// written against a connector is lowered again on the chosen board, so
/// that its pins are that board's MCU pins; its diagnostics were given.
pub(crate) fn boundary(
    p: &Program,
    lowered: &Lowered,
    consts: &HashMap<u32, Value>,
    decl: crate::names::DeclId,
    board: Option<BoardRef>,
) -> Option<(jobo_ir::Hardware, (u32, u32))> {
    let h = lowered.hardware.iter().find(|h| h.decl == decl)?;
    let on_board = match (h.board, board) {
        (Some(BoardChoice::Open(_)), Some(b)) => {
            wiring::on_board(p, &lowered.boards, consts, decl, b, &mut Vec::new())
        }
        _ => None,
    };
    let h = on_board.as_ref().unwrap_or(h);
    let chosen = board.or(match h.board {
        Some(BoardChoice::Fixed(b)) => Some(b),
        _ => None,
    });
    let b = chosen.and_then(|b| lowered.boards.boards.get(&b));
    let scan_period = b.map_or(h.scan_period, |b| b.mcu.scan_period);
    let target = b.map_or((0, 0), |b| (b.mcu.id, b.bootloader.unwrap_or(0)));
    Some((wiring::boundary(h, scan_period), target))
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
