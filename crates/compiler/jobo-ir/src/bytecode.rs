//! A program as bytecode, and back (`docs/implementation/bytecode-format.md`).
//! The device reads the bytecode with `jobo-bytecode` alone; turning it
//! back into a [`Program`] is for tests and tools, and checks on the way
//! everything the reader leaves to its caller.

use std::cell::{Cell, RefCell};

use jobo_bytecode::{
    BehaviorConst, BehaviorView, Bytecode, Callable, Expr as E, HEADER, Limit, MAGIC, MAX_DEPTH,
    MAX_NESTING, MAX_STRUCTURES, MAX_TYPE_NODES, NONE, Outcome as O, Pattern as P, SECTIONS,
    Section, StructureKind, Subject as S, Term as T, Ty, VERSION, Words, seal,
};

use crate::cfg::{Behavior, Block, Outcome, Stmt, Subject, Term, Timeout, WaitArm};
use crate::expr::{Arm, BinOp, CoerceKind, Expr, ExprKind, Function, HostRead, Pattern, UnOp};
use crate::types::{Type, TypeId, Types, output_words, words_output};
use crate::value::{BehaviorValue, Shape, Structure, Value};
use crate::{Debounce, Hardware, KeyWiring, Mode, Program};

const UNOPS: [UnOp; 4] = [UnOp::Neg, UnOp::Not, UnOp::Size, UnOp::SourceOfKey];
const BINOPS: [BinOp; 16] = [
    BinOp::Or,
    BinOp::And,
    BinOp::Eq,
    BinOp::Ne,
    BinOp::Lt,
    BinOp::Le,
    BinOp::Gt,
    BinOp::Ge,
    BinOp::In,
    BinOp::Union,
    BinOp::Inter,
    BinOp::Add,
    BinOp::Sub,
    BinOp::Mul,
    BinOp::Div,
    BinOp::Rem,
];
const COERCIONS: [CoerceKind; 4] = [
    CoerceKind::IntentOf,
    CoerceKind::OutputOf,
    CoerceKind::BehaviorOf,
    CoerceKind::SomeOf,
];
/// `Host`'s code for `host.suspended`; an LED is its index.
const SUSPENDED: u32 = 0x100;

/// Whether a value of `t` holds a behavior: such a constant is written by
/// structure, since a behavior's words are not settled yet (plan 2c).
fn holds_behavior(types: &Types, t: TypeId) -> bool {
    match types.get(t) {
        Type::Behavior => true,
        Type::Option(x) => holds_behavior(types, *x),
        Type::Record { fields, .. } => fields.iter().any(|f| holds_behavior(types, *f)),
        Type::Enum { variants, .. } => variants
            .iter()
            .any(|v| v.iter().any(|f| holds_behavior(types, *f))),
        _ => false,
    }
}

fn ix<T: PartialEq>(table: &[T], x: &T) -> u32 {
    table.iter().position(|y| y == x).map_or(NONE, |i| i as u32)
}

/// The sections, each its own run of words while they are written.
struct Writer<'p> {
    p: &'p Program,
    consts: Vec<u32>,
    exprs: Vec<u32>,
    patterns: Vec<u32>,
    /// The nesting of the node being written, counted as the reader
    /// counts it (`MAX_DEPTH`), and the deepest so far.
    depth: u32,
    deepest: u32,
}

impl Writer<'_> {
    /// One level deeper: a node the reader enters.
    fn down(&mut self) {
        self.depth += 1;
        self.deepest = self.deepest.max(self.depth);
    }

    fn up(&mut self) {
        self.depth -= 1;
    }

    /// Writes `v`, a value of `t`, and gives its ref. Its parts come
    /// first, so every ref points back.
    fn constant(&mut self, v: &Value, t: TypeId) -> u32 {
        let p = self.p;
        if !holds_behavior(&p.types, t) {
            let r = self.consts.len() as u32;
            p.encode(v, t, &mut self.consts);
            return r;
        }
        self.down();
        let words: Vec<u32> = match (p.types.get(t), v) {
            (Type::Behavior, Value::Behavior(b)) => match b {
                BehaviorValue::Hold(item) => {
                    let [a, b] = output_words(item);
                    vec![0, a, b]
                }
                BehaviorValue::Bootloader => vec![1],
                BehaviorValue::Reset => vec![2],
                BehaviorValue::Decl { id, args } => {
                    let params = p.behaviors.get(*id as usize).map(|b| &b.local_types);
                    let mut w = vec![3, *id, args.len() as u32];
                    for (i, a) in args.iter().enumerate() {
                        match params.and_then(|ps| ps.get(i)) {
                            Some(ty) => {
                                let r = self.constant(a, *ty);
                                w.extend([*ty, r]);
                            }
                            None => w.extend([NONE, NONE]),
                        }
                    }
                    w
                }
            },
            (Type::Option(x), Value::Option(o)) => match o {
                Some(inner) => vec![1, self.constant(inner, *x)],
                None => vec![0],
            },
            (Type::Record { fields, .. }, Value::Record(_, vs)) => fields
                .iter()
                .zip(vs)
                .map(|(f, x)| self.constant(x, *f))
                .collect(),
            (Type::Enum { variants, .. }, Value::Variant(_, i, vs)) => {
                let fields = variants.get(*i as usize).cloned().unwrap_or_default();
                let mut w = vec![*i];
                for (f, x) in fields.iter().zip(vs) {
                    w.push(self.constant(x, *f));
                }
                w
            }
            // Ill-formed IR, which the front end never produces.
            _ => vec![NONE],
        };
        self.up();
        let r = self.consts.len() as u32;
        self.consts.extend(words);
        r
    }

    fn exprs(&mut self, es: &[Expr]) -> Vec<u32> {
        es.iter().map(|e| self.expr(e)).collect()
    }

    fn opt_expr(&mut self, e: Option<&Expr>) -> u32 {
        e.map_or(NONE, |e| self.expr(e))
    }

    fn stmt(&mut self, s: &Stmt) -> [u32; 3] {
        let (tag, a, e) = match s {
            Stmt::Let(slot, e) => (0, *slot, Some(e)),
            Stmt::Assign(slot, e) => (1, *slot, Some(e)),
            Stmt::Claim(e) => (2, 0, Some(e)),
            Stmt::End(e) => (3, 0, Some(e)),
            Stmt::Tap(e) => (4, 0, Some(e)),
            Stmt::Take => (5, 0, None),
            Stmt::Write(v, e) => (6, *v, Some(e)),
            Stmt::Scoped(v, e) => (7, *v, Some(e)),
            Stmt::ScopedAdd(v, e) => (8, *v, Some(e)),
            Stmt::Eval(e) => (9, 0, Some(e)),
        };
        [tag, a, self.opt_expr(e)]
    }

    fn stmts(&mut self, ss: &[Stmt]) -> Vec<u32> {
        ss.iter().flat_map(|s| self.stmt(s)).collect()
    }

    /// Writes `e` after its children, and gives its ref.
    fn expr(&mut self, e: &Expr) -> u32 {
        self.down();
        let list = |tag: u32, head: &[u32], items: Vec<u32>| {
            let mut w = vec![tag, e.ty];
            w.extend(head);
            w.push(items.len() as u32);
            w.extend(items);
            w
        };
        let w: Vec<u32> = match &e.kind {
            ExprKind::Const(v) => vec![0, e.ty, self.constant(v, e.ty)],
            ExprKind::Local(s) => vec![1, e.ty, *s],
            ExprKind::Call { func, args } => {
                let args = self.exprs(args);
                list(2, &[*func], args)
            }
            ExprKind::CallValue { callee, args } => {
                let c = self.expr(callee);
                let args = self.exprs(args);
                list(3, &[c], args)
            }
            ExprKind::Unary(op, x) => vec![4, e.ty, ix(&UNOPS, op), self.expr(x)],
            ExprKind::Binary(op, l, r) => {
                let (l, r) = (self.expr(l), self.expr(r));
                vec![5, e.ty, ix(&BINOPS, op), l, r]
            }
            ExprKind::Field(x, i) => vec![6, e.ty, self.expr(x), *i],
            ExprKind::Record(id, es) => {
                let es = self.exprs(es);
                list(7, &[*id], es)
            }
            ExprKind::Variant(id, v, es) => {
                let es = self.exprs(es);
                list(8, &[*id, *v], es)
            }
            ExprKind::Set(es) => {
                let es = self.exprs(es);
                list(9, &[], es)
            }
            ExprKind::If(c, t, o) => {
                let (c, t, o) = (self.expr(c), self.expr(t), self.expr(o));
                vec![10, e.ty, c, t, o]
            }
            ExprKind::Match(head, arms) => {
                let h = self.expr(head);
                let mut w = vec![11, e.ty, h, arms.len() as u32];
                for arm in arms {
                    let pat = self.pattern(&arm.pattern);
                    let guard = self.opt_expr(arm.guard.as_ref());
                    let body = self.expr(&arm.body);
                    w.extend([pat, guard, body]);
                }
                w
            }
            ExprKind::Block(ss, tail) => {
                let stmts = self.stmts(ss);
                let tail = self.opt_expr(tail.as_deref());
                let mut w = vec![12, e.ty, ss.len() as u32];
                w.extend(stmts);
                w.push(tail);
                w
            }
            ExprKind::While(c, body) => {
                let (c, body) = (self.expr(c), self.expr(body));
                vec![13, e.ty, c, body]
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                let (s, en, b) = (self.expr(start), self.expr(end), self.expr(body));
                vec![14, e.ty, *var, s, en, b]
            }
            ExprKind::ForIn { var, set, body, .. } => {
                let (s, b) = (self.expr(set), self.expr(body));
                vec![23, e.ty, *var, s, b]
            }
            ExprKind::Coerce(k, x) => vec![15, e.ty, ix(&COERCIONS, k), self.expr(x)],
            ExprKind::Host(h) => {
                let code = match h {
                    HostRead::Led(i) => *i as u32,
                    HostRead::Suspended => SUSPENDED,
                };
                vec![16, e.ty, code]
            }
            ExprKind::Behavior { id, args, site } => {
                let args = self.exprs(args);
                list(17, &[*id, *site], args)
            }
            ExprKind::Intent { key, add, suppress } => {
                let (k, a, s) = (self.expr(key), self.expr(add), self.expr(suppress));
                vec![18, e.ty, k, a, s]
            }
            ExprKind::Return(x) => vec![19, e.ty, self.expr(x)],
            ExprKind::SelfSource => vec![20, e.ty],
            ExprKind::State(v) => vec![21, e.ty, *v],
            ExprKind::BaseValue(v) => vec![22, e.ty, *v],
        };
        self.up();
        let r = self.exprs.len() as u32;
        self.exprs.extend(w);
        r
    }

    /// Writes `pat` after its subpatterns, and gives its ref.
    fn pattern(&mut self, pat: &Pattern) -> u32 {
        self.down();
        let mut list = |w: &mut Vec<u32>, subs: &[Pattern]| {
            let subs: Vec<u32> = subs.iter().map(|s| self.pattern(s)).collect();
            w.push(subs.len() as u32);
            w.extend(subs);
        };
        let w: Vec<u32> = match pat {
            Pattern::Wild => vec![0],
            Pattern::Bind(s) => vec![1, *s],
            Pattern::Value(t, v) => vec![2, *t, self.constant(v, *t)],
            Pattern::Variant(id, v, subs) => {
                let mut w = vec![3, *id, *v];
                list(&mut w, subs);
                w
            }
            Pattern::Record(id, subs) => {
                let mut w = vec![4, *id];
                list(&mut w, subs);
                w
            }
            Pattern::Some(sub) => vec![5, self.pattern(sub)],
            Pattern::None => vec![6],
            Pattern::SourceKey(k) => vec![7, *k as u32],
            Pattern::SourceOfKey(sub) => vec![8, self.pattern(sub)],
            Pattern::Or(subs) => {
                let mut w = vec![9];
                list(&mut w, subs);
                w
            }
        };
        self.up();
        let r = self.patterns.len() as u32;
        self.patterns.extend(w);
        r
    }

    fn callable(&mut self, f: &Function) -> Vec<u32> {
        let body = self.expr(&f.body);
        let mut w = vec![f.params, f.locals, f.result, body];
        w.extend(&f.local_types);
        w
    }

    /// A wait's outcome, 3 words.
    fn outcome(&mut self, o: &Outcome) -> [u32; 3] {
        let mut subject = |kind: u32, s: &Subject| {
            let (tag, pat) = match s {
                Subject::SelfSource => (0, None),
                Subject::Other(p) => (1, p.as_ref()),
                Subject::Source(p) => (2, Some(p)),
                Subject::Deferred(p) => (3, p.as_ref()),
            };
            [kind, tag, pat.map_or(NONE, |p| self.pattern(p))]
        };
        match o {
            Outcome::Press(s) => subject(0, s),
            Outcome::Release(s) => subject(1, s),
            Outcome::Led(i, on) => [2, *i as u32, on.map_or(2, |b| b as u32)],
            Outcome::Suspend => [3, 0, 0],
            Outcome::Resume => [4, 0, 0],
            Outcome::Full => [5, 0, 0],
        }
    }

    fn term(&mut self, t: &Term) -> Vec<u32> {
        match t {
            Term::Goto(b) => vec![0, *b],
            Term::If(c, a, b) => vec![1, self.expr(c), *a, *b],
            Term::Match(head, arms) => {
                let h = self.expr(head);
                let mut w = vec![2, h, arms.len() as u32];
                for (pat, guard, block) in arms {
                    let pat = self.pattern(pat);
                    w.extend([pat, self.opt_expr(guard.as_ref()), *block]);
                }
                w
            }
            Term::Wait {
                outcomes,
                timeout,
                deferring,
            } => {
                let mut w = vec![3, *deferring as u32, outcomes.len() as u32];
                for arm in outcomes {
                    w.extend(self.outcome(&arm.outcome));
                    w.extend([self.opt_expr(arm.guard.as_ref()), arm.block]);
                }
                match timeout {
                    Some(t) => {
                        let d = self.expr(&t.duration);
                        w.extend([d, self.opt_expr(t.guard.as_ref()), t.block]);
                    }
                    None => w.extend([NONE, NONE, NONE]),
                }
                w
            }
            Term::Finish => vec![4],
            Term::Become { tap, target } => vec![5, *tap as u32, self.expr(target)],
            Term::Bootloader => vec![6],
            Term::Reset => vec![7],
        }
    }

    /// A behavior's words, with its block refs relative to its own start.
    fn behavior(&mut self, b: &Behavior) -> Vec<u32> {
        let mut w = vec![b.params, b.locals, b.entry, b.blocks.len() as u32];
        w.extend(&b.local_types);
        let refs = w.len();
        w.resize(refs + b.blocks.len(), 0);
        for (j, block) in b.blocks.iter().enumerate() {
            w[refs + j] = w.len() as u32;
            w.push(block.stmts.len() as u32);
            let stmts = self.stmts(&block.stmts);
            w.extend(stmts);
            let term = self.term(&block.term);
            w.extend(term);
        }
        w
    }
}

/// A count, a ref per entry, then the entries.
fn table(entries: Vec<Vec<u32>>) -> Vec<u32> {
    let mut w = vec![entries.len() as u32];
    let mut at = 1 + entries.len() as u32;
    for e in &entries {
        w.push(at);
        at += e.len() as u32;
    }
    w.extend(entries.into_iter().flatten());
    w
}

fn type_words(t: &Type) -> Vec<u32> {
    let scalar = |tag: u32| vec![tag];
    match t {
        Type::Unit => scalar(0),
        Type::Bool => scalar(1),
        Type::Int => scalar(2),
        Type::Duration => scalar(3),
        Type::HostKey => scalar(4),
        Type::Modifier => scalar(5),
        Type::Consumer => scalar(6),
        Type::HostLed => scalar(7),
        Type::Intent => scalar(8),
        Type::Output => scalar(9),
        Type::Source => scalar(10),
        Type::Key => scalar(11),
        Type::Half => scalar(12),
        Type::Behavior => scalar(13),
        Type::Function => scalar(14),
        Type::Enum { id, variants } => {
            let mut w = vec![15, *id, variants.len() as u32];
            for v in variants {
                w.push(v.len() as u32);
                w.extend(v);
            }
            w
        }
        Type::Record { id, fields } => {
            let mut w = vec![16, *id, fields.len() as u32];
            w.extend(fields);
            w
        }
        Type::Set(e) => vec![17, *e],
        Type::Option(x) => vec![18, *x],
    }
}

/// A structure: `[kind, id, data, n, children…]`, the kinds as in
/// behavior constants.
fn structure_words(s: &Structure) -> Vec<u32> {
    let (kind, id, children): (u32, u32, &[u32]) = match &s.shape {
        Shape::Hold => (0, 0, &[]),
        Shape::Bootloader => (1, 0, &[]),
        Shape::Reset => (2, 0, &[]),
        Shape::Decl { id, children } => (3, *id, children),
    };
    let mut w = vec![kind, id, s.data, children.len() as u32];
    w.extend(children);
    w
}

/// The nodes of each type of `p`, written out as a tree, or the type
/// that passes `MAX_TYPE_NODES`.
fn type_nodes(p: &Program) -> Result<(), Limit> {
    let mut nodes: Vec<u32> = Vec::new();
    for ty in p.types.list() {
        let parts: Vec<TypeId> = match ty {
            Type::Enum { variants, .. } => variants.iter().flatten().copied().collect(),
            Type::Record { fields, .. } => fields.clone(),
            Type::Set(c) | Type::Option(c) => vec![*c],
            _ => Vec::new(),
        };
        let n = parts.iter().fold(1u32, |n, c| {
            n.saturating_add(nodes.get(*c as usize).copied().unwrap_or(0))
        });
        if n > MAX_TYPE_NODES {
            return Err(Limit::TypeNodes);
        }
        nodes.push(n);
    }
    Ok(())
}

/// `p` as bytecode, or the limit of the format it passes
/// (`docs/implementation/bytecode-format.md`).
pub fn to_bytecode(p: &Program) -> Result<Vec<u8>, Limit> {
    if p.structures.len() > MAX_STRUCTURES as usize {
        return Err(Limit::Structures);
    }
    // The front end refuses a program the bounds cannot count (a
    // `for` loop that claims, its bound unknown); hand-built IR gets
    // the claims and the burst of none.
    let bounds = crate::bounds(p).unwrap_or_else(|_| crate::Bounds {
        claims: u32::MAX,
        burst: u32::MAX,
        ..crate::bounds::need_only(p)
    });
    if bounds.depth > MAX_NESTING {
        return Err(Limit::Nesting);
    }
    type_nodes(p)?;
    let mut wr = Writer {
        p,
        consts: Vec::new(),
        exprs: Vec::new(),
        patterns: Vec::new(),
        depth: 0,
        deepest: 0,
    };
    let functions = table(p.functions.iter().map(|f| wr.callable(f)).collect());
    let bindings = table(p.bindings.iter().map(|f| wr.callable(f)).collect());
    let behaviors = {
        let entries: Vec<Vec<u32>> = p.behaviors.iter().map(|b| wr.behavior(b)).collect();
        let mut w = table(entries);
        // Block refs are relative to the section, like every ref.
        for (i, b) in p.behaviors.iter().enumerate() {
            let at = w[1 + i];
            let refs = at as usize + 4 + b.local_types.len();
            for r in &mut w[refs..refs + b.blocks.len()] {
                *r += at;
            }
        }
        w
    };
    let mut states = vec![p.states.len() as u32];
    for (v, t) in p.states.iter().zip(&p.state_types) {
        let c = wr.constant(v, *t);
        states.extend([*t, c]);
    }
    let types = table(p.types.list().iter().map(type_words).collect());
    let info = vec![
        p.keys as u32,
        p.encoders as u32,
        p.indicators as u32,
        p.halves as u32,
        p.deferral_capacity,
        p.behavior_data,
        p.keymap,
        p.handovers,
        bounds.claims,
        bounds.stack,
        bounds.depth,
        p.chain,
        bounds.burst,
    ];
    if wr.deepest > MAX_DEPTH {
        return Err(Limit::Depth);
    }
    let structures = table(p.structures.iter().map(structure_words).collect());
    let hardware = hardware_words(&p.hardware);
    let sections = [
        info,
        types,
        wr.consts,
        wr.exprs,
        wr.patterns,
        functions,
        bindings,
        behaviors,
        states,
        structures,
    ];
    let (mcu, bootloader) = p.target.words();
    let mut w = vec![MAGIC, VERSION, 0, 0, mcu, bootloader, SECTIONS, 0];
    let mut at = HEADER + 2 * SECTIONS;
    for s in &sections {
        w.extend([at, s.len() as u32]);
        at += s.len() as u32;
    }
    // The reserved section, then Hardware.
    w.extend([0, 0, at, hardware.len() as u32]);
    w.extend(sections.into_iter().flatten());
    w.extend(hardware);
    seal(&mut w);
    Ok(w.iter().flat_map(|x| x.to_le_bytes()).collect())
}

/// Reads a program back, checking what the reader leaves to its caller:
/// type ids within the table, numbers within their enums, the nesting
/// depth (`MAX_DEPTH`), and that no node is a child twice, which the
/// writer never does and which would make the tree grow exponentially.
struct Reader<'a, 'p> {
    code: &'p Bytecode<'a>,
    p: Program,
    depth: Cell<u32>,
    /// The nodes already read, of Constants, Exprs and Patterns.
    seen: [RefCell<Vec<bool>>; 3],
}

impl Reader<'_, '_> {
    /// Enters node `r` of pool `i`: the first time, and not too deep.
    fn enter(&self, i: usize, r: u32) -> Option<()> {
        let mut seen = self.seen[i].borrow_mut();
        let slot = seen.get_mut(r as usize)?;
        if *slot || self.depth.get() >= MAX_DEPTH {
            return None;
        }
        *slot = true;
        self.depth.set(self.depth.get() + 1);
        Some(())
    }

    /// Reads node `r` of pool `i` with `read`, inside the checks.
    fn within<T>(&self, i: usize, r: u32, read: &dyn Fn() -> Option<T>) -> Option<T> {
        self.enter(i, r)?;
        let out = read();
        self.depth.set(self.depth.get() - 1);
        out
    }

    fn ty(&self, t: u32) -> Option<TypeId> {
        ((t as usize) < self.p.types.len()).then_some(t)
    }

    fn types(&self, w: Words<'_>) -> Option<Vec<TypeId>> {
        w.map(|t| self.ty(t)).collect()
    }

    fn constant(&self, r: u32, t: TypeId) -> Option<Value> {
        let p = &self.p;
        if !holds_behavior(&p.types, t) {
            // Flat words; a constant of no words may share its ref.
            let w: Vec<u32> = self.code.constant(r, p.words(t))?.collect();
            return p.decode(&w, t);
        }
        self.within(0, r, &|| self.structural(r, t))
    }

    /// A constant whose type holds a behavior.
    fn structural(&self, r: u32, t: TypeId) -> Option<Value> {
        let p = &self.p;
        let code = self.code;
        let part = |at: u32| code.const_part(r, at);
        Some(match p.types.get(t) {
            Type::Behavior => Value::Behavior(match code.behavior_const(r)? {
                BehaviorConst::Hold(w) => {
                    let w: Vec<u32> = w.collect();
                    BehaviorValue::Hold(words_output(&w)?)
                }
                BehaviorConst::Bootloader => BehaviorValue::Bootloader,
                BehaviorConst::Reset => BehaviorValue::Reset,
                BehaviorConst::Decl { id, args } => {
                    let args = args
                        .map(|(ty, a)| self.constant(a, self.ty(ty)?))
                        .collect::<Option<_>>()?;
                    BehaviorValue::Decl { id, args }
                }
            }),
            Type::Option(x) => match code.constant(r, 1)?.get(0)? {
                0 => Value::Option(None),
                1 => Value::Option(Some(Box::new(self.constant(part(1)?, *x)?))),
                _ => return None,
            },
            Type::Record { id, fields } => {
                let vs = (0..fields.len() as u32)
                    .zip(fields)
                    .map(|(i, f)| self.constant(part(i)?, *f))
                    .collect::<Option<_>>()?;
                Value::Record(*id, vs)
            }
            Type::Enum { id, variants } => {
                let v = code.constant(r, 1)?.get(0)?;
                let fields = variants.get(v as usize)?;
                let vs = (1..=fields.len() as u32)
                    .zip(fields)
                    .map(|(i, f)| self.constant(part(i)?, *f))
                    .collect::<Option<_>>()?;
                Value::Variant(*id, v, vs)
            }
            _ => return None,
        })
    }

    fn exprs(&self, w: Words<'_>) -> Option<Vec<Expr>> {
        w.map(|r| self.expr(r)).collect()
    }

    fn opt_expr(&self, r: Option<u32>) -> Option<Option<Expr>> {
        match r {
            Some(r) => Some(Some(self.expr(r)?)),
            None => Some(None),
        }
    }

    fn stmt(&self, s: jobo_bytecode::Stmt) -> Option<Stmt> {
        let e = || self.expr(s.expr?);
        Some(match s.tag {
            0 => Stmt::Let(s.a, e()?),
            1 => Stmt::Assign(s.a, e()?),
            2 => Stmt::Claim(e()?),
            3 => Stmt::End(e()?),
            4 => Stmt::Tap(e()?),
            5 if s.a == 0 && s.expr.is_none() => Stmt::Take,
            6 => Stmt::Write(s.a, e()?),
            7 => Stmt::Scoped(s.a, e()?),
            8 => Stmt::ScopedAdd(s.a, e()?),
            9 => Stmt::Eval(e()?),
            _ => return None,
        })
    }

    fn stmts(&self, ss: jobo_bytecode::Stmts<'_>) -> Option<Vec<Stmt>> {
        ss.map(|s| self.stmt(s)).collect()
    }

    fn expr(&self, r: u32) -> Option<Expr> {
        self.within(1, r, &|| self.expr_at(r))
    }

    fn expr_at(&self, r: u32) -> Option<Expr> {
        let (ty, e) = self.code.expr(r)?;
        let ty = self.ty(ty)?;
        let x = |r| self.expr(r).map(Box::new);
        let kind = match e {
            E::Const(c) => ExprKind::Const(self.constant(c, ty)?),
            E::Local(s) => ExprKind::Local(s),
            E::Call { func, args } => ExprKind::Call {
                func,
                args: self.exprs(args)?,
            },
            E::CallValue { callee, args } => ExprKind::CallValue {
                callee: x(callee)?,
                args: self.exprs(args)?,
            },
            E::Unary(op, a) => ExprKind::Unary(*UNOPS.get(op as usize)?, x(a)?),
            E::Binary(op, l, rr) => ExprKind::Binary(*BINOPS.get(op as usize)?, x(l)?, x(rr)?),
            E::Field(a, i) => ExprKind::Field(x(a)?, i),
            E::Record(id, es) => ExprKind::Record(id, self.exprs(es)?),
            E::Variant(id, v, es) => ExprKind::Variant(id, v, self.exprs(es)?),
            E::Set(es) => ExprKind::Set(self.exprs(es)?),
            E::If(c, t, o) => ExprKind::If(x(c)?, x(t)?, x(o)?),
            E::Match(head, arms) => ExprKind::Match(
                x(head)?,
                arms.map(|(pat, guard, body)| {
                    Some(Arm {
                        pattern: self.pattern(pat)?,
                        guard: self.opt_expr(guard)?,
                        body: self.expr(body)?,
                    })
                })
                .collect::<Option<_>>()?,
            ),
            E::Block(ss, tail) => {
                ExprKind::Block(self.stmts(ss)?, self.opt_expr(tail)?.map(Box::new))
            }
            E::While(c, b) => ExprKind::While(x(c)?, x(b)?),
            E::For {
                var,
                start,
                end,
                body,
            } => ExprKind::For {
                var,
                start: x(start)?,
                end: x(end)?,
                body: x(body)?,
                site: 0,
            },
            E::ForIn { var, set, body } => ExprKind::ForIn {
                var,
                set: x(set)?,
                body: x(body)?,
                site: 0,
            },
            E::Coerce(k, a) => ExprKind::Coerce(*COERCIONS.get(k as usize)?, x(a)?),
            E::Host(code) => ExprKind::Host(match code {
                SUSPENDED => HostRead::Suspended,
                i => HostRead::Led(u8::try_from(i).ok()?),
            }),
            E::Behavior { id, site, args } => ExprKind::Behavior {
                id,
                args: self.exprs(args)?,
                site,
            },
            E::Intent { key, add, suppress } => ExprKind::Intent {
                key: x(key)?,
                add: x(add)?,
                suppress: x(suppress)?,
            },
            E::Return(a) => ExprKind::Return(x(a)?),
            E::SelfSource => ExprKind::SelfSource,
            E::State(v) => ExprKind::State(v),
            E::BaseValue(v) => ExprKind::BaseValue(v),
        };
        Some(Expr { ty, kind })
    }

    fn patterns(&self, w: Words<'_>) -> Option<Vec<Pattern>> {
        w.map(|r| self.pattern(r)).collect()
    }

    fn pattern(&self, r: u32) -> Option<Pattern> {
        self.within(2, r, &|| self.pattern_at(r))
    }

    fn pattern_at(&self, r: u32) -> Option<Pattern> {
        Some(match self.code.pattern(r)? {
            P::Wild => Pattern::Wild,
            P::Bind(s) => Pattern::Bind(s),
            P::Value { ty, constant } => {
                let ty = self.ty(ty)?;
                Pattern::Value(ty, self.constant(constant, ty)?)
            }
            P::Variant { id, variant, subs } => Pattern::Variant(id, variant, self.patterns(subs)?),
            P::Record { id, subs } => Pattern::Record(id, self.patterns(subs)?),
            P::Some(s) => Pattern::Some(Box::new(self.pattern(s)?)),
            P::None => Pattern::None,
            P::SourceKey(k) => Pattern::SourceKey(u16::try_from(k).ok()?),
            P::SourceOfKey(s) => Pattern::SourceOfKey(Box::new(self.pattern(s)?)),
            P::Or(subs) => Pattern::Or(self.patterns(subs)?),
        })
    }

    fn function(&self, f: Callable<'_>) -> Option<Function> {
        Some(Function {
            params: f.params,
            locals: f.locals,
            local_types: self.types(f.local_types)?,
            result: self.ty(f.result)?,
            body: self.expr(f.body)?,
        })
    }

    fn opt_pattern(&self, r: Option<u32>) -> Option<Option<Pattern>> {
        match r {
            Some(r) => Some(Some(self.pattern(r)?)),
            None => Some(None),
        }
    }

    fn outcome(&self, o: O) -> Option<Outcome> {
        let subject = |s| {
            Some(match s {
                S::SelfSource => Subject::SelfSource,
                S::Other(p) => Subject::Other(self.opt_pattern(p)?),
                S::Source(p) => Subject::Source(self.pattern(p)?),
                S::Deferred(p) => Subject::Deferred(self.opt_pattern(p)?),
            })
        };
        Some(match o {
            O::Press(s) => Outcome::Press(subject(s)?),
            O::Release(s) => Outcome::Release(subject(s)?),
            O::Led(i, on) => Outcome::Led(i, on),
            O::Suspend => Outcome::Suspend,
            O::Resume => Outcome::Resume,
            O::Full => Outcome::Full,
        })
    }

    fn behavior(&self, b: BehaviorView<'_>) -> Option<Behavior> {
        let n = b.blocks_len();
        let block = |j: u32| (j < n).then_some(j);
        let blocks = (0..n)
            .map(|j| {
                let v = b.block(j)?;
                let term = match v.term {
                    T::Goto(j) => Term::Goto(block(j)?),
                    T::If(c, t, o) => Term::If(self.expr(c)?, block(t)?, block(o)?),
                    T::Match(head, arms) => Term::Match(
                        self.expr(head)?,
                        arms.map(|(p, g, j)| {
                            Some((self.pattern(p)?, self.opt_expr(g)?, block(j)?))
                        })
                        .collect::<Option<_>>()?,
                    ),
                    T::Wait {
                        deferring,
                        outcomes,
                        timeout,
                    } => Term::Wait {
                        outcomes: outcomes
                            .map(|(o, g, j)| {
                                Some(WaitArm {
                                    outcome: self.outcome(o)?,
                                    guard: self.opt_expr(g)?,
                                    block: block(j)?,
                                })
                            })
                            .collect::<Option<_>>()?,
                        timeout: match timeout {
                            Some((d, g, j)) => Some(Timeout {
                                duration: self.expr(d)?,
                                guard: self.opt_expr(g)?,
                                block: block(j)?,
                            }),
                            None => None,
                        },
                        deferring,
                    },
                    T::Finish => Term::Finish,
                    T::Become { tap, target } => Term::Become {
                        tap,
                        target: self.expr(target)?,
                    },
                    T::Bootloader => Term::Bootloader,
                    T::Reset => Term::Reset,
                };
                Some(Block {
                    stmts: self.stmts(v.stmts)?,
                    term,
                })
            })
            .collect::<Option<_>>()?;
        Some(Behavior {
            params: b.params,
            locals: b.locals,
            local_types: self.types(b.local_types)?,
            blocks,
            entry: block(b.entry)?,
        })
    }
}

/// The type with id `t`, whose component types must come before it.
fn read_type(code: &Bytecode<'_>, t: u32) -> Option<Type> {
    let before = |x: u32| (x < t).then_some(x);
    let list = |w: Words<'_>| w.map(before).collect::<Option<Vec<_>>>();
    Some(match code.ty(t)? {
        Ty::Unit => Type::Unit,
        Ty::Bool => Type::Bool,
        Ty::Int => Type::Int,
        Ty::Duration => Type::Duration,
        Ty::HostKey => Type::HostKey,
        Ty::Modifier => Type::Modifier,
        Ty::Consumer => Type::Consumer,
        Ty::HostLed => Type::HostLed,
        Ty::Intent => Type::Intent,
        Ty::Output => Type::Output,
        Ty::Source => Type::Source,
        Ty::Key => Type::Key,
        Ty::Half => Type::Half,
        Ty::Behavior => Type::Behavior,
        Ty::Function => Type::Function,
        Ty::Enum { id, variants } => {
            if variants.len() as usize > variants.count() {
                return None;
            }
            Type::Enum {
                id,
                variants: variants.map(list).collect::<Option<_>>()?,
            }
        }
        Ty::Record { id, fields } => Type::Record {
            id,
            fields: list(fields)?,
        },
        Ty::Set(e) => Type::Set(before(e)?),
        Ty::Option(x) => Type::Option(before(x)?),
    })
}

/// The Hardware section's words (`jobo_bytecode`'s `hardware.rs`).
fn hardware_words(h: &Hardware) -> Vec<u32> {
    let long = |w: &mut Vec<u32>, x: u64| w.extend([x as u32, (x >> 32) as u32]);
    let debounce = |w: &mut Vec<u32>, d: &Debounce| {
        w.push(match d.mode {
            Mode::Eager => 0,
            Mode::Deferred => 1,
        });
        long(w, d.duration);
    };
    let mut w = Vec::new();
    long(&mut w, h.timing.scan_period);
    long(&mut w, h.timing.latency);
    w.push(h.keys.len() as u32);
    for k in &h.keys {
        debounce(&mut w, &k.press);
        debounce(&mut w, &k.release);
    }
    w.push(h.encoders.len() as u32);
    for e in &h.encoders {
        w.extend([e.resolution as u32, e.reversed as u32]);
    }
    w.extend([
        h.host.remote_wakeup as u32,
        h.host.capacity.map_or(0, u32::from),
    ]);
    for k in 0..h.keys.len() {
        w.extend(match h.keys_wiring.get(k).copied().unwrap_or_default() {
            KeyWiring::Direct { pin, active_high } => [0, pin, active_high as u32],
            KeyWiring::Other => [1, 0, 0],
        });
    }
    for e in 0..h.encoders.len() {
        let pins = h.encoder_pins.get(e).copied().unwrap_or_default();
        w.extend([pins.a, pins.b]);
    }
    for i in &h.indicators {
        w.extend([i.pin, i.lit_high as u32]);
    }
    w
}

/// The Hardware section read back; empty when it does not read, as for
/// a program built by hand whose counts differ from Info's.
fn read_hardware(code: &Bytecode<'_>) -> Hardware {
    let read = || {
        let info = code.info()?;
        Some(Hardware {
            timing: code.timing()?,
            keys: (0..info.keys as u32)
                .map(|k| code.key_setting(k))
                .collect::<Option<_>>()?,
            encoders: (0..info.encoders as u32)
                .map(|e| code.encoder_setting(e))
                .collect::<Option<_>>()?,
            host: code.host()?,
            keys_wiring: (0..info.keys as u32)
                .map(|k| code.key_wiring(k))
                .collect::<Option<_>>()?,
            encoder_pins: (0..info.encoders as u32)
                .map(|e| code.encoder_pins(e))
                .collect::<Option<_>>()?,
            indicators: (0..info.indicators as u32)
                .map(|i| code.indicator_pin(i))
                .collect::<Option<_>>()?,
        })
    };
    read().unwrap_or_default()
}

/// The program `code` holds, or `None` if it is ill-formed.
pub fn from_bytecode(code: &Bytecode<'_>) -> Option<Program> {
    let info = code.info()?;
    let mut types = Types::default();
    // Each type's nodes, written out as a tree.
    let mut nodes: Vec<u32> = Vec::new();
    for t in 0..code.types_len() {
        let ty = read_type(code, t)?;
        let parts: Vec<TypeId> = match &ty {
            Type::Enum { variants, .. } => variants.iter().flatten().copied().collect(),
            Type::Record { fields, .. } => fields.clone(),
            Type::Set(c) | Type::Option(c) => vec![*c],
            _ => Vec::new(),
        };
        let n = parts
            .iter()
            .fold(1u32, |n, c| n.saturating_add(nodes[*c as usize]));
        if n > MAX_TYPE_NODES || types.intern(ty) != t {
            // Too large, or the same type twice.
            return None;
        }
        nodes.push(n);
    }
    let pool = |s: Section| RefCell::new(vec![false; code.section(s).1 as usize]);
    let mut r = Reader {
        code,
        p: Program {
            keys: info.keys,
            encoders: info.encoders,
            indicators: info.indicators,
            halves: info.halves,
            deferral_capacity: info.deferral_capacity,
            behavior_data: info.behavior_data,
            keymap: info.keymap,
            handovers: info.handovers,
            chain: info.chain,
            hardware: read_hardware(code),
            target: {
                let (mcu, bootloader) = code.target();
                jobo_bytecode::target::Target::from_words(mcu, bootloader)?
            },
            types,
            ..Program::default()
        },
        depth: Cell::new(0),
        seen: [
            pool(Section::Constants),
            pool(Section::Exprs),
            pool(Section::Patterns),
        ],
    };
    let functions = (0..code.functions_len())
        .map(|i| r.function(code.function(i)?))
        .collect::<Option<_>>()?;
    let bindings = (0..code.bindings_len())
        .map(|i| r.function(code.binding(i)?))
        .collect::<Option<_>>()?;
    let mut states = Vec::new();
    let mut state_types = Vec::new();
    for i in 0..code.states_len() {
        let (ty, c) = code.state(i)?;
        let ty = r.ty(ty)?;
        states.push(r.constant(c, ty)?);
        state_types.push(ty);
    }
    r.p.functions = functions;
    r.p.bindings = bindings;
    let behaviors = (0..code.behaviors_len())
        .map(|i| r.behavior(code.behavior(i)?))
        .collect::<Option<_>>()?;
    r.p.behaviors = behaviors;
    r.p.states = states;
    r.p.state_types = state_types;
    r.p.structures = (0..code.structures_len())
        .map(|s| {
            let v = code.structure(s)?;
            let shape = match v.kind {
                StructureKind::Hold => Shape::Hold,
                StructureKind::Bootloader => Shape::Bootloader,
                StructureKind::Reset => Shape::Reset,
                StructureKind::Decl(id) => Shape::Decl {
                    id,
                    children: v.children.collect(),
                },
            };
            Some(Structure {
                shape,
                data: v.data,
            })
        })
        .collect::<Option<_>>()?;
    Some(r.p)
}
