//! What joins the parts of a program: `main` (Rules 8.1, 10.10, 10.11),
//! keymap declarations (Rule 10.12) and indicator bindings (Rules 4.25,
//! 10.13).

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::{DeclKind, Expr, ExprKind, KeymapForm, TopItem};

use crate::diag::{DiagKind, Diagnostic, Expected};
use crate::eval::Value;
use crate::hardware::{self, BoardChoice, BoardRef, Lowered};
use crate::names::{DeclId, Entity};
use crate::program::Program;
use crate::types::Ty;
use crate::walk::{self, Node};

/// `main`'s deferral capacity (Rule 5.13), or the default of 16 (Rule
/// 9.4); `None` if `main` gives one that is not a positive `Int`.
pub(crate) fn deferral_capacity(p: &Program, consts: &HashMap<u32, Value>) -> Option<u32> {
    let field = p.module.items.iter().find_map(|item| match item {
        TopItem::Decl(d) => match &d.kind {
            DeclKind::Main { value } => match &value.kind {
                ExprKind::Record { fields, .. } => fields
                    .iter()
                    .find(|(l, _)| l.text == "deferral_capacity")
                    .map(|(_, e)| e),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    });
    match field {
        None => Some(16),
        Some(e) => match capacity_value(p, consts, e) {
            Some(Value::Int(n)) if n >= 1 => u32::try_from(n).ok(),
            _ => None,
        },
    }
}

/// The value of a field of `main`: a literal or a constant (Rule 10.11).
fn capacity_value(p: &Program, consts: &HashMap<u32, Value>, e: &Expr) -> Option<Value> {
    match &e.kind {
        ExprKind::Int(n) => i32::try_from(*n).ok().map(Value::Int),
        ExprKind::Name(_) => match hardware::entity_of(p, e)? {
            Entity::Const(id) => consts.get(&id.0).cloned(),
            _ => None,
        },
        _ => None,
    }
}

/// Checks the entry module's `main`; gives its hardware declaration
/// and the board `main` chooses for it, if any (Rule 10.10).
pub(crate) fn check(
    p: &Program,
    lowered: &Lowered,
    consts: &HashMap<u32, Value>,
    out: &mut Vec<Diagnostic>,
) -> Option<MainHardware> {
    keymap_calls(p, out);
    let mains: Vec<(usize, Span, &Expr)> = (0..p.module.items.len())
        .filter_map(|i| match p.checked(i) {
            Some(d) => match &d.kind {
                DeclKind::Main { value } => Some((i, d.span, value)),
                _ => None,
            },
            None => None,
        })
        .collect();
    let Some(&(_, first, value)) = mains.first() else {
        return None; // a module, not an entry module
    };
    for &(_, span, _) in &mains[1..] {
        out.push(Diagnostic::new(span, DiagKind::SecondMain { first }));
    }
    let chosen = main(p, lowered, consts, value, out);
    if chosen.is_some() {
        bindings(p, out);
    }
    chosen
}

/// `main`'s hardware declaration, and the board `main` chooses.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MainHardware {
    pub decl: DeclId,
    pub board: Option<BoardRef>,
    /// Where `main` names the board.
    pub board_span: Option<Span>,
}

/// Checks `main`'s fields; the program's hardware, if it is known.
fn main(
    p: &Program,
    lowered: &Lowered,
    consts: &HashMap<u32, Value>,
    value: &Expr,
    out: &mut Vec<Diagnostic>,
) -> Option<MainHardware> {
    let fields = match &value.kind {
        ExprKind::Record { path, fields } if path.last().is_some_and(|n| n.text == "Firmware") => {
            fields
        }
        _ => {
            out.push(Diagnostic::new(
                value.span,
                DiagKind::NotA {
                    expected: Expected::Firmware,
                },
            ));
            return None;
        }
    };
    let mut seen: Vec<(&str, Span)> = Vec::new();
    let mut hw: Option<DeclId> = None;
    let mut board: Option<(BoardRef, Span)> = None;
    let mut keymap_seen = false;
    let mut broken = false;
    let not_a = |e: &Expr, expected, out: &mut Vec<Diagnostic>| {
        out.push(Diagnostic::new(e.span, DiagKind::NotA { expected }));
    };
    for (label, e) in fields {
        // The first of a field given twice counts, as for the program's
        // keyset.
        if let Some(&(_, first)) = seen.iter().find(|(l, _)| *l == label.text) {
            out.push(Diagnostic::new(
                label.span,
                DiagKind::DuplicateSetting { first },
            ));
            continue;
        }
        seen.push((&label.text, label.span));
        match (label.text.as_str(), hardware::entity_of(p, e)) {
            ("hardware", Some(Entity::Hardware(d))) => hw = Some(d),
            ("keymap", Some(Entity::Keymap(d))) => {
                keymap_seen = true;
                if further_params(p, d) {
                    out.push(Diagnostic::new(e.span, DiagKind::KeymapParams));
                } else if !takes_program_source(p, d) {
                    out.push(Diagnostic::new(e.span, DiagKind::KeymapSource));
                }
            }
            ("board", Some(b)) if lowered.boards.board_of(b).is_some() => {
                board = lowered.boards.board_of(b).map(|r| (r, e.span));
            }
            // Already reported by naming, or a name of nothing.
            ("hardware", Some(Entity::Error) | None) => {
                // With no hardware, naming leaves upper names unreported
                // (they could be the keyset's); this one is the cause.
                if let ExprKind::Name(n) = &e.kind
                    && p.table.program_unknown
                    && !p.table.names.contains_key(&n.text)
                {
                    out.push(Diagnostic::new(e.span, DiagKind::UnknownName));
                }
                broken = true;
            }
            ("board", Some(Entity::Error) | None) => broken = true,
            ("keymap", Some(Entity::Error) | None) => keymap_seen = true,
            ("hardware", _) => {
                not_a(e, Expected::Hardware, out);
                broken = true;
            }
            ("keymap", _) => {
                not_a(e, Expected::Keymap, out);
                keymap_seen = true;
            }
            ("board", _) => {
                not_a(e, Expected::Board, out);
                broken = true;
            }
            // A compile-time positive `Int` (Rules 5.13, 10.11).
            ("deferral_capacity", _) => match capacity_value(p, consts, e) {
                Some(Value::Int(n)) if n >= 1 => {}
                Some(Value::Int(_)) => {
                    out.push(Diagnostic::new(e.span, DiagKind::BadDeferralCapacity))
                }
                _ => not_a(e, Expected::Int, out),
            },
            _ => out.push(Diagnostic::new(label.span, DiagKind::UnknownField)),
        }
    }
    if hw.is_none() && !broken || !keymap_seen {
        out.push(Diagnostic::new(value.span, DiagKind::MissingField));
    }
    let hw = hw?;
    // The board (Rule 10.10).
    let choice = lowered
        .hardware
        .iter()
        .find(|h| h.decl == hw)
        .and_then(|h| h.board);
    match (choice, board) {
        (Some(BoardChoice::Open(_)), None) => {
            out.push(Diagnostic::new(value.span, DiagKind::BoardNotChosen))
        }
        (Some(BoardChoice::Open(c)), Some((b, span))) => {
            let implements = lowered
                .boards
                .boards
                .get(&b)
                .is_some_and(|board| board.implements.iter().any(|(id, _)| *id == c));
            if implements {
                hardware::check_on_board(p, lowered, consts, hw, b, out);
            } else if lowered.boards.boards.contains_key(&b) {
                let connector = lowered
                    .boards
                    .connectors
                    .get(&c)
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                out.push(Diagnostic::new(
                    span,
                    DiagKind::BoardLacksConnector { connector },
                ));
            }
        }
        (Some(BoardChoice::Fixed(_)), Some((_, span))) => {
            out.push(Diagnostic::new(span, DiagKind::BoardNotOpen))
        }
        _ => {}
    }
    Some(MainHardware {
        decl: hw,
        board: board.map(|(b, _)| b),
        board_span: board.map(|(_, s)| s),
    })
}

/// Whether keymap declaration `d`'s one parameter has the program's
/// type `InputSource` (Rule 10.11).
fn takes_program_source(p: &Program, d: DeclId) -> bool {
    let Some(ks) = p.table.program_keyset else {
        return true; // nothing to compare with; reported at `main`
    };
    match p.decl_ty(d) {
        Some(crate::infer::DeclTy::Callable { params, .. }) => params.first().is_none_or(|q| {
            matches!(p.types.get(q.ty), Ty::InputSource(k) if *k == ks)
                || matches!(p.types.get(q.ty), Ty::Error)
        }),
        _ => true,
    }
}

/// Whether keymap declaration `d` has parameters after its input
/// source (Rule 10.12).
fn further_params(p: &Program, d: DeclId) -> bool {
    match &p.module.items[d.0 as usize] {
        TopItem::Decl(decl) => match &decl.kind {
            DeclKind::Keymap {
                form: KeymapForm::Expr { params, .. },
                ..
            } => params.len() > 1,
            _ => false,
        },
        _ => false,
    }
}

/// Each indicator of the program's keyset has exactly one binding
/// (Rules 4.25, 10.13).
fn bindings(p: &Program, out: &mut Vec<Diagnostic>) {
    let Some(ks) = p.table.program_keyset else {
        return;
    };
    let indicators = &p.table.keysets[ks.0 as usize].indicators;
    let mut first: Vec<Option<Span>> = vec![None; indicators.len()];
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        let DeclKind::Bind { target, .. } = &d.kind else {
            continue;
        };
        if let Entity::Indicator(k, n) = p.entity(target.span)
            && k == ks
        {
            match first[n as usize] {
                Some(f) => out.push(Diagnostic::new(
                    target.span,
                    DiagKind::SecondBinding { first: f },
                )),
                None => first[n as usize] = Some(target.span),
            }
        }
    }
    for (name, bound) in indicators.iter().zip(&first) {
        if bound.is_none() {
            out.push(Diagnostic::new(
                name.span,
                DiagKind::NoBinding {
                    indicator: name.text.clone(),
                },
            ));
        }
    }
}

/// Only a keymap declaration calls one (Rule 10.12).
fn keymap_calls(p: &Program, out: &mut Vec<Diagnostic>) {
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        if matches!(d.kind, DeclKind::Keymap { .. }) {
            continue;
        }
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n
                && let ExprKind::Call { callee, .. } = &e.kind
                && let Entity::Keymap(_) = p.entity(callee.span)
            {
                out.push(Diagnostic::new(callee.span, DiagKind::KeymapCall));
            }
        });
    }
}
