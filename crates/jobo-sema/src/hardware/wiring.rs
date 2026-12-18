//! Hardware declarations (Rules 4.1–4.5, 4.9, 4.11, 4.13, 4.25), lowered
//! to plain data: every pin reference is resolved through the board
//! (Rule 4.2), and the pins' uses are checked (Rule 4.3).

use jobo_syntax::Span;
use jobo_syntax::ast::{Arg, Cell, Decl, DeclKind, Expr, ExprKind, Name, Part, PartKind};

use super::board::{Board, BoardRef, Boards, PositionKind};
use super::layout::{Layout, duplicate_names, layouts};
use super::mcu::{VIRTUAL, desc};
use super::{entity_of, lookup};
use crate::diag::{DiagKind, Diagnostic, Expected, Reserver, Setting};
use crate::eval::Value;
use crate::names::{DeclId, Entity};
use crate::program::Program;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Low,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Eager,
    Deferred,
}

/// A debounce setting for presses and one for releases (Rule 4.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Debounce {
    pub press: (Mode, u64),
    pub release: (Mode, u64),
}

/// The board of a hardware declaration that is not split (Rule 10.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoardChoice {
    Fixed(BoardRef),
    /// Written against a connector: `main` chooses the board.
    Open(BoardRef),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Wiring {
    Direct {
        pin: u32,
        active: Level,
    },
    /// A key of matrix `matrix` at row `row` and column `col` (indices
    /// into the matrix's pins), facing `dir` in a duplex matrix.
    Matrix {
        matrix: u32,
        row: u32,
        col: u32,
        dir: Option<Dir>,
    },
}

/// The direction of a matrix's diodes (Rule 4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dir {
    RowToCol,
    ColToRow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Diodes {
    One(Dir),
    /// A duplex matrix: each key states its direction.
    PerKey,
}

#[derive(Debug, Clone)]
pub(crate) struct Matrix {
    pub name: Name,
    pub rows: Vec<u32>,
    pub cols: Vec<u32>,
    pub diodes: Diodes,
    /// Every pin resolved: keys of a matrix with an error are not
    /// checked further (its error was reported).
    pub ok: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Key {
    #[expect(dead_code, reason = "kept for diagnostics that name it")]
    pub name: Name,
    pub wiring: Wiring,
    pub debounce: Option<Debounce>,
}

#[derive(Debug, Clone)]
pub(crate) struct Encoder {
    #[expect(dead_code, reason = "kept for diagnostics that name it")]
    pub name: Name,
    pub a: u32,
    pub b: u32,
    pub resolution: u8,
    pub reversed: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Indicator {
    #[expect(dead_code, reason = "kept for diagnostics that name it")]
    pub name: Name,
    pub pin: u32,
    pub lit: Level,
}

/// A hardware declaration as data. Pins are MCU pins on a fixed board,
/// and positions of the connector on an open one.
#[derive(Debug)]
pub(crate) struct Hardware {
    pub decl: DeclId,
    pub board: Option<BoardChoice>,
    /// Where the declaration names its board.
    pub board_span: Option<Span>,
    pub keys: Vec<Key>,
    pub encoders: Vec<Encoder>,
    pub indicators: Vec<Indicator>,
    pub debounce: Option<Debounce>,
    pub latency: Option<u64>,
    /// The scan period, in µs.
    pub scan_period: u64,
    pub matrices: Vec<Matrix>,
    pub layouts: Vec<Layout>,
    pub host: Option<Host>,
}

/// The host connection (Rules 4.21, 4.22).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Host {
    pub remote_wakeup: bool,
    /// The report capacity; `None` is unlimited.
    pub capacity: Option<u16>,
}

/// The least delivery bound the declarations allow (Rule 4.13): the
/// scan period, plus the longest deferred debounce of any key.
pub(crate) fn least_latency(h: &Hardware) -> u64 {
    h.scan_period.saturating_add(longest_deferred(h))
}

/// The longest deferred debounce duration of any key, or 0.
fn longest_deferred(h: &Hardware) -> u64 {
    let deferred = |d: &Debounce| {
        [d.press, d.release]
            .iter()
            .filter(|(m, _)| *m == Mode::Deferred)
            .map(|&(_, t)| t)
            .max()
            .unwrap_or(0)
    };
    h.debounce
        .iter()
        .chain(h.keys.iter().filter_map(|k| k.debounce.as_ref()))
        .map(deferred)
        .max()
        .unwrap_or(0)
}

/// What the input boundary and delivery need of `h` (Rules 4.9, 4.11,
/// 4.13, 4.21, 4.22), on an
/// MCU scanning every `scan_period` µs: each key's own debounce, or
/// else the declaration's; the declared *L*, or else the least.
pub(crate) fn boundary(h: &Hardware, scan_period: u64) -> jobo_ir::Hardware {
    let setting = |d: &Debounce| {
        let one = |(mode, duration): (Mode, u64)| jobo_ir::Debounce {
            mode: match mode {
                Mode::Eager => jobo_ir::Mode::Eager,
                Mode::Deferred => jobo_ir::Mode::Deferred,
            },
            duration,
        };
        jobo_ir::KeySetting {
            press: one(d.press),
            release: one(d.release),
        }
    };
    jobo_ir::Hardware {
        timing: jobo_ir::Timing {
            scan_period,
            latency: h
                .latency
                .unwrap_or_else(|| scan_period.saturating_add(longest_deferred(h))),
        },
        keys: h
            .keys
            .iter()
            .filter_map(|k| k.debounce.as_ref().or(h.debounce.as_ref()))
            .map(setting)
            .collect(),
        encoders: h
            .encoders
            .iter()
            .map(|e| jobo_ir::EncoderSetting {
                resolution: e.resolution,
                reversed: e.reversed,
            })
            .collect(),
        host: h
            .host
            .map_or_else(jobo_ir::HostSetting::default, |x| jobo_ir::HostSetting {
                remote_wakeup: x.remote_wakeup,
                capacity: x.capacity,
            }),
        keys_wiring: h
            .keys
            .iter()
            .map(|k| match k.wiring {
                Wiring::Direct { pin, active } => jobo_ir::KeyWiring::Direct {
                    pin,
                    active_high: active == Level::High,
                },
                Wiring::Matrix { .. } => jobo_ir::KeyWiring::Other,
            })
            .collect(),
        encoder_pins: h
            .encoders
            .iter()
            .map(|e| jobo_ir::EncoderPins { a: e.a, b: e.b })
            .collect(),
        indicators: h
            .indicators
            .iter()
            .map(|i| jobo_ir::IndicatorPin {
                pin: i.pin,
                lit_high: i.lit == Level::High,
            })
            .collect(),
    }
}

/// Lowers and checks every hardware declaration of the module.
pub(crate) fn hardware_decls(
    p: &Program,
    boards: &Boards,
    consts: &HashMap<u32, Value>,
    out: &mut Vec<Diagnostic>,
) -> Vec<Hardware> {
    let mut all = Vec::new();
    for i in 0..p.module.items.len() {
        if let Some(Decl {
            kind: DeclKind::Hardware { name, parts, .. },
            ..
        }) = p.checked(i)
        {
            let mut cx = Cx {
                p,
                boards,
                consts,
                out: &mut *out,
                uses: Vec::new(),
                crossings: Vec::new(),
            };
            all.push(cx.hardware(DeclId(i as u32), name, parts, None));
        }
    }
    all
}

/// Lowers the hardware declaration `decl`, written against a connector,
/// on the board `board` that `main` chooses (Rule 10.10).
pub(crate) fn on_board(
    p: &Program,
    boards: &Boards,
    consts: &HashMap<u32, Value>,
    decl: DeclId,
    board: BoardRef,
    out: &mut Vec<Diagnostic>,
) -> Option<Hardware> {
    let Some(Decl {
        kind: DeclKind::Hardware { name, parts, .. },
        ..
    }) = p.checked(decl.0 as usize)
    else {
        return None;
    };
    {
        let mut cx = Cx {
            p,
            boards,
            consts,
            out,
            uses: Vec::new(),
            crossings: Vec::new(),
        };
        Some(cx.hardware(decl, name, parts, Some(board)))
    }
}

/// A matrix crossing: the matrix, row, column and direction.
type Crossing = (u32, u32, u32, Option<Dir>);

/// Where pin references resolve.
enum Pins<'b> {
    Board(&'b Board),
    Connector(BoardRef),
    /// The board is missing or wrong, already reported: pins are not
    /// checked.
    None,
}

struct Cx<'a> {
    p: &'a Program<'a>,
    boards: &'a Boards,
    consts: &'a HashMap<u32, Value>,
    out: &'a mut Vec<Diagnostic>,
    /// The pins used so far, with the first use's span (Rule 4.3).
    uses: Vec<(u32, Span)>,
    /// The matrix crossings wired so far (Rule 4.4).
    crossings: Vec<(Crossing, Span)>,
}

impl Cx<'_> {
    fn report(&mut self, span: Span, kind: DiagKind) {
        self.out.push(Diagnostic::new(span, kind));
    }

    /// `chosen`: the board `main` names for a declaration written
    /// against a connector.
    fn hardware(
        &mut self,
        decl: DeclId,
        name: &Name,
        parts: &[Part],
        chosen: Option<BoardRef>,
    ) -> Hardware {
        let mut h = Hardware {
            decl,
            board: None,
            board_span: None,
            keys: Vec::new(),
            encoders: Vec::new(),
            indicators: Vec::new(),
            debounce: None,
            latency: None,
            scan_period: VIRTUAL.scan_period,
            matrices: Vec::new(),
            layouts: Vec::new(),
            host: None,
        };
        let mut board_given = false;
        let mut host_given = false;
        let mut latency_span = None;
        // A setting not of the vocabulary: perhaps a misspelled one, so
        // a missing setting is not reported as well.
        let mut unknown = false;
        let mut seen: Vec<(&str, Span)> = Vec::new();
        // The board first: every pin resolves through it.
        for part in parts {
            if let PartKind::Setting { label, value } = &part.kind
                && label.text == "board"
            {
                board_given = true;
                h.board = self.board(value);
                h.board_span = Some(value.span);
            }
        }
        // The board pins resolve through: its own, or the one `main`
        // chooses for a declaration written against a connector.
        let board = match (h.board, chosen) {
            (Some(BoardChoice::Fixed(b)), _) | (Some(BoardChoice::Open(_)), Some(b)) => Some(b),
            _ => None,
        };
        let pins = match (board, h.board) {
            (Some(b), _) => match self.boards.boards.get(&b) {
                Some(board) => {
                    h.scan_period = desc(board.mcu).scan_period;
                    Pins::Board(board)
                }
                None => Pins::None,
            },
            (None, Some(BoardChoice::Open(c))) => Pins::Connector(c),
            (None, _) => Pins::None,
        };
        // Matrices next: keys refer to them.
        for part in parts {
            if let PartKind::Named {
                kind,
                name,
                value: Some(value),
            } = &part.kind
                && kind.text == "matrix"
            {
                let m = self.matrix(&pins, name, value);
                h.matrices.push(m);
            }
        }
        for part in parts {
            if let PartKind::Setting { label, .. } = &part.kind {
                if let Some(&(_, first)) = seen.iter().find(|(l, _)| *l == label.text) {
                    self.report(label.span, DiagKind::DuplicateSetting { first });
                    continue;
                }
                seen.push((&label.text, label.span));
            }
            match &part.kind {
                PartKind::Setting { label, .. } if label.text == "board" => {}
                PartKind::Setting { label, value } => match label.text.as_str() {
                    "debounce" => h.debounce = self.debounce(value),
                    "host" => {
                        host_given = true;
                        h.host = self.host(value);
                    }
                    "latency" => {
                        latency_span = Some(value.span);
                        h.latency = self.duration(value);
                    }
                    _ => {
                        unknown = true;
                        self.report(part.span, DiagKind::UnknownSetting);
                    }
                },
                PartKind::Section {
                    name: section,
                    second: None,
                    parts: keys,
                } if section.text == "keys" => {
                    for k in keys {
                        match &k.kind {
                            PartKind::Wiring { name, value } => {
                                if let Some(key) = self.key(&pins, &h.matrices, name, value) {
                                    h.keys.push(key);
                                }
                            }
                            PartKind::Section {
                                name: grid,
                                second: None,
                                parts: rows,
                            } if h.matrices.iter().any(|m| m.name.text == grid.text) => {
                                let m = h.matrices.iter().position(|m| m.name.text == grid.text);
                                let mut keys = self.grid(&h.matrices, m.unwrap_or(0), k.span, rows);
                                h.keys.append(&mut keys);
                            }
                            _ => self.report(k.span, DiagKind::UnknownSetting),
                        }
                    }
                }
                PartKind::Section { name: section, .. } if section.text == "layout" => {}
                PartKind::Named {
                    kind,
                    name,
                    value: None,
                } if kind.text == "matrix" => self.report(
                    name.span,
                    DiagKind::NotA {
                        expected: Expected::Matrix,
                    },
                ),
                PartKind::Named { kind, .. } if kind.text == "matrix" => {}
                PartKind::Named {
                    kind,
                    name,
                    value: Some(value),
                } if kind.text == "encoder" => {
                    if let Some(e) = self.encoder(&pins, name, value) {
                        h.encoders.push(e);
                    }
                }
                PartKind::Named {
                    kind,
                    name,
                    value: Some(value),
                } if kind.text == "indicator" => {
                    if let Some(i) = self.indicator(&pins, name, value) {
                        h.indicators.push(i);
                    }
                }
                PartKind::Elided => {}
                _ => self.report(part.span, DiagKind::UnknownSetting),
            }
        }
        for (given, setting) in [
            (board_given, Setting::Board),
            (
                h.debounce.is_some() || has_setting(parts, "debounce"),
                Setting::Debounce,
            ),
            (host_given, Setting::Host),
        ] {
            if !given && !unknown {
                self.report(name.span, DiagKind::MissingSetting { name: setting });
            }
        }
        duplicate_names(self.p, decl, self.out);
        h.layouts = layouts(self.p, decl, parts, self.out);
        if let (Some(declared), Some(span)) = (h.latency, latency_span) {
            let least = least_latency(&h);
            if declared < least {
                self.report(span, DiagKind::LatencyBelowBound { least });
            }
        }
        h
    }

    fn board(&mut self, value: &Expr) -> Option<BoardChoice> {
        if let ExprKind::Call { callee, args } = &value.kind
            && let ExprKind::Name(n) = &callee.kind
            && n.text == "AnyBoardWith"
        {
            let [
                Arg {
                    label: None,
                    value: c,
                },
            ] = args.as_slice()
            else {
                self.report(
                    value.span,
                    DiagKind::NotA {
                        expected: Expected::Connector,
                    },
                );
                return None;
            };
            return match entity_of(self.p, c) {
                Some(e) if self.boards.connector_of(e).is_some() => {
                    self.boards.connector_of(e).map(BoardChoice::Open)
                }
                Some(Entity::Error) => None,
                None if matches!(c.kind, ExprKind::Name(_)) => {
                    self.report(c.span, DiagKind::UnknownName);
                    None
                }
                _ => {
                    self.report(
                        c.span,
                        DiagKind::NotA {
                            expected: Expected::Connector,
                        },
                    );
                    None
                }
            };
        }
        match entity_of(self.p, value) {
            Some(e) if self.boards.board_of(e).is_some() => {
                self.boards.board_of(e).map(BoardChoice::Fixed)
            }
            Some(Entity::Error) => None,
            None if matches!(value.kind, ExprKind::Name(_)) => {
                self.report(value.span, DiagKind::UnknownName);
                None
            }
            _ => {
                self.report(
                    value.span,
                    DiagKind::NotA {
                        expected: Expected::Board,
                    },
                );
                None
            }
        }
    }

    /// The pin a reference denotes (Rule 4.2), reported if it does not
    /// resolve.
    fn pin(&mut self, pins: &Pins, e: &Expr) -> Option<u32> {
        match (&e.kind, pins) {
            (_, Pins::None) => None,
            (ExprKind::Name(n), Pins::Board(b)) => {
                let found = b.pin(&n.text);
                if found.is_none() {
                    self.report(e.span, DiagKind::UnknownPin);
                }
                found
            }
            (ExprKind::Field { expr, name }, _) => {
                let connector =
                    match entity_of(self.p, expr).and_then(|e| self.boards.connector_of(e)) {
                        Some(id) => id,
                        _ => {
                            self.report(e.span, DiagKind::UnknownPin);
                            return None;
                        }
                    };
                let c = self.boards.connectors.get(&connector)?;
                let Some(index) = c.positions.iter().position(|(n, _)| *n == name.text) else {
                    self.report(e.span, DiagKind::UnknownPin);
                    return None;
                };
                let (position, kind) = &c.positions[index];
                let implemented = match pins {
                    Pins::Board(b) => b
                        .implements
                        .iter()
                        .find(|(id, _)| *id == connector)
                        .map(|(_, mapped)| mapped.as_slice()),
                    Pins::Connector(id) => (*id == connector).then_some(&[][..]),
                    Pins::None => None,
                };
                let Some(mapped) = implemented else {
                    self.report(e.span, DiagKind::ConnectorNotImplemented);
                    return None;
                };
                if *kind != PositionKind::Io {
                    self.report(
                        e.span,
                        DiagKind::NotGeneralPurpose {
                            position: position.clone(),
                        },
                    );
                    return None;
                }
                match pins {
                    Pins::Board(_) => mapped.iter().find(|(n, _)| n == position).map(|&(_, p)| p),
                    _ => Some(index as u32),
                }
            }
            _ => {
                self.report(e.span, DiagKind::UnknownPin);
                None
            }
        }
    }

    /// Checks one use of `pin` (Rule 4.3): reserved, already used, or on
    /// an on-board part (only for a key).
    fn use_pin(&mut self, pins: &Pins, pin: u32, span: Span, key: bool) {
        if let Pins::Board(b) = pins {
            if desc(b.mcu).reserved.contains(&pin) {
                self.report(span, DiagKind::ReservedPin { by: Reserver::Mcu });
                return;
            }
            if b.reserved.contains(&pin) {
                self.report(
                    span,
                    DiagKind::ReservedPin {
                        by: Reserver::Board,
                    },
                );
                return;
            }
        }
        if let Some(&(_, first)) = self.uses.iter().find(|(p, _)| *p == pin) {
            self.report(span, DiagKind::PinUsedTwice { first });
            return;
        }
        self.uses.push((pin, span));
        if key
            && let Pins::Board(b) = pins
            && let Some((part, _)) = b.parts.iter().find(|(_, p)| *p == pin)
        {
            self.report(span, DiagKind::OnBoardPart { part: part.clone() });
        }
    }

    fn matrix(&mut self, pins: &Pins, name: &Name, value: &Expr) -> Matrix {
        let mut m = Matrix {
            name: name.clone(),
            rows: Vec::new(),
            cols: Vec::new(),
            diodes: Diodes::PerKey,
            ok: false,
        };
        let Some(("matrix", args)) = call(value) else {
            self.report(value.span, DiagKind::UnknownSetting);
            return m;
        };
        let Some(a) = self.args(
            value.span,
            args,
            &[],
            &["rows", "cols", "diodes"],
            &["rows", "cols", "diodes"],
        ) else {
            return m;
        };
        let (Some(rows), Some(cols), Some(diodes)) = (a[0], a[1], a[2]) else {
            return m;
        };
        let mut ok = true;
        match &diodes.kind {
            ExprKind::Name(n) if n.text == "RowToCol" => m.diodes = Diodes::One(Dir::RowToCol),
            ExprKind::Name(n) if n.text == "ColToRow" => m.diodes = Diodes::One(Dir::ColToRow),
            ExprKind::Name(n) if n.text == "PerKey" => m.diodes = Diodes::PerKey,
            _ => {
                self.report(
                    diodes.span,
                    DiagKind::NotA {
                        expected: Expected::Diodes,
                    },
                );
                ok = false;
            }
        }
        let empty = |e: &Expr| matches!(&e.kind, ExprKind::List(items) if items.is_empty());
        if empty(rows) || empty(cols) {
            // No key could be wired (Rule 4.6).
            self.report(value.span, DiagKind::EmptyMatrix);
            ok = false;
        }
        for (list, into) in [(rows, 0), (cols, 1)] {
            let ExprKind::List(items) = &list.kind else {
                self.report(
                    list.span,
                    DiagKind::NotA {
                        expected: Expected::PinList,
                    },
                );
                ok = false;
                continue;
            };
            for e in items {
                match self.pin(pins, e) {
                    Some(pin) => {
                        // Only keys use the pins of a matrix (Rule 4.3).
                        self.use_pin(pins, pin, e.span, true);
                        if into == 0 {
                            m.rows.push(pin)
                        } else {
                            m.cols.push(pin)
                        }
                    }
                    None => ok = false,
                }
            }
        }
        m.ok = ok && !matches!(pins, Pins::None);
        m
    }

    /// A matrix key at row `row` and column `col` of matrix `matrix`,
    /// unless another key has that crossing (Rule 4.4).
    fn cross(&mut self, matrix: u32, row: u32, col: u32, dir: Option<Dir>, span: Span) -> bool {
        let at = (matrix, row, col, dir);
        if let Some(&(_, first)) = self.crossings.iter().find(|(c, _)| *c == at) {
            self.report(span, DiagKind::DuplicateWiring { first });
            return false;
        }
        self.crossings.push((at, span));
        true
    }

    fn matrix_key(
        &mut self,
        pins: &Pins,
        matrices: &[Matrix],
        i: usize,
        name: &Name,
        value: &Expr,
        args: &[Arg],
    ) -> Option<Key> {
        let a = self.args(
            value.span,
            args,
            &["row", "col", "dir"],
            &["debounce"],
            &["row", "col"],
        )?;
        let m = &matrices[i];
        if !m.ok {
            return None;
        }
        let r = self.pin(pins, a[0]?);
        let c = self.pin(pins, a[1]?);
        let (r, c) = (r?, c?);
        let (Some(row), Some(col)) = (
            m.rows.iter().position(|&p| p == r),
            m.cols.iter().position(|&p| p == c),
        ) else {
            self.report(value.span, DiagKind::NotRowAndColumn);
            return None;
        };
        let dir = match (m.diodes, a[2]) {
            (Diodes::PerKey, None) => {
                self.report(value.span, DiagKind::DirectionRequired);
                return None;
            }
            (Diodes::PerKey, Some(d)) => Some(self.dir(d)?),
            (Diodes::One(_), Some(d)) => {
                self.report(d.span, DiagKind::DirectionNotAllowed);
                return None;
            }
            (Diodes::One(_), None) => None,
        };
        let debounce = match a[3] {
            Some(d) => Some(self.debounce(d)?),
            None => None,
        };
        if !self.cross(i as u32, row as u32, col as u32, dir, name.span) {
            return None;
        }
        Some(Key {
            name: name.clone(),
            wiring: Wiring::Matrix {
                matrix: i as u32,
                row: row as u32,
                col: col as u32,
                dir,
            },
            debounce,
        })
    }

    fn dir(&mut self, e: &Expr) -> Option<Dir> {
        match &e.kind {
            ExprKind::Name(n) if n.text == "RowToCol" => Some(Dir::RowToCol),
            ExprKind::Name(n) if n.text == "ColToRow" => Some(Dir::ColToRow),
            _ => {
                self.report(
                    e.span,
                    DiagKind::NotA {
                        expected: Expected::Direction,
                    },
                );
                None
            }
        }
    }

    /// The grid shorthand `Mx { K00 K01; … }`: row `i` of the grid is row
    /// pin `i`, cell `j` column pin `j`; a gap wires nothing.
    fn grid(&mut self, matrices: &[Matrix], i: usize, span: Span, rows: &[Part]) -> Vec<Key> {
        let m = &matrices[i];
        let mut keys = Vec::new();
        if m.diodes == Diodes::PerKey {
            self.report(span, DiagKind::DirectionRequired);
            return keys;
        }
        for (r, row) in rows.iter().enumerate() {
            let PartKind::Row(cells) = &row.kind else {
                self.report(row.span, DiagKind::UnknownSetting);
                continue;
            };
            if r >= m.rows.len() || cells.len() > m.cols.len() {
                self.report(row.span, DiagKind::MatrixGridShape { row: r as u32 + 1 });
                continue;
            }
            for (c, cell) in cells.iter().enumerate() {
                let Cell::Expr(Expr {
                    kind: ExprKind::Name(name),
                    ..
                }) = cell
                else {
                    continue;
                };
                if m.ok && self.cross(i as u32, r as u32, c as u32, None, name.span) {
                    keys.push(Key {
                        name: name.clone(),
                        wiring: Wiring::Matrix {
                            matrix: i as u32,
                            row: r as u32,
                            col: c as u32,
                            dir: None,
                        },
                        debounce: None,
                    });
                }
            }
        }
        keys
    }

    fn key(&mut self, pins: &Pins, matrices: &[Matrix], name: &Name, value: &Expr) -> Option<Key> {
        let Some((callee, args)) = call(value) else {
            self.report(value.span, DiagKind::UnknownSetting);
            return None;
        };
        if let Some(i) = matrices.iter().position(|m| m.name.text == callee) {
            return self.matrix_key(pins, matrices, i, name, value, args);
        }
        if callee != "direct" {
            self.report(value.span, DiagKind::UnknownSetting);
            return None;
        }
        let a = self.args(
            value.span,
            args,
            &["pin"],
            &["active", "debounce"],
            &["pin", "active"],
        )?;
        let pin_e = a[0]?;
        // Each argument's own error, not only the first.
        let pin = self.pin(pins, pin_e);
        let active = self.level(a[1]?);
        let debounce = match a[2] {
            Some(d) => Some(self.debounce(d)?),
            None => None,
        };
        let (pin, active) = (pin?, active?);
        self.use_pin(pins, pin, pin_e.span, true);
        Some(Key {
            name: name.clone(),
            wiring: Wiring::Direct { pin, active },
            debounce,
        })
    }

    fn encoder(&mut self, pins: &Pins, name: &Name, value: &Expr) -> Option<Encoder> {
        let Some((callee, args)) = call(value) else {
            self.report(value.span, DiagKind::UnknownSetting);
            return None;
        };
        if callee != "encoder" {
            self.report(value.span, DiagKind::UnknownSetting);
            return None;
        }
        let a = self.args(
            value.span,
            args,
            &[],
            &["a", "b", "resolution", "reversed"],
            &["a", "b", "resolution"],
        )?;
        let resolution = self.int(a[2]?)?;
        if !matches!(resolution, 1 | 2 | 4) {
            self.report(a[2]?.span, DiagKind::BadResolution);
            return None;
        }
        let reversed = match a[3] {
            Some(r) => self.bool(r)?,
            None => false,
        };
        let pa = self.pin(pins, a[0]?);
        let pb = self.pin(pins, a[1]?);
        let (pa, pb) = (pa?, pb?);
        self.use_pin(pins, pa, a[0]?.span, false);
        self.use_pin(pins, pb, a[1]?.span, false);
        Some(Encoder {
            name: name.clone(),
            a: pa,
            b: pb,
            resolution: resolution as u8,
            reversed,
        })
    }

    fn indicator(&mut self, pins: &Pins, name: &Name, value: &Expr) -> Option<Indicator> {
        let Some((callee, args)) = call(value) else {
            self.report(value.span, DiagKind::UnknownSetting);
            return None;
        };
        if callee != "led" {
            self.report(value.span, DiagKind::UnknownSetting);
            return None;
        }
        let a = self.args(value.span, args, &["pin"], &["lit"], &["pin", "lit"])?;
        let lit = self.level(a[1]?)?;
        let pin = self.pin(pins, a[0]?)?;
        self.use_pin(pins, pin, a[0]?.span, false);
        Some(Indicator {
            name: name.clone(),
            pin,
            lit,
        })
    }

    fn debounce(&mut self, e: &Expr) -> Option<Debounce> {
        let Some(("debounce", args)) = call(e) else {
            self.report(
                e.span,
                DiagKind::NotA {
                    expected: Expected::Debounce,
                },
            );
            return None;
        };
        let a = self.args(
            e.span,
            args,
            &[],
            &["press", "release"],
            &["press", "release"],
        )?;
        let press = self.mode(a[0]?);
        let release = self.mode(a[1]?);
        Some(Debounce {
            press: press?,
            release: release?,
        })
    }

    fn mode(&mut self, e: &Expr) -> Option<(Mode, u64)> {
        let mode = match call(e) {
            Some(("eager", args)) => (Mode::Eager, args),
            Some(("deferred", args)) => (Mode::Deferred, args),
            _ => {
                self.report(
                    e.span,
                    DiagKind::NotA {
                        expected: Expected::Debounce,
                    },
                );
                return None;
            }
        };
        let a = self.args(e.span, mode.1, &["duration"], &[], &["duration"])?;
        Some((mode.0, self.duration(a[0]?)?))
    }

    /// `usb(…)`, with its options (Rules 4.21, 4.22, 11.20).
    fn host(&mut self, e: &Expr) -> Option<Host> {
        let Some(("usb", args)) = call(e) else {
            self.report(
                e.span,
                DiagKind::NotA {
                    expected: Expected::Host,
                },
            );
            return None;
        };
        let a = self.args(e.span, args, &[], &["remote_wakeup", "capacity"], &[])?;
        let remote_wakeup = match a[0] {
            Some(v) => self.bool(v)?,
            None => false,
        };
        let capacity = match a[1] {
            Some(v) => match self.int(v)? {
                n if n >= 1 => Some(u16::try_from(n).unwrap_or(u16::MAX)),
                _ => {
                    self.report(v.span, DiagKind::BadCapacity);
                    return None;
                }
            },
            None => None,
        };
        Some(Host {
            remote_wakeup,
            capacity,
        })
    }

    /// A compile-time value: a literal or a constant (Rule 10.11).
    fn value(&self, e: &Expr) -> Option<Value> {
        match &e.kind {
            ExprKind::Int(n) => i32::try_from(*n).ok().map(Value::Int),
            ExprKind::Duration(d) => Some(Value::Duration(*d)),
            ExprKind::Bool(b) => Some(Value::Bool(*b)),
            ExprKind::Name(n) => match lookup(self.p, &n.text)? {
                Entity::Const(id) => self.consts.get(&id.0).cloned(),
                _ => None,
            },
            _ => None,
        }
    }

    /// A constant whose value is not known: its error was reported.
    fn unvalued(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Name(n) => matches!(
                lookup(self.p, &n.text),
                Some(Entity::Const(id)) if !self.consts.contains_key(&id.0)
            ),
            _ => false,
        }
    }

    fn duration(&mut self, e: &Expr) -> Option<u64> {
        match self.value(e) {
            Some(Value::Duration(d)) => Some(d),
            _ if self.unvalued(e) => None,
            _ => {
                self.report(
                    e.span,
                    DiagKind::NotA {
                        expected: Expected::Duration,
                    },
                );
                None
            }
        }
    }

    fn int(&mut self, e: &Expr) -> Option<i32> {
        match self.value(e) {
            Some(Value::Int(n)) => Some(n),
            _ if self.unvalued(e) => None,
            _ => {
                self.report(
                    e.span,
                    DiagKind::NotA {
                        expected: Expected::Int,
                    },
                );
                None
            }
        }
    }

    fn bool(&mut self, e: &Expr) -> Option<bool> {
        match self.value(e) {
            Some(Value::Bool(b)) => Some(b),
            _ if self.unvalued(e) => None,
            _ => {
                self.report(
                    e.span,
                    DiagKind::NotA {
                        expected: Expected::Bool,
                    },
                );
                None
            }
        }
    }

    fn level(&mut self, e: &Expr) -> Option<Level> {
        match &e.kind {
            ExprKind::Name(n) if n.text == "Low" => Some(Level::Low),
            ExprKind::Name(n) if n.text == "High" => Some(Level::High),
            _ => {
                self.report(
                    e.span,
                    DiagKind::NotA {
                        expected: Expected::Level,
                    },
                );
                None
            }
        }
    }

    /// Matches `args` to parameters: `positional` ones first, in order,
    /// then any of `named` by label. Gives one slot per parameter
    /// (positional, then named), `None` if a required one is missing.
    fn args<'e>(
        &mut self,
        call: Span,
        args: &'e [Arg],
        positional: &[&'static str],
        named: &[&'static str],
        required: &[&'static str],
    ) -> Option<Vec<Option<&'e Expr>>> {
        let params: Vec<&'static str> = positional.iter().chain(named).copied().collect();
        let mut slots: Vec<Option<&Expr>> = vec![None; params.len()];
        let mut next = 0;
        let mut ok = true;
        for arg in args {
            let i = match &arg.label {
                None if next < positional.len() => {
                    next += 1;
                    next - 1
                }
                None => {
                    self.report(arg.value.span, DiagKind::TooManyArguments);
                    ok = false;
                    continue;
                }
                Some(l) => match params.iter().position(|p| *p == l.text) {
                    Some(i) => i,
                    None => {
                        self.report(l.span, DiagKind::UnknownArgument);
                        ok = false;
                        continue;
                    }
                },
            };
            if slots[i].is_some() {
                self.report(arg.value.span, DiagKind::DuplicateArgument);
                ok = false;
                continue;
            }
            slots[i] = Some(&arg.value);
        }
        for (i, p) in params.iter().enumerate() {
            if slots[i].is_none() && required.contains(p) {
                self.report(call, DiagKind::MissingNamedArgument { param: p });
                ok = false;
            }
        }
        ok.then_some(slots)
    }
}

/// `f(…)` with `f` a plain name: the name and the arguments.
fn call(e: &Expr) -> Option<(&str, &[Arg])> {
    match &e.kind {
        ExprKind::Call { callee, args } => match &callee.kind {
            ExprKind::Name(n) => Some((n.text.as_str(), args.as_slice())),
            _ => None,
        },
        _ => None,
    }
}

fn has_setting(parts: &[Part], name: &str) -> bool {
    parts
        .iter()
        .any(|p| matches!(&p.kind, PartKind::Setting { label, .. } if label.text == name))
}
