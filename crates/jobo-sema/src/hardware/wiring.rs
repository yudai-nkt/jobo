//! Hardware declarations (Rules 4.1–4.5, 4.9, 4.11, 4.13, 4.25), lowered
//! to plain data: every pin reference is resolved through the board
//! (Rule 4.2), and the pins' uses are checked (Rule 4.3).

use jobo_syntax::Span;
use jobo_syntax::ast::{Arg, Decl, DeclKind, Expr, ExprKind, Name, Part, PartKind};

use super::board::{Board, Boards, PositionKind};
use super::mcu::VIRTUAL;
use super::{entity_of, lookup};
use crate::diag::{DiagKind, Diagnostic, Expected, Reserver, Setting};
use crate::eval::Value;
use crate::features::Feature;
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
    Fixed(DeclId),
    /// Written against a connector: `main` chooses the board.
    Open(DeclId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Wiring {
    Direct { pin: u32, active: Level },
}

#[derive(Debug, Clone)]
pub(crate) struct Key {
    pub name: Name,
    pub wiring: Wiring,
    pub debounce: Option<Debounce>,
}

#[derive(Debug, Clone)]
pub(crate) struct Encoder {
    pub name: Name,
    pub a: u32,
    pub b: u32,
    pub resolution: u8,
    pub reversed: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Indicator {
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
    pub keys: Vec<Key>,
    pub encoders: Vec<Encoder>,
    pub indicators: Vec<Indicator>,
    pub debounce: Option<Debounce>,
    pub latency: Option<u64>,
    /// The scan period, in µs.
    pub scan_period: u64,
}

/// The least delivery bound the declarations allow (Rule 4.13): the
/// scan period, plus the longest deferred debounce of any key.
pub(crate) fn least_latency(h: &Hardware) -> u64 {
    let deferred = |d: &Debounce| {
        [d.press, d.release]
            .iter()
            .filter(|(m, _)| *m == Mode::Deferred)
            .map(|&(_, t)| t)
            .max()
            .unwrap_or(0)
    };
    let longest = h
        .debounce
        .iter()
        .chain(h.keys.iter().filter_map(|k| k.debounce.as_ref()))
        .map(deferred)
        .max()
        .unwrap_or(0);
    h.scan_period.saturating_add(longest)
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
            };
            all.push(cx.hardware(DeclId(i as u32), name, parts));
        }
    }
    all
}

/// Where pin references resolve.
enum Pins<'b> {
    Board(&'b Board),
    Connector(DeclId),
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
}

impl Cx<'_> {
    fn report(&mut self, span: Span, kind: DiagKind) {
        self.out.push(Diagnostic::new(span, kind));
    }

    fn hardware(&mut self, decl: DeclId, name: &Name, parts: &[Part]) -> Hardware {
        let mut h = Hardware {
            decl,
            board: None,
            keys: Vec::new(),
            encoders: Vec::new(),
            indicators: Vec::new(),
            debounce: None,
            latency: None,
            scan_period: VIRTUAL.scan_period,
        };
        let mut board_given = false;
        let mut host_given = false;
        let mut latency_span = None;
        // The board first: every pin resolves through it.
        for part in parts {
            if let PartKind::Setting { label, value } = &part.kind
                && label.text == "board"
            {
                board_given = true;
                h.board = self.board(value);
            }
        }
        let pins = match h.board {
            Some(BoardChoice::Fixed(b)) => match self.boards.boards.get(&b) {
                Some(board) => {
                    h.scan_period = board.mcu.scan_period;
                    Pins::Board(board)
                }
                None => Pins::None,
            },
            Some(BoardChoice::Open(c)) => Pins::Connector(c),
            None => Pins::None,
        };
        for part in parts {
            match &part.kind {
                PartKind::Setting { label, .. } if label.text == "board" => {}
                PartKind::Setting { label, value } => match label.text.as_str() {
                    "debounce" => h.debounce = self.debounce(value),
                    "host" => {
                        host_given = true;
                        self.host(value);
                    }
                    "latency" => {
                        latency_span = Some(value.span);
                        h.latency = self.duration(value);
                    }
                    _ => self.report(part.span, DiagKind::UnknownSetting),
                },
                PartKind::Section {
                    name: section,
                    second: None,
                    parts: keys,
                } if section.text == "keys" => {
                    for k in keys {
                        match &k.kind {
                            PartKind::Wiring { name, value } => {
                                if let Some(key) = self.key(&pins, name, value) {
                                    h.keys.push(key);
                                }
                            }
                            _ => self.report(k.span, DiagKind::UnknownSetting),
                        }
                    }
                }
                // Layouts and matrices: Task 3.
                PartKind::Section { name: section, .. } if section.text == "layout" => {}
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
            if !given {
                self.report(name.span, DiagKind::MissingSetting { name: setting });
            }
        }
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
                Some(Entity::Connector(id)) => Some(BoardChoice::Open(id)),
                Some(Entity::Error) => None,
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
            Some(Entity::Board(id)) => Some(BoardChoice::Fixed(id)),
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
                let connector = match entity_of(self.p, expr) {
                    Some(Entity::Connector(id)) => id,
                    _ => {
                        self.report(e.span, DiagKind::UnknownPin);
                        return None;
                    }
                };
                let Some(c) = self.boards.connectors.get(&connector) else {
                    return None;
                };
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
            if b.mcu.reserved.contains(&pin) {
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

    fn key(&mut self, pins: &Pins, name: &Name, value: &Expr) -> Option<Key> {
        let (callee, args) = call(value)?;
        if callee != "direct" {
            // Matrix keys: Task 3.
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
        let active = self.level(a[1]?)?;
        let debounce = match a[2] {
            Some(d) => Some(self.debounce(d)?),
            None => None,
        };
        let pin = self.pin(pins, pin_e)?;
        self.use_pin(pins, pin, pin_e.span, true);
        Some(Key {
            name: name.clone(),
            wiring: Wiring::Direct { pin, active },
            debounce,
        })
    }

    fn encoder(&mut self, pins: &Pins, name: &Name, value: &Expr) -> Option<Encoder> {
        let (callee, args) = call(value)?;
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
        let (callee, args) = call(value)?;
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

    fn host(&mut self, e: &Expr) {
        match call(e) {
            Some(("usb", [])) => {}
            Some(("usb", _)) => self.report(
                e.span,
                DiagKind::LeftOut {
                    feature: Feature::HostOptions,
                },
            ),
            _ => self.report(
                e.span,
                DiagKind::NotA {
                    expected: Expected::Host,
                },
            ),
        }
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

    fn duration(&mut self, e: &Expr) -> Option<u64> {
        match self.value(e) {
            Some(Value::Duration(d)) => Some(d),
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
