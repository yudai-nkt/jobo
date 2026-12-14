//! Exhaustive matches and unreachable branches (Rule 7.15), by the
//! usefulness algorithm of L. Maranget, "Warnings for pattern matching",
//! Journal of Functional Programming 17(3), 2007. A pattern row is
//! useful after others when some value matches it and none of them; a
//! `match` is exhaustive when a wildcard is not useful after its
//! branches without guards.

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use crate::builtins::{self, Constant, Limit, Vocab};
use crate::diag::{DiagKind, Diagnostic, GridProblem, Witness};
use crate::eval::Value;
use crate::names::{Entity, KeysetId, TypeId};
use crate::program::Program;
use crate::types::{Ty, TyId};
use crate::walk::{self, Node};

/// A type, as the patterns on it see it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PTy {
    Bool,
    Unit,
    Option(Box<PTy>),
    Enum(TypeId),
    Record(TypeId),
    Phys(KeysetId),
    /// `Key(k)` first, then each encoder's `cw` and `ccw`.
    Source(KeysetId),
    Half(KeysetId),
    /// A built-in table: host keys, modifiers, consumer controls, LEDs.
    Table(&'static [&'static str]),
    /// `kb(…)` and `cc(…)`.
    Output,
    KeyIntent,
    /// Infinitely many values: integers, durations, sets, behaviors.
    Infinite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ctor {
    /// The `i`th constructor of a finite type.
    Index(u32),
    Int(i64),
    Duration(u64),
    /// A constant whose value is not known: it matches some value of
    /// its type, which none of the others is known to be.
    Opaque(u32),
}

#[derive(Debug, Clone)]
enum Pat {
    Wild,
    Ctor(Ctor, Vec<Pat>),
    Or(Vec<Pat>),
}

/// Checks every `match` on a value; `consts` are the constants' values.
pub(crate) fn check(p: &Program, consts: &HashMap<u32, Value>, out: &mut Vec<Diagnostic>) {
    let cx = Cx {
        p,
        consts,
        opaque: std::cell::Cell::new(0),
    };
    for i in 0..p.module.items.len() {
        let Some(d) = p.checked(i) else { continue };
        // The keymap, base and layer blocks are matches on an input
        // source.
        match &d.kind {
            DeclKind::Keymap {
                name,
                form: KeymapForm::Match { param, body },
            }
            | DeclKind::Base { name, param, body }
            | DeclKind::Layer { name, param, body } => {
                let ty = match param.as_ref().and_then(|q| p.local(&q.name)) {
                    Some(l) => p.typed.locals.get(&l).map(|t| cx.pty(*t)),
                    None => p
                        .table
                        .program_keyset
                        .filter(|k| !p.table.keysets[k.0 as usize].opaque)
                        .map(PTy::Source),
                };
                if let Some(ty) = ty {
                    cx.check_match(&ty, body, name.span, true, out);
                }
            }
            _ => {}
        }
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n
                && let ExprKind::Match { head, body } = &e.kind
                && let Some(t) = p.typed.exprs.get(&head.span)
            {
                cx.check_match(&cx.pty(*t), body, e.span, false, out);
            }
        });
    }
}

struct Cx<'a> {
    p: &'a Program<'a>,
    consts: &'a HashMap<u32, Value>,
    opaque: std::cell::Cell<u32>,
}

impl Cx<'_> {
    fn pty(&self, t: TyId) -> PTy {
        match self.p.types.get(t) {
            Ty::Bool => PTy::Bool,
            Ty::Unit => PTy::Unit,
            Ty::Option(inner) => PTy::Option(Box::new(self.pty(*inner))),
            Ty::Enum(t) => PTy::Enum(*t),
            Ty::Record(t) => PTy::Record(*t),
            // Outside the entry module the program's keys are not known
            // (Rule 10.8): only a branch for any value covers them.
            Ty::PhysicalKey(k) | Ty::InputSource(k) | Ty::Half(k) if self.opaque_keyset(*k) => {
                PTy::Infinite
            }
            Ty::PhysicalKey(k) => PTy::Phys(*k),
            Ty::InputSource(k) => PTy::Source(*k),
            Ty::Half(k) => PTy::Half(*k),
            Ty::HostKey => PTy::Table(builtins::HOST_KEYS),
            Ty::Modifier => PTy::Table(builtins::MODIFIERS),
            Ty::ConsumerControl => PTy::Table(builtins::CONSUMER_CONTROLS),
            Ty::HostLed => PTy::Table(builtins::HOST_LEDS),
            Ty::Output => PTy::Output,
            Ty::KeyIntent => PTy::KeyIntent,
            _ => PTy::Infinite,
        }
    }

    fn opaque_keyset(&self, k: KeysetId) -> bool {
        self.p.table.keysets[k.0 as usize].opaque
    }

    /// The constructors of a finite type, each with its fields' types;
    /// `None` for a type with infinitely many values.
    fn ctors(&self, ty: &PTy) -> Option<Vec<Vec<PTy>>> {
        let p = self.p;
        let keyset = |k: &KeysetId| &p.table.keysets[k.0 as usize];
        Some(match ty {
            PTy::Bool => vec![vec![], vec![]],
            PTy::Unit => vec![vec![]],
            PTy::Option(inner) => vec![vec![], vec![(**inner).clone()]],
            PTy::Enum(t) => p.info.defs[t.0 as usize]
                .variants
                .iter()
                .map(|fields| fields.iter().map(|f| self.pty(*f)).collect())
                .collect(),
            PTy::Record(t) => vec![
                p.info.defs[t.0 as usize]
                    .fields
                    .iter()
                    .map(|(_, f)| self.pty(*f))
                    .collect(),
            ],
            PTy::Phys(k) => vec![vec![]; keyset(k).keys.len()],
            PTy::Source(k) => {
                let mut cs = vec![vec![PTy::Phys(*k)]];
                cs.extend(vec![vec![]; 2 * keyset(k).encoders.len()]);
                cs
            }
            PTy::Half(k) => vec![vec![]; keyset(k).halves.len()],
            PTy::Table(names) => vec![vec![]; names.len()],
            PTy::Output => vec![
                vec![PTy::KeyIntent],
                vec![PTy::Table(builtins::CONSUMER_CONTROLS)],
            ],
            PTy::KeyIntent | PTy::Infinite => return None,
        })
    }

    fn fields(&self, ty: &PTy, c: Ctor) -> Vec<PTy> {
        match (c, self.ctors(ty)) {
            (Ctor::Index(i), Some(cs)) => cs.get(i as usize).cloned().unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn opaque(&self) -> Pat {
        let n = self.opaque.get();
        self.opaque.set(n + 1);
        Pat::Ctor(Ctor::Opaque(n), Vec::new())
    }

    /// `pat`, on a value of type `ty`.
    fn lower(&self, pat: &Pattern, ty: &PTy) -> Pat {
        let p = self.p;
        let index = |i: u32, args: Vec<Pat>| Pat::Ctor(Ctor::Index(i), args);
        match &pat.kind {
            PatternKind::Wildcard
            | PatternKind::Bind(_)
            | PatternKind::Elided
            | PatternKind::Error => Pat::Wild,
            PatternKind::Int(n) => Pat::Ctor(Ctor::Int(*n), Vec::new()),
            PatternKind::Duration(d) => Pat::Ctor(Ctor::Duration(*d), Vec::new()),
            PatternKind::Bool(b) => index(if *b { 0 } else { 1 }, Vec::new()),
            PatternKind::Unit => index(0, Vec::new()),
            PatternKind::Or(ps) => Pat::Or(ps.iter().map(|q| self.lower(q, ty)).collect()),
            PatternKind::Record { fields, .. } => {
                let PTy::Record(t) = ty else { return Pat::Wild };
                let defs = &p.info.defs[t.0 as usize].fields;
                let mut args = vec![Pat::Wild; defs.len()];
                for (label, sub) in fields {
                    if let (Some(i), Some(sub)) =
                        (defs.iter().position(|(f, _)| *f == label.text), sub)
                    {
                        args[i] = self.lower(sub, &self.pty(defs[i].1));
                    }
                }
                index(0, args)
            }
            PatternKind::Path { path, args } => {
                let none: &[Pattern] = &[];
                let args = args.as_deref().unwrap_or(none);
                let sub = |c: u32, tys: Vec<PTy>| {
                    let pats = tys
                        .iter()
                        .enumerate()
                        .map(|(j, t)| args.get(j).map_or(Pat::Wild, |a| self.lower(a, t)))
                        .collect();
                    index(c, pats)
                };
                match p.entity(pat.span) {
                    Entity::Variant(_, i) => sub(i, self.fields(ty, Ctor::Index(i))),
                    Entity::Key(_, i) => match ty {
                        PTy::Source(_) => index(0, vec![index(i, Vec::new())]),
                        _ => index(i, Vec::new()),
                    },
                    Entity::Encoder(_, e) => {
                        let dir = |cw: bool| index(1 + 2 * e + u32::from(!cw), Vec::new());
                        match path.last().map(|n| n.text.as_str()) {
                            Some("cw") => dir(true),
                            Some("ccw") => dir(false),
                            _ => Pat::Or(vec![dir(true), dir(false)]),
                        }
                    }
                    Entity::Constant(c) => index(
                        match c {
                            Constant::HostKey(k) => u32::from(k),
                            Constant::Modifier(m)
                            | Constant::Consumer(m)
                            | Constant::HostLed(m) => u32::from(m),
                        },
                        Vec::new(),
                    ),
                    Entity::Limit(l) => match l {
                        Limit::IntMin => Pat::Ctor(Ctor::Int(i64::from(i32::MIN)), Vec::new()),
                        Limit::IntMax => Pat::Ctor(Ctor::Int(i64::from(i32::MAX)), Vec::new()),
                        Limit::DurationMax => Pat::Ctor(Ctor::Duration((1 << 63) - 1), Vec::new()),
                    },
                    Entity::Const(d) => match self.consts.get(&d.0).and_then(value_pat) {
                        Some(pat) => pat,
                        None => self.opaque(),
                    },
                    Entity::Vocab(v) => match (v, ty) {
                        (Vocab::None, _) => index(0, Vec::new()),
                        (Vocab::Some, _) => sub(1, self.fields(ty, Ctor::Index(1))),
                        (Vocab::Kb, _) => sub(0, vec![PTy::KeyIntent]),
                        (Vocab::Consumer, _) => {
                            sub(1, vec![PTy::Table(builtins::CONSUMER_CONTROLS)])
                        }
                        (Vocab::Key, PTy::Source(k)) => sub(0, vec![PTy::Phys(*k)]),
                        _ => self.opaque(),
                    },
                    // Unknown (reported): it says nothing more.
                    _ => self.opaque(),
                }
            }
        }
    }

    /// The witness of a constructor of `ty` with `args`.
    fn witness(&self, ty: &PTy, c: Ctor, args: Vec<Witness>) -> Witness {
        let p = self.p;
        let named = |name: String| Witness {
            name: Some(name),
            args: Vec::new(),
            record: false,
        };
        let Ctor::Index(i) = c else {
            return wild();
        };
        let i = i as usize;
        let mut w = match ty {
            PTy::Bool => named(String::from(if i == 0 { "true" } else { "false" })),
            PTy::Unit => named(String::from("()")),
            PTy::Option(_) => named(String::from(if i == 0 { "None" } else { "Some" })),
            PTy::Enum(t) => named(p.table.types[t.0 as usize].variants[i].clone()),
            PTy::Record(t) => {
                let name = match &p.module.items[p.table.types[t.0 as usize].decl.0 as usize] {
                    TopItem::Decl(d) => match &d.kind {
                        DeclKind::Type { name, .. } => name.text.clone(),
                        _ => String::new(),
                    },
                    _ => String::new(),
                };
                return Witness {
                    name: Some(name),
                    args,
                    record: true,
                };
            }
            PTy::Phys(k) => named(p.table.keysets[k.0 as usize].keys[i].text.clone()),
            PTy::Source(k) => {
                if i == 0 {
                    // `Key(k)` is written as the key's name (Rule 8.2).
                    return args.into_iter().next().unwrap_or_else(wild);
                }
                let e = &p.table.keysets[k.0 as usize].encoders[(i - 1) / 2];
                let mut name = e.text.clone();
                name.push_str(if (i - 1).is_multiple_of(2) {
                    ".cw"
                } else {
                    ".ccw"
                });
                named(name)
            }
            PTy::Half(k) => named(p.table.keysets[k.0 as usize].halves[i].text.clone()),
            PTy::Table(names) => named(String::from(names[i])),
            PTy::Output => named(String::from(if i == 0 { "kb" } else { "cc" })),
            PTy::KeyIntent | PTy::Infinite => wild(),
        };
        w.args = args;
        w
    }

    /// `entries`: the branches are keymap entries (a keymap or a base
    /// block), so a key both in a grid and in another entry has two
    /// (Rules 7.17, 8.3).
    fn check_match(
        &self,
        ty: &PTy,
        body: &MatchBody,
        at: Span,
        entries: bool,
        out: &mut Vec<Diagnostic>,
    ) {
        // Every branch, a grid standing for one per key it covers.
        let mut rows: Vec<(Pat, bool, Span)> = Vec::new();
        // The keys with an entry so far: the key, where, from a grid.
        let mut keyed: Vec<(u32, Span, bool)> = Vec::new();
        let key_pat = |key: u32| match ty {
            PTy::Source(_) => Pat::Ctor(Ctor::Index(0), vec![Pat::Ctor(Ctor::Index(key), vec![])]),
            _ => Pat::Ctor(Ctor::Index(key), vec![]),
        };
        let mut broken = false;
        let key_name = |key: u32| match ty {
            PTy::Source(k) | PTy::Phys(k) => self.p.table.keysets[k.0 as usize]
                .keys
                .get(key as usize)
                .map(|n| n.text.clone()),
            _ => None,
        };
        let mut enter = |key: u32, span: Span, grid: bool, out: &mut Vec<Diagnostic>| {
            if let Some(&(_, first, first_grid)) = keyed.iter().find(|(k, _, _)| *k == key) {
                if entries && (grid || first_grid) {
                    out.push(Diagnostic::new(
                        span,
                        DiagKind::DuplicateEntry {
                            first,
                            key: key_name(key),
                        },
                    ));
                }
            } else {
                keyed.push((key, span, grid));
            }
        };
        for item in &body.items {
            match &item.kind {
                MatchItemKind::Branch(b) => {
                    let pat = self.lower(&b.pattern, ty);
                    // Guarded or not, a branch is an entry (Rule 8.3: as branches
                    // written one by one).
                    for alt in Self::alternatives(&pat) {
                        if let Some(key) = Self::key_of(alt, ty) {
                            enter(key, b.pattern.span, false, out);
                        }
                    }
                    rows.push((pat, b.guard.is_some(), b.pattern.span));
                }
                MatchItemKind::Grid(g) => match self.grid_keys(g, out) {
                    Some(keys) => {
                        for (key, span) in keys {
                            enter(key, span, true, out);
                            rows.push((key_pat(key), false, span));
                        }
                    }
                    None => broken = true,
                },
                MatchItemKind::Elided(_) => return,
            }
        }
        let tys = [ty.clone()];
        let mut before: Vec<Vec<Pat>> = Vec::new();
        for (pat, guarded, span) in rows {
            let duplicate = out.iter().any(|d| {
                matches!(d.kind, DiagKind::DuplicateEntry { .. })
                    && span.start <= d.span.start
                    && d.span.end <= span.end
            });
            if !duplicate && !self.useful(&before, std::slice::from_ref(&pat), &tys) {
                out.push(Diagnostic::new(span, DiagKind::Unreachable));
            }
            if !guarded {
                before.push(vec![pat]);
            }
        }
        if broken {
            return; // a grid with an error stands for no branches
        }
        if let Some(mut w) = self.missing(&before, &tys) {
            out.push(Diagnostic::new(
                at,
                DiagKind::NotExhaustive {
                    missing: w.remove(0),
                },
            ));
        }
    }

    /// The alternatives of an or-pattern, or the pattern itself.
    fn alternatives(p: &Pat) -> Vec<&Pat> {
        match p {
            Pat::Or(alts) => alts.iter().flat_map(Self::alternatives).collect(),
            _ => vec![p],
        }
    }

    /// The key a pattern names exactly, on keys or input sources.
    fn key_of(p: &Pat, ty: &PTy) -> Option<u32> {
        match (ty, p) {
            (PTy::Source(_), Pat::Ctor(Ctor::Index(0), args)) => match args.as_slice() {
                [Pat::Ctor(Ctor::Index(k), inner)] if inner.is_empty() => Some(*k),
                _ => None,
            },
            (PTy::Phys(_), Pat::Ctor(Ctor::Index(k), args)) if args.is_empty() => Some(*k),
            _ => None,
        }
    }

    /// The keys a grid's cells cover, with each cell's span: the keys at
    /// the same places in the layout it names, or in the keyset's only
    /// layout (Rule 8.3). `None` if the grid names no layout or has
    /// another shape, which is reported.
    fn grid_keys(&self, g: &Grid, out: &mut Vec<Diagnostic>) -> Option<Vec<(u32, Span)>> {
        let p = self.p;
        let k = p.table.program_keyset?;
        let info = &p.table.keysets[k.0 as usize];
        let no_parts = Vec::new();
        // Outside the entry module the program's keyset has no layout
        // that a module can see (Rule 10.8).
        let parts = if info.opaque {
            &no_parts
        } else {
            let TopItem::Decl(d) = &p.module.items[info.decl.0 as usize] else {
                return None;
            };
            match &d.kind {
                DeclKind::Hardware { parts, .. } | DeclKind::Keyset { parts, .. } => parts,
                _ => return None,
            }
        };
        let layouts: Vec<(Option<&Name>, &Vec<Part>)> = parts
            .iter()
            .filter_map(|part| match &part.kind {
                PartKind::Section {
                    name,
                    second,
                    parts,
                } if name.text == "layout" => Some((second.as_ref(), parts)),
                _ => None,
            })
            .collect();
        let chosen: Vec<&Vec<Part>> = layouts
            .iter()
            .filter(|(n, _)| match &g.name {
                Some(want) => n.is_some_and(|n| n.text == want.text),
                None => true,
            })
            .map(|&(_, parts)| parts)
            .collect();
        let [layout] = chosen[..] else {
            match &g.name {
                // Two layouts of that name: reported at the layout.
                Some(_) if chosen.len() > 1 => {}
                Some(n) => out.push(Diagnostic::new(n.span, DiagKind::UnknownName)),
                None if layouts.is_empty() => out.push(Diagnostic::new(g.span, DiagKind::NoLayout)),
                None => out.push(Diagnostic::new(g.span, DiagKind::UnnamedLayout)),
            }
            return None;
        };
        let rows: Vec<&Vec<Cell>> = layout
            .iter()
            .filter_map(|part| match &part.kind {
                PartKind::Row(cells) => Some(cells),
                _ => None,
            })
            .collect();
        let cell_span = |c: &Cell| match c {
            Cell::Gap(s) => *s,
            Cell::Expr(e) => e.span,
        };
        let row_span = |r: usize| {
            g.rows
                .get(r)
                .and_then(|row| row.first())
                .map(cell_span)
                .unwrap_or(g.span)
        };
        let shape = |row: usize, problem: GridProblem| {
            Diagnostic::new(
                match problem {
                    GridProblem::CellAtGap { cell } | GridProblem::GapAtKey { cell } => {
                        cell_span(&g.rows[row][cell as usize - 1])
                    }
                    _ => row_span(row),
                },
                DiagKind::GridShape {
                    row: row as u32 + 1,
                    problem,
                },
            )
        };
        let mut keys = Vec::new();
        for (r, layout_row) in rows.iter().enumerate() {
            let Some(grid_row) = g.rows.get(r) else {
                out.push(Diagnostic::new(
                    g.span,
                    DiagKind::GridShape {
                        row: r as u32 + 1,
                        problem: GridProblem::Rows {
                            expected: rows.len() as u32,
                            found: g.rows.len() as u32,
                        },
                    },
                ));
                return None;
            };
            if grid_row.len() != layout_row.len() {
                out.push(shape(
                    r,
                    GridProblem::Cells {
                        expected: layout_row.len() as u32,
                        found: grid_row.len() as u32,
                    },
                ));
                return None;
            }
            for (c, (l, cell)) in layout_row.iter().zip(grid_row).enumerate() {
                let cell_no = c as u32 + 1;
                match (l, cell) {
                    (Cell::Gap(_), Cell::Gap(_)) => {}
                    (Cell::Gap(_), Cell::Expr(_)) => {
                        out.push(shape(r, GridProblem::CellAtGap { cell: cell_no }));
                        return None;
                    }
                    (Cell::Expr(_), Cell::Gap(_)) => {
                        out.push(shape(r, GridProblem::GapAtKey { cell: cell_no }));
                        return None;
                    }
                    (Cell::Expr(l), Cell::Expr(e)) => {
                        if let ExprKind::Name(n) = &l.kind
                            && let Some(i) = info.keys.iter().position(|key| key.text == n.text)
                        {
                            keys.push((i as u32, e.span));
                        }
                    }
                }
            }
        }
        if g.rows.len() > rows.len() {
            out.push(shape(
                rows.len(),
                GridProblem::Rows {
                    expected: rows.len() as u32,
                    found: g.rows.len() as u32,
                },
            ));
            return None;
        }
        Some(keys)
    }

    /// The constructors at the head of `rows`' first column.
    fn heads(rows: &[Vec<Pat>], out: &mut Vec<Ctor>) {
        fn add(p: &Pat, out: &mut Vec<Ctor>) {
            match p {
                Pat::Ctor(c, _) => {
                    if !out.contains(c) {
                        out.push(*c);
                    }
                }
                Pat::Or(ps) => ps.iter().for_each(|q| add(q, out)),
                Pat::Wild => {}
            }
        }
        for r in rows {
            add(&r[0], out);
        }
    }

    /// The rows for values built by `c` (of arity `n`), its fields
    /// first.
    fn specialize(rows: &[Vec<Pat>], c: Ctor, n: usize) -> Vec<Vec<Pat>> {
        fn row(p: &Pat, rest: &[Pat], c: Ctor, n: usize, out: &mut Vec<Vec<Pat>>) {
            match p {
                Pat::Wild => {
                    let mut r = vec![Pat::Wild; n];
                    r.extend_from_slice(rest);
                    out.push(r);
                }
                Pat::Ctor(d, args) if *d == c => {
                    let mut r = args.clone();
                    r.resize(n, Pat::Wild);
                    r.extend_from_slice(rest);
                    out.push(r);
                }
                Pat::Ctor(..) => {}
                Pat::Or(ps) => ps.iter().for_each(|q| row(q, rest, c, n, out)),
            }
        }
        let mut out = Vec::new();
        for r in rows {
            row(&r[0], &r[1..], c, n, &mut out);
        }
        out
    }

    /// The rows for values no head constructor builds.
    fn default(rows: &[Vec<Pat>]) -> Vec<Vec<Pat>> {
        fn row(p: &Pat, rest: &[Pat], out: &mut Vec<Vec<Pat>>) {
            match p {
                Pat::Wild => out.push(rest.to_vec()),
                Pat::Ctor(..) => {}
                Pat::Or(ps) => ps.iter().for_each(|q| row(q, rest, out)),
            }
        }
        let mut out = Vec::new();
        for r in rows {
            row(&r[0], &r[1..], &mut out);
        }
        out
    }

    /// Whether some value matches `q` and no row of `rows`.
    fn useful(&self, rows: &[Vec<Pat>], q: &[Pat], tys: &[PTy]) -> bool {
        let Some(first) = q.first() else {
            return rows.is_empty();
        };
        let ty = &tys[0];
        match first {
            Pat::Or(alts) => alts.iter().any(|a| {
                let mut q2 = vec![a.clone()];
                q2.extend_from_slice(&q[1..]);
                self.useful(rows, &q2, tys)
            }),
            Pat::Ctor(c, args) => {
                let fields = self.fields(ty, *c);
                let mut q2 = args.clone();
                q2.resize(fields.len(), Pat::Wild);
                q2.extend_from_slice(&q[1..]);
                let mut t2 = fields.clone();
                t2.extend_from_slice(&tys[1..]);
                self.useful(&Self::specialize(rows, *c, fields.len()), &q2, &t2)
            }
            Pat::Wild => {
                let mut heads = Vec::new();
                Self::heads(rows, &mut heads);
                match self.complete(ty, &heads) {
                    Some(all) => all.into_iter().enumerate().any(|(i, fields)| {
                        let c = Ctor::Index(i as u32);
                        let mut q2 = vec![Pat::Wild; fields.len()];
                        q2.extend_from_slice(&q[1..]);
                        let mut t2 = fields.clone();
                        t2.extend_from_slice(&tys[1..]);
                        self.useful(&Self::specialize(rows, c, fields.len()), &q2, &t2)
                    }),
                    None => self.useful(&Self::default(rows), &q[1..], &tys[1..]),
                }
            }
        }
    }

    /// The constructors of `ty` when `heads` names every one of them.
    fn complete(&self, ty: &PTy, heads: &[Ctor]) -> Option<Vec<Vec<PTy>>> {
        let all = self.ctors(ty)?;
        let covered = (0..all.len() as u32).all(|i| heads.contains(&Ctor::Index(i)));
        (covered && !all.is_empty()).then_some(all)
    }

    /// Values, one per column, that match no row; `None` when every
    /// value matches one.
    fn missing(&self, rows: &[Vec<Pat>], tys: &[PTy]) -> Option<Vec<Witness>> {
        let Some(ty) = tys.first() else {
            return rows.is_empty().then(Vec::new);
        };
        let mut heads = Vec::new();
        Self::heads(rows, &mut heads);
        if let Some(all) = self.complete(ty, &heads) {
            for (i, fields) in all.into_iter().enumerate() {
                let c = Ctor::Index(i as u32);
                let mut t2 = fields.clone();
                t2.extend_from_slice(&tys[1..]);
                if let Some(mut w) = self.missing(&Self::specialize(rows, c, fields.len()), &t2) {
                    let rest = w.split_off(fields.len());
                    let mut out = vec![self.witness(ty, c, w)];
                    out.extend(rest);
                    return Some(out);
                }
            }
            return None;
        }
        let rest = self.missing(&Self::default(rows), &tys[1..])?;
        let head = match self.ctors(ty) {
            Some(all) if !heads.is_empty() => {
                // A constructor no row names, with any fields.
                let i = (0..all.len() as u32)
                    .find(|i| !heads.contains(&Ctor::Index(*i)))
                    .unwrap_or(0);
                let args = all[i as usize].iter().map(|_| wild()).collect();
                self.witness(ty, Ctor::Index(i), args)
            }
            _ => wild(),
        };
        let mut out = vec![head];
        out.extend(rest);
        Some(out)
    }
}

fn wild() -> Witness {
    Witness {
        name: None,
        args: Vec::new(),
        record: false,
    }
}

/// A constant's value as the pattern that matches exactly it, for the
/// values patterns can name.
fn value_pat(v: &Value) -> Option<Pat> {
    let leaf = |c: Ctor| Some(Pat::Ctor(c, Vec::new()));
    match v {
        Value::Int(n) => leaf(Ctor::Int(i64::from(*n))),
        Value::Duration(d) => leaf(Ctor::Duration(*d)),
        Value::Bool(b) => leaf(Ctor::Index(if *b { 0 } else { 1 })),
        Value::HostKey(k) => leaf(Ctor::Index(u32::from(*k))),
        Value::Modifier(m) | Value::Consumer(m) | Value::HostLed(m) => {
            leaf(Ctor::Index(u32::from(*m)))
        }
        Value::Key(_, i) => leaf(Ctor::Index(*i)),
        Value::Variant(_, i, vs) => Some(Pat::Ctor(
            Ctor::Index(*i),
            vs.iter().map(value_pat).collect::<Option<_>>()?,
        )),
        Value::Option(None) => leaf(Ctor::Index(0)),
        Value::Option(Some(x)) => Some(Pat::Ctor(Ctor::Index(1), vec![value_pat(x)?])),
        _ => None,
    }
}
