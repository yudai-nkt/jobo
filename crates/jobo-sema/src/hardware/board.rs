//! Boards and connectors (Rules 4.2, 10.10), lowered to plain data with
//! every pin an index of the board's MCU.

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::{Decl, DeclKind, Expr, ExprKind, Name, Part, PartKind, Type};

use super::mcu::{McuDesc, mcu_pin};
use super::{BOOTLOADERS, MCUS, entity_of, lookup};
use crate::diag::{DiagKind, Diagnostic, Expected, Setting};
use crate::names::{DeclId, Entity};
use crate::program::Program;
use crate::units::Units;

/// A board or connector: one of the module's own declarations, or an
/// exported declaration of an imported module (its index in the
/// module's `imported` list, and its item there).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BoardRef {
    Local(DeclId),
    Imported(u32, u32),
}

/// What a connector position is for (ch. 4, Concepts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PositionKind {
    Io,
    Power,
    Ground,
}

#[derive(Debug, Clone)]
pub(crate) struct Connector {
    pub name: String,
    pub positions: Vec<(String, PositionKind)>,
}

#[derive(Debug, Clone)]
pub(crate) struct Board {
    pub mcu: &'static McuDesc,
    /// The names the board prints, with their MCU pins.
    pub printed: Vec<(String, u32)>,
    /// Each connector the board implements, with its general-purpose
    /// positions' MCU pins.
    pub implements: Vec<(BoardRef, Vec<(String, u32)>)>,
    /// Pins the board itself reserves.
    pub reserved: Vec<u32>,
    /// On-board parts and their pins.
    pub parts: Vec<(String, u32)>,
    /// The bootloader it names, by its number in the bytecode
    /// (`jobo_bytecode::target`), if any (Rule 10.10).
    pub bootloader: Option<u32>,
}

impl Board {
    /// The MCU pin a printed name or an MCU pin name denotes.
    pub(crate) fn pin(&self, name: &str) -> Option<u32> {
        mcu_pin(self.mcu, name).or_else(|| {
            self.printed
                .iter()
                .find(|(n, _)| n == name)
                .map(|&(_, p)| p)
        })
    }
}

/// The lowered boards and connectors of the module, its own and those
/// of the modules it imports (Rule 10.10). A board whose MCU is missing
/// or unknown is absent, and so is anything that refers to it: its error
/// has been reported.
#[derive(Debug, Default, Clone)]
pub(crate) struct Boards {
    pub boards: HashMap<BoardRef, Board>,
    pub connectors: HashMap<BoardRef, Connector>,
}

impl Boards {
    /// The board an entity names, if it is one.
    pub(crate) fn board_of(&self, e: Entity) -> Option<BoardRef> {
        let r = match e {
            Entity::Board(d) => BoardRef::Local(d),
            Entity::Imported(m, i) => BoardRef::Imported(m, i),
            _ => return None,
        };
        self.boards.contains_key(&r).then_some(r)
    }

    /// The connector an entity names, if it is one.
    pub(crate) fn connector_of(&self, e: Entity) -> Option<BoardRef> {
        let r = match e {
            Entity::Connector(d) => BoardRef::Local(d),
            Entity::Imported(m, i) => BoardRef::Imported(m, i),
            _ => return None,
        };
        self.connectors.contains_key(&r).then_some(r)
    }
}

/// `r`, a reference of the unit that is `p.table.imported[m]`, as `p`
/// sees it; `None` for a declaration of a module `p` does not import.
fn translate(p: &Program, units: &Units, m: u32, r: BoardRef) -> Option<BoardRef> {
    match r {
        BoardRef::Local(d) => Some(BoardRef::Imported(m, d.0)),
        BoardRef::Imported(theirs, i) => {
            let u = units.of(p.table, m)?;
            let path = &units.list[u.0 as usize]
                .checked
                .table
                .imported
                .get(theirs as usize)?
                .path;
            let ours = p.table.imported.iter().position(|x| &x.path == path)?;
            Some(BoardRef::Imported(ours as u32, i))
        }
    }
}

/// The boards and connectors `p` declares, and the exported ones of the
/// modules it imports, as their own units lowered them.
pub(crate) fn boards(p: &Program, units: &Units, out: &mut Vec<Diagnostic>) -> Boards {
    let mut b = Boards::default();
    for m in 0..p.table.imported.len() as u32 {
        let Some(u) = units.of(p.table, m) else {
            continue;
        };
        let module = &p.table.imported[m as usize];
        let theirs = &units.list[u.0 as usize].boards;
        let exported = |r: &BoardRef| match r {
            BoardRef::Local(d) => module.exports_item(d.0),
            BoardRef::Imported(..) => false,
        };
        for (r, c) in theirs.connectors.iter().filter(|(r, _)| exported(r)) {
            if let Some(r) = translate(p, units, m, *r) {
                b.connectors.insert(r, c.clone());
            }
        }
        for (r, board) in theirs.boards.iter().filter(|(r, _)| exported(r)) {
            let mut board = board.clone();
            board.implements = board
                .implements
                .into_iter()
                .filter_map(|(c, mapped)| Some((translate(p, units, m, c)?, mapped)))
                .collect();
            if let Some(r) = translate(p, units, m, *r) {
                b.boards.insert(r, board);
            }
        }
    }
    // Connectors first: a board refers to them.
    for i in 0..p.module.items.len() {
        if let Some(Decl {
            kind: DeclKind::Connector { name, parts, .. },
            ..
        }) = p.checked(i)
        {
            b.connectors.insert(
                BoardRef::Local(DeclId(i as u32)),
                connector(name, parts, out),
            );
        }
    }
    for i in 0..p.module.items.len() {
        if let Some(Decl {
            kind:
                DeclKind::Board {
                    name,
                    implements,
                    parts,
                },
            ..
        }) = p.checked(i)
            && let Some(board) = board(p, &b, name, implements, parts, out)
        {
            b.boards.insert(BoardRef::Local(DeclId(i as u32)), board);
        }
    }
    b
}

fn connector(name: &Name, parts: &[Part], out: &mut Vec<Diagnostic>) -> Connector {
    let mut positions = Vec::new();
    for part in parts {
        match &part.kind {
            PartKind::Section {
                name,
                second: None,
                parts,
            } if name.text == "positions" => {
                for pos in parts {
                    match &pos.kind {
                        PartKind::Setting { label, value } => match position_kind(value) {
                            Some(kind) => positions.push((label.text.clone(), kind)),
                            None => out.push(Diagnostic::new(
                                value.span,
                                DiagKind::NotA {
                                    expected: Expected::PositionKind,
                                },
                            )),
                        },
                        _ => out.push(Diagnostic::new(pos.span, DiagKind::UnknownSetting)),
                    }
                }
            }
            _ => out.push(Diagnostic::new(part.span, DiagKind::UnknownSetting)),
        }
    }
    Connector {
        name: name.text.clone(),
        positions,
    }
}

fn position_kind(e: &Expr) -> Option<PositionKind> {
    match &e.kind {
        ExprKind::Name(n) => match n.text.as_str() {
            "Io" => Some(PositionKind::Io),
            "Power" => Some(PositionKind::Power),
            "Ground" => Some(PositionKind::Ground),
            _ => None,
        },
        _ => None,
    }
}

fn board(
    p: &Program,
    b: &Boards,
    name: &Name,
    implements: &[Type],
    parts: &[Part],
    out: &mut Vec<Diagnostic>,
) -> Option<Board> {
    // The connectors it implements, by the name their section has.
    let mut connectors: Vec<(String, BoardRef)> = Vec::new();
    for t in implements {
        let Type::Path { path, span, .. } = t else {
            continue;
        };
        let last = path.last()?;
        let found = lookup(p, &last.text);
        match found {
            Some(e) if b.connector_of(e).is_some() => {
                connectors.push((last.text.clone(), b.connector_of(e)?))
            }
            Some(Entity::Error) => {}
            Some(_) => out.push(Diagnostic::new(
                *span,
                DiagKind::NotA {
                    expected: Expected::Connector,
                },
            )),
            None => out.push(Diagnostic::new(*span, DiagKind::UnknownName)),
        }
    }
    // The MCU, which every pin is resolved against.
    let mut mcu = None;
    let mut mcu_given = false;
    for part in parts {
        if let PartKind::Setting { label, value } = &part.kind
            && label.text == "mcu"
        {
            mcu_given = true;
            match entity_of(p, value) {
                Some(Entity::Mcu(i)) => mcu = Some(MCUS[i as usize]),
                Some(Entity::Error) => {}
                _ => out.push(Diagnostic::new(
                    value.span,
                    DiagKind::NotA {
                        expected: Expected::Mcu,
                    },
                )),
            }
        }
    }
    if !mcu_given {
        out.push(Diagnostic::new(
            name.span,
            DiagKind::MissingSetting { name: Setting::Mcu },
        ));
    }
    let mut board = Board {
        mcu: mcu?,
        printed: Vec::new(),
        implements: Vec::new(),
        reserved: Vec::new(),
        parts: Vec::new(),
        bootloader: None,
    };
    let mut sections: Vec<(BoardRef, Vec<(String, u32)>)> = Vec::new();
    // The positions each section names, resolved or not.
    let mut named: Vec<(BoardRef, String)> = Vec::new();
    let mut seen: Vec<(&str, Span)> = Vec::new();
    let mut printed: Vec<(&str, Span)> = Vec::new();
    // Printed names first: the other parts may use them, in any order.
    let is_pins = |part: &Part| matches!(&part.kind, PartKind::Section { name, second: None, .. } if name.text == "pins");
    let ordered = parts
        .iter()
        .filter(|p| is_pins(p))
        .chain(parts.iter().filter(|p| !is_pins(p)));
    for part in ordered {
        let label = match &part.kind {
            PartKind::Setting { label, .. } => Some(label),
            PartKind::Section { name, .. } => Some(name),
            _ => None,
        };
        if let Some(label) = label {
            if let Some(&(_, first)) = seen.iter().find(|(l, _)| *l == label.text) {
                out.push(Diagnostic::new(
                    label.span,
                    DiagKind::DuplicateSetting { first },
                ));
                continue;
            }
            seen.push((&label.text, label.span));
        }
        match &part.kind {
            PartKind::Setting { label, .. } if label.text == "mcu" => {}
            PartKind::Setting { label, value } if label.text == "bootloader" => {
                match entity_of(p, value) {
                    Some(Entity::Bootloader(i)) => {
                        board.bootloader = Some(BOOTLOADERS[i as usize].id);
                    }
                    Some(Entity::Error) => {}
                    _ => out.push(Diagnostic::new(
                        value.span,
                        DiagKind::NotA {
                            expected: Expected::Bootloader,
                        },
                    )),
                }
            }
            PartKind::Setting { label, value } if label.text == "reserved" => {
                let ExprKind::List(pins) = &value.kind else {
                    out.push(Diagnostic::new(
                        value.span,
                        DiagKind::NotA {
                            expected: Expected::PinList,
                        },
                    ));
                    continue;
                };
                for pin in pins {
                    if let Some(i) = pin_of(&board, pin, out) {
                        board.reserved.push(i);
                    }
                }
            }
            PartKind::Section {
                name: section,
                second: None,
                parts: wirings,
            } if section.text == "pins" || section.text == "parts" => {
                for w in wirings {
                    let PartKind::Wiring { name, value } = &w.kind else {
                        out.push(Diagnostic::new(w.span, DiagKind::UnknownSetting));
                        continue;
                    };
                    if section.text == "pins" {
                        if mcu_pin(board.mcu, &name.text).is_some() {
                            out.push(Diagnostic::new(name.span, DiagKind::ShadowsPin));
                            continue;
                        }
                        if let Some(&(_, first)) = printed.iter().find(|(n, _)| *n == name.text) {
                            out.push(Diagnostic::new(
                                name.span,
                                DiagKind::DuplicateName { first },
                            ));
                            continue;
                        }
                        printed.push((&name.text, name.span));
                    }
                    if let Some(i) = pin_of(&board, value, out) {
                        let entry = (name.text.clone(), i);
                        if section.text == "pins" {
                            board.printed.push(entry);
                        } else {
                            board.parts.push(entry);
                        }
                    }
                }
            }
            PartKind::Section {
                name: section,
                second: None,
                parts: wirings,
            } if connectors.iter().any(|(n, _)| *n == section.text) => {
                let id = connectors
                    .iter()
                    .find(|(n, _)| *n == section.text)
                    .map(|&(_, id)| id)?;
                let mut mapped = Vec::new();
                let io = |pos: &str| {
                    b.connectors.get(&id).is_some_and(|c| {
                        c.positions
                            .iter()
                            .any(|(n, k)| n == pos && *k == PositionKind::Io)
                    })
                };
                for w in wirings {
                    match &w.kind {
                        PartKind::Wiring { name, value } if io(&name.text) => {
                            named.push((id, name.text.clone()));
                            if let Some(i) = pin_of(&board, value, out) {
                                mapped.push((name.text.clone(), i));
                            }
                        }
                        _ => out.push(Diagnostic::new(w.span, DiagKind::UnknownSetting)),
                    }
                }
                sections.push((id, mapped));
            }
            _ => out.push(Diagnostic::new(part.span, DiagKind::UnknownSetting)),
        }
    }
    // Every general-purpose position of every implemented connector.
    for &(_, id) in &connectors {
        let Some(c) = b.connectors.get(&id) else {
            continue;
        };
        for (pos, kind) in &c.positions {
            if *kind == PositionKind::Io && !named.iter().any(|(c, n)| *c == id && n == pos) {
                out.push(Diagnostic::new(
                    name.span,
                    DiagKind::UnmappedPosition {
                        position: pos.clone(),
                    },
                ));
            }
        }
    }
    board.implements = sections;
    Some(board)
}

/// The MCU pin a pin reference in a board denotes: an MCU pin name or a
/// printed name declared before it.
fn pin_of(board: &Board, e: &Expr, out: &mut Vec<Diagnostic>) -> Option<u32> {
    let found = match &e.kind {
        ExprKind::Name(n) => board.pin(&n.text),
        _ => None,
    };
    if found.is_none() {
        out.push(Diagnostic::new(e.span, DiagKind::UnknownPin));
    }
    found
}
