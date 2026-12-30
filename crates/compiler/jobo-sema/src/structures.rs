//! Behavior values are finite (Rule 7.10). The places that make
//! behavior values form a graph, with an edge from X to S where a value
//! made at X can end up inside a value made at S. A cycle means values
//! that can grow without bound, and is an error; without one, the graph
//! bounds the data a behavior value holds (milestone 4 design, §5.1).
//!
//! A behavior value's data does not include which behavior each of its
//! nested parts is: the value's structure number names the whole tree.
//! The analysis lists every structure the program can make (plan 2c),
//! and `behavior_data` is the most data any of them holds, so
//! `1 + behavior_data` words hold any value.
//!
//! The analysis runs on the lowered program, where every construction
//! is explicit and numbered program-wide. Values flow through slots,
//! function results, records and patterns, per declaration and whatever
//! branch is taken, until nothing changes.

use std::collections::{BTreeSet, HashMap};

use jobo_bytecode::NONE;
use jobo_ir as ir;
use jobo_syntax::Span;

use crate::diag::{DiagKind, Diagnostic};
use crate::units::UnitId;

/// What a slot or expression can hold, as far as behavior values go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Node {
    /// A value made at a construction site.
    Site(u32),
    /// A value with no parts that flow (an output item used as a
    /// behavior, `bootloader`, `reset`, a constant), by its structure.
    Leaf(u32),
}

/// Whose slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Owner {
    Function(u32),
    Behavior(u32),
    Binding(u32),
}

type Nodes = BTreeSet<Node>;

pub(crate) struct Flow<'p> {
    pub(crate) p: &'p ir::Program,
    slots: HashMap<(Owner, u32), Nodes>,
    results: HashMap<u32, Nodes>,
    /// For each site, what each argument can hold, and its type.
    args: HashMap<u32, Vec<(ir::TypeId, Nodes)>>,
    /// The functions used as values: what a call through a value of
    /// function type can call (Rule 7.13).
    values: BTreeSet<u32>,
    changed: bool,
    /// The behavior each site makes.
    ids: HashMap<u32, u32>,
    /// The structures listed so far, and each shape's number.
    pub(crate) table: Vec<ir::Structure>,
    pub(crate) index: HashMap<ir::Shape, u32>,
    /// More than `MAX_LISTED` structures were found.
    full: bool,
    /// The structures each site can make, once listed.
    pub(crate) made: HashMap<u32, Vec<u32>>,
}

/// The most structures sema lists. The bytecode holds fewer
/// (`jobo_bytecode::MAX_STRUCTURES`, reported when it is written); this
/// one keeps a listing that grows as a product from running away. Below
/// it, every structure is listed, so the checks that use them are
/// complete.
pub(crate) const MAX_LISTED: u32 = 1 << 16;

/// Reports a place whose values can grow, or more structures than
/// `MAX_LISTED`, and otherwise lists the structures and sets
/// `behavior_data`. Whether the program is free of both.
pub(crate) fn check(
    program: &mut ir::Program,
    sites: &[(Option<UnitId>, Span)],
    fallback: Span,
    out: &mut Vec<Diagnostic>,
) -> bool {
    let mut f = Flow {
        p: program,
        slots: HashMap::new(),
        results: HashMap::new(),
        args: HashMap::new(),
        values: BTreeSet::new(),
        changed: true,
        ids: HashMap::new(),
        table: Vec::new(),
        index: HashMap::new(),
        full: false,
        made: HashMap::new(),
    };
    for s in ir::Structure::base() {
        f.intern(s.shape, s.data);
    }
    while f.changed {
        f.changed = false;
        f.pass();
    }
    let edges = f.edges();
    if let Some(site) = cycle(&edges, sites) {
        let span = match sites.get(site as usize) {
            Some((None, span)) => *span,
            // A place in a library: the library is trusted (Rule 9.1),
            // so the program's `main` stands for it.
            _ => fallback,
        };
        out.push(Diagnostic::new(span, DiagKind::GrowingBehaviorValue));
        return false;
    }
    f.list();
    if f.full {
        out.push(Diagnostic::new(fallback, DiagKind::ImplementationLimit));
        return false;
    }
    let Some((handovers, chain)) = crate::handover::check(&mut f, sites, fallback, out) else {
        return false;
    };
    if !crate::spin::check(f.p, sites, fallback, out) {
        return false;
    }
    let data = f.table.iter().map(|s| s.data).max().unwrap_or(0);
    program.structures = f.table;
    program.behavior_data = data;
    program.handovers = handovers;
    program.chain = chain;
    true
}

impl Flow<'_> {
    fn pass(&mut self) {
        let p = self.p;
        for (i, func) in p.functions.iter().enumerate() {
            let owner = Owner::Function(i as u32);
            let r = self.expr(owner, &func.body);
            self.add_result(i as u32, r);
        }
        for (i, func) in p.bindings.iter().enumerate() {
            self.expr(Owner::Binding(i as u32), &func.body);
        }
        for (i, b) in p.behaviors.iter().enumerate() {
            let owner = Owner::Behavior(i as u32);
            for block in &b.blocks {
                for s in &block.stmts {
                    self.stmt(owner, s);
                }
                match &block.term {
                    ir::Term::If(e, _, _) | ir::Term::Become { target: e, .. } => {
                        self.expr(owner, e);
                    }
                    ir::Term::Match(head, arms) => {
                        let h = self.expr(owner, head);
                        for (pat, guard, _) in arms {
                            self.bind(owner, pat, &h);
                            if let Some(g) = guard {
                                self.expr(owner, g);
                            }
                        }
                    }
                    ir::Term::Wait {
                        outcomes, timeout, ..
                    } => {
                        for arm in outcomes {
                            if let Some(g) = &arm.guard {
                                self.expr(owner, g);
                            }
                        }
                        if let Some(t) = timeout {
                            self.expr(owner, &t.duration);
                            if let Some(g) = &t.guard {
                                self.expr(owner, g);
                            }
                        }
                    }
                    ir::Term::Goto(_)
                    | ir::Term::Finish
                    | ir::Term::Bootloader
                    | ir::Term::Reset => {}
                }
            }
        }
    }

    fn add(set: &mut Nodes, more: &Nodes) -> bool {
        let before = set.len();
        set.extend(more.iter().copied());
        set.len() != before
    }

    fn add_slot(&mut self, owner: Owner, slot: u32, nodes: &Nodes) {
        if nodes.is_empty() {
            return;
        }
        let set = self.slots.entry((owner, slot)).or_default();
        if Self::add(set, nodes) {
            self.changed = true;
        }
    }

    fn add_result(&mut self, func: u32, nodes: Nodes) {
        if nodes.is_empty() {
            return;
        }
        let set = self.results.entry(func).or_default();
        if Self::add(set, &nodes) {
            self.changed = true;
        }
    }

    fn stmt(&mut self, owner: Owner, s: &ir::Stmt) {
        match s {
            ir::Stmt::Let(i, e) | ir::Stmt::Assign(i, e) => {
                let v = self.expr(owner, e);
                self.add_slot(owner, *i, &v);
            }
            ir::Stmt::Claim(e)
            | ir::Stmt::End(e)
            | ir::Stmt::Tap(e)
            | ir::Stmt::Write(_, e)
            | ir::Stmt::Scoped(_, e)
            | ir::Stmt::ScopedAdd(_, e)
            | ir::Stmt::Eval(e) => {
                self.expr(owner, e);
            }
            ir::Stmt::Take => {}
        }
    }

    /// Binds the slots of `pat`, matched against a value that can hold
    /// `nodes` (field by field would be more precise; any part may hold
    /// any of them).
    fn bind(&mut self, owner: Owner, pat: &ir::Pattern, nodes: &Nodes) {
        match pat {
            ir::Pattern::Bind(i) => self.add_slot(owner, *i, nodes),
            ir::Pattern::Variant(_, _, ps) | ir::Pattern::Record(_, ps) | ir::Pattern::Or(ps) => {
                for q in ps {
                    self.bind(owner, q, nodes);
                }
            }
            ir::Pattern::Some(q) | ir::Pattern::SourceOfKey(q) => self.bind(owner, q, nodes),
            ir::Pattern::Wild
            | ir::Pattern::Value(..)
            | ir::Pattern::None
            | ir::Pattern::SourceKey(_) => {}
        }
    }

    /// Flows `args` into the parameters of a callee, and records them
    /// for a site.
    fn flow_args(
        &mut self,
        owner: Owner,
        callee: Owner,
        args: &[ir::Expr],
    ) -> Vec<(ir::TypeId, Nodes)> {
        let mut out = Vec::new();
        for (j, a) in args.iter().enumerate() {
            let v = self.expr(owner, a);
            self.add_slot(callee, j as u32, &v);
            out.push((a.ty, v));
        }
        out
    }

    pub(crate) fn expr(&mut self, owner: Owner, e: &ir::Expr) -> Nodes {
        use ir::ExprKind as K;
        match &e.kind {
            K::Const(v) => {
                self.note_functions(v);
                self.constant(v, e.ty)
            }
            K::Local(i) => self.slots.get(&(owner, *i)).cloned().unwrap_or_default(),
            K::Behavior { id, args, site } => {
                self.ids.insert(*site, *id);
                let got = self.flow_args(owner, Owner::Behavior(*id), args);
                let entry = self.args.entry(*site).or_default();
                if entry.len() < got.len() {
                    entry.resize(got.len(), (0, Nodes::new()));
                }
                let mut grew = false;
                for (slot, (ty, v)) in entry.iter_mut().zip(got) {
                    slot.0 = ty;
                    grew |= Self::add(&mut slot.1, &v);
                }
                if grew {
                    self.changed = true;
                }
                Nodes::from([Node::Site(*site)])
            }
            K::Coerce(ir::CoerceKind::BehaviorOf, x) => {
                self.expr(owner, x);
                Nodes::from([Node::Leaf(HOLD)])
            }
            K::Coerce(_, x) | K::Field(x, _) => self.expr(owner, x),
            K::Unary(_, x) => {
                self.expr(owner, x);
                Nodes::new()
            }
            K::Call { func, args } => {
                self.flow_args(owner, Owner::Function(*func), args);
                self.results.get(func).cloned().unwrap_or_default()
            }
            K::CallValue { callee, args } => {
                self.expr(owner, callee);
                // Any function used as a value, of the call's parameter
                // and result types, may be the callee.
                let tys: Vec<ir::TypeId> = args.iter().map(|a| a.ty).collect();
                let mut r = Nodes::new();
                let candidates: Vec<u32> = self.values.iter().copied().collect();
                for f in candidates {
                    let Some(func) = self.p.functions.get(f as usize) else {
                        continue;
                    };
                    if func.params as usize == args.len()
                        && func.local_types.get(..args.len()) == Some(&tys[..])
                        && func.result == e.ty
                    {
                        self.flow_args(owner, Owner::Function(f), args);
                        if let Some(x) = self.results.get(&f) {
                            r.extend(x.iter().copied());
                        }
                    }
                }
                r
            }
            K::Record(_, es) | K::Variant(_, _, es) | K::Set(es) => {
                let mut r = Nodes::new();
                for x in es {
                    r.extend(self.expr(owner, x));
                }
                r
            }
            K::If(c, t, o) => {
                self.expr(owner, c);
                let mut r = self.expr(owner, t);
                r.extend(self.expr(owner, o));
                r
            }
            K::Match(head, arms) => {
                let h = self.expr(owner, head);
                let mut r = Nodes::new();
                for arm in arms {
                    self.bind(owner, &arm.pattern, &h);
                    if let Some(g) = &arm.guard {
                        self.expr(owner, g);
                    }
                    r.extend(self.expr(owner, &arm.body));
                }
                r
            }
            K::Block(stmts, tail) => {
                for s in stmts {
                    self.stmt(owner, s);
                }
                match tail {
                    Some(t) => self.expr(owner, t),
                    None => Nodes::new(),
                }
            }
            K::While(c, b) => {
                self.expr(owner, c);
                self.expr(owner, b);
                Nodes::new()
            }
            K::For {
                start, end, body, ..
            } => {
                self.expr(owner, start);
                self.expr(owner, end);
                self.expr(owner, body);
                Nodes::new()
            }
            K::ForIn { set, body, .. } => {
                self.expr(owner, set);
                self.expr(owner, body);
                Nodes::new()
            }
            K::Intent { key, add, suppress } => {
                self.expr(owner, key);
                self.expr(owner, add);
                self.expr(owner, suppress);
                Nodes::new()
            }
            K::Binary(_, l, r) => {
                self.expr(owner, l);
                self.expr(owner, r);
                Nodes::new()
            }
            K::Return(x) => {
                let v = self.expr(owner, x);
                if let Owner::Function(f) = owner {
                    self.add_result(f, v);
                }
                Nodes::new()
            }
            K::State(_) | K::BaseValue(_) | K::Host(_) | K::SelfSource => Nodes::new(),
        }
    }

    /// Notes the functions `v` holds as used as values.
    fn note_functions(&mut self, v: &ir::Value) {
        match v {
            ir::Value::Function(f) => {
                if self.values.insert(*f) {
                    self.changed = true;
                }
            }
            ir::Value::Record(_, vs) | ir::Value::Variant(_, _, vs) | ir::Value::Set(vs) => {
                for x in vs {
                    self.note_functions(x);
                }
            }
            ir::Value::Option(Some(x)) => self.note_functions(x),
            ir::Value::Behavior(ir::BehaviorValue::Decl { args, .. }) => {
                for x in args {
                    self.note_functions(x);
                }
            }
            _ => {}
        }
    }

    /// A constant of type `t`: a leaf for each behavior in it, whose
    /// nested behaviors' arguments flow into their declarations'
    /// parameters.
    fn constant(&mut self, v: &ir::Value, t: ir::TypeId) -> Nodes {
        let mut out = Nodes::new();
        if has_behavior(self.p, t) {
            self.leaves(v, t, &mut out);
        }
        out
    }

    /// The behaviors of `v`, of type `t`, outside other behaviors.
    fn leaves(&mut self, v: &ir::Value, t: ir::TypeId, out: &mut Nodes) {
        let p = self.p;
        match (v, p.types.get(t)) {
            (ir::Value::Behavior(b), _) => {
                if let Some(s) = self.value_structure(b) {
                    out.insert(Node::Leaf(s));
                }
            }
            (ir::Value::Option(Some(x)), ir::Type::Option(inner)) => self.leaves(x, *inner, out),
            (ir::Value::Record(_, vs), ir::Type::Record { fields, .. }) => {
                for (x, f) in vs.iter().zip(fields) {
                    self.leaves(x, *f, out);
                }
            }
            (ir::Value::Variant(_, i, vs), ir::Type::Enum { variants, .. }) => {
                if let Some(fields) = variants.get(*i as usize) {
                    for (x, f) in vs.iter().zip(fields) {
                        self.leaves(x, *f, out);
                    }
                }
            }
            _ => {}
        }
    }

    /// The structure of a constant behavior value, listed with the
    /// structures nested in it.
    pub(crate) fn value_structure(&mut self, b: &ir::BehaviorValue) -> Option<u32> {
        let p = self.p;
        Some(match b {
            ir::BehaviorValue::Hold(_) => HOLD,
            ir::BehaviorValue::Bootloader => 1,
            ir::BehaviorValue::Reset => 2,
            ir::BehaviorValue::Decl { id, args } => {
                let params = &p.behaviors.get(*id as usize)?.local_types;
                let mut children = Vec::new();
                let mut data = 0u32;
                for (j, (a, pt)) in args.iter().zip(params).enumerate() {
                    let nodes = self.constant(a, *pt);
                    self.add_slot(Owner::Behavior(*id), j as u32, &nodes);
                    self.children(a, *pt, &mut children)?;
                    data = data.saturating_add(data_words(p, *pt));
                }
                for &c in &children {
                    data = data.saturating_add(self.data_of(c));
                }
                self.intern(ir::Shape::Decl { id: *id, children }, data)?
            }
        })
    }

    /// Appends the structure at each behavior position of `v`, of type
    /// `t`: `NONE` where it has none.
    fn children(&mut self, v: &ir::Value, t: ir::TypeId, out: &mut Vec<u32>) -> Option<()> {
        let p = self.p;
        match (v, p.types.get(t)) {
            (ir::Value::Behavior(b), _) => {
                let s = self.value_structure(b)?;
                out.push(s);
            }
            (ir::Value::Option(Some(x)), ir::Type::Option(inner)) => {
                self.children(x, *inner, out)?;
            }
            (ir::Value::Option(None), ir::Type::Option(inner)) => {
                out.extend(std::iter::repeat_n(NONE, positions(p, *inner) as usize));
            }
            (ir::Value::Record(_, vs), ir::Type::Record { fields, .. }) => {
                for (x, f) in vs.iter().zip(fields) {
                    self.children(x, *f, out)?;
                }
            }
            (ir::Value::Variant(_, i, vs), ir::Type::Enum { variants, .. }) => {
                let fields = variants.get(*i as usize)?;
                let before = out.len();
                for (x, f) in vs.iter().zip(fields) {
                    self.children(x, *f, out)?;
                }
                let n = positions(p, t) as usize - (out.len() - before);
                out.extend(std::iter::repeat_n(NONE, n));
            }
            _ => {}
        }
        Some(())
    }

    /// The data words of structure `s`; none for an absent one.
    fn data_of(&self, s: u32) -> u32 {
        self.table.get(s as usize).map_or(0, |x| x.data)
    }

    /// The number of `shape`, listing it if it is new; `None` once
    /// `MAX_LISTED` are listed.
    fn intern(&mut self, shape: ir::Shape, data: u32) -> Option<u32> {
        if let Some(&s) = self.index.get(&shape) {
            return Some(s);
        }
        if self.table.len() >= MAX_LISTED as usize {
            self.full = true;
            return None;
        }
        let s = self.table.len() as u32;
        self.index.insert(shape.clone(), s);
        self.table.push(ir::Structure { shape, data });
        Some(s)
    }

    /// X → S for every site S whose arguments can hold a value made at
    /// site X.
    fn edges(&self) -> HashMap<u32, BTreeSet<u32>> {
        let mut edges: HashMap<u32, BTreeSet<u32>> = HashMap::new();
        for (site, args) in &self.args {
            for (_, nodes) in args {
                for n in nodes {
                    if let Node::Site(x) = n {
                        edges.entry(*x).or_default().insert(*site);
                    }
                }
            }
        }
        edges
    }

    /// Lists the structures every site can make. The graph has no
    /// cycle here, so each site's arguments are listed before it.
    fn list(&mut self) {
        let mut memo: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut sites: Vec<u32> = self.args.keys().copied().collect();
        sites.sort_unstable();
        for s in sites {
            self.site_structures(s, &mut memo);
        }
        self.made = memo;
    }

    /// The structures site `s` can make: every combination of what its
    /// arguments' behavior positions can hold.
    fn site_structures(&mut self, s: u32, memo: &mut HashMap<u32, Vec<u32>>) -> Vec<u32> {
        if let Some(v) = memo.get(&s) {
            return v.clone();
        }
        // Breaks a cycle that `check` already reported, so this ends.
        memo.insert(s, Vec::new());
        let p = self.p;
        let Some(&id) = self.ids.get(&s) else {
            return Vec::new();
        };
        let Some(params) = p.behaviors.get(id as usize).map(|b| &b.local_types) else {
            return Vec::new();
        };
        let args = self.args.get(&s).cloned().unwrap_or_default();
        // Each combination so far: its children and its data.
        let mut combos: Vec<(Vec<u32>, u32)> = vec![(Vec::new(), 0)];
        for ((_, nodes), pt) in args.iter().zip(params) {
            let mut options = BTreeSet::new();
            for n in nodes {
                match n {
                    Node::Site(x) => options.extend(self.site_structures(*x, memo)),
                    Node::Leaf(l) => {
                        options.insert(*l);
                    }
                }
            }
            let options: Vec<u32> = options.into_iter().collect();
            let seqs = sequences(p, *pt, &options);
            let skeleton = data_words(p, *pt);
            let mut next = Vec::new();
            'all: for (children, data) in &combos {
                for seq in &seqs {
                    if next.len() > MAX_LISTED as usize {
                        self.full = true;
                        break 'all;
                    }
                    let mut c = children.clone();
                    c.extend(seq);
                    let d = seq.iter().fold(data.saturating_add(skeleton), |d, x| {
                        d.saturating_add(self.data_of(*x))
                    });
                    next.push((c, d));
                }
            }
            combos = next;
        }
        let mut made = Vec::new();
        for (children, data) in combos {
            match self.intern(ir::Shape::Decl { id, children }, data) {
                Some(x) => made.push(x),
                None => break,
            }
        }
        memo.insert(s, made.clone());
        made
    }
}

/// The structure of an output item held as a behavior (Rule 3.7).
pub(crate) const HOLD: u32 = 0;

/// Every sequence of structures the behavior positions of a value of
/// `t` can hold, each position holding one of `options`; at most
/// `MAX_LISTED` and one of them.
fn sequences(p: &ir::Program, t: ir::TypeId, options: &[u32]) -> Vec<Vec<u32>> {
    let product = |parts: &[ir::TypeId]| -> Vec<Vec<u32>> {
        let mut all = vec![Vec::new()];
        for f in parts {
            let seqs = sequences(p, *f, options);
            let mut next = Vec::new();
            for a in &all {
                for s in &seqs {
                    if next.len() > MAX_LISTED as usize {
                        return next;
                    }
                    let mut x = a.clone();
                    x.extend(s);
                    next.push(x);
                }
            }
            all = next;
        }
        all
    };
    match p.types.get(t) {
        ir::Type::Behavior => options.iter().map(|&s| vec![s]).collect(),
        ir::Type::Option(x) => {
            let mut all = vec![vec![NONE; positions(p, *x) as usize]];
            all.extend(sequences(p, *x, options));
            all
        }
        ir::Type::Record { fields, .. } => product(fields),
        ir::Type::Enum { variants, .. } => {
            let n = positions(p, t) as usize;
            let mut all = Vec::new();
            for v in variants {
                for mut s in product(v) {
                    s.resize(n, NONE);
                    all.push(s);
                }
            }
            all
        }
        _ => vec![Vec::new()],
    }
}

/// How many behaviors a value of `t` holds at once, at most.
pub(crate) fn positions(p: &ir::Program, t: ir::TypeId) -> u32 {
    match p.types.get(t) {
        ir::Type::Behavior => 1,
        ir::Type::Option(x) => positions(p, *x),
        ir::Type::Record { fields, .. } => fields.iter().map(|f| positions(p, *f)).sum(),
        ir::Type::Enum { variants, .. } => variants
            .iter()
            .map(|v| v.iter().map(|f| positions(p, *f)).sum::<u32>())
            .max()
            .unwrap_or(0),
        _ => 0,
    }
}

/// Whether a value of `t` can hold a behavior.
fn has_behavior(p: &ir::Program, t: ir::TypeId) -> bool {
    match p.types.get(t) {
        ir::Type::Behavior => true,
        ir::Type::Option(x) | ir::Type::Set(x) => has_behavior(p, *x),
        ir::Type::Record { fields, .. } => fields.iter().any(|f| has_behavior(p, *f)),
        ir::Type::Enum { variants, .. } => variants.iter().flatten().any(|f| has_behavior(p, *f)),
        _ => false,
    }
}

/// The words of a value of `t`, counting a behavior in it as none: the
/// data a behavior value holds besides the behaviors in it.
fn data_words(p: &ir::Program, t: ir::TypeId) -> u32 {
    match p.types.get(t) {
        ir::Type::Behavior => 0,
        ir::Type::Option(x) => 1 + data_words(p, *x),
        ir::Type::Record { fields, .. } => fields.iter().map(|f| data_words(p, *f)).sum(),
        ir::Type::Enum { variants, .. } => {
            1 + variants
                .iter()
                .map(|v| v.iter().map(|f| data_words(p, *f)).sum::<u32>())
                .max()
                .unwrap_or(0)
        }
        _ => p.words(t),
    }
}

/// A site on a cycle of `edges`, the first in the entry module's source
/// if there is one there; `None` if there is no cycle.
fn cycle(edges: &HashMap<u32, BTreeSet<u32>>, sites: &[(Option<UnitId>, Span)]) -> Option<u32> {
    // Tarjan's strongly connected components: a component of more than
    // one site, or a site with an edge to itself, is a cycle.
    struct T<'e> {
        edges: &'e HashMap<u32, BTreeSet<u32>>,
        index: HashMap<u32, u32>,
        low: HashMap<u32, u32>,
        stack: Vec<u32>,
        on: BTreeSet<u32>,
        next: u32,
        cyclic: Vec<u32>,
    }
    impl T<'_> {
        fn visit(&mut self, v: u32) {
            self.index.insert(v, self.next);
            self.low.insert(v, self.next);
            self.next += 1;
            self.stack.push(v);
            self.on.insert(v);
            let succ: Vec<u32> = self
                .edges
                .get(&v)
                .map(|s| s.iter().copied().collect())
                .unwrap_or_default();
            for w in succ {
                if !self.index.contains_key(&w) {
                    self.visit(w);
                    let lw = self.low[&w];
                    let lv = self.low[&v];
                    self.low.insert(v, lv.min(lw));
                } else if self.on.contains(&w) {
                    let iw = self.index[&w];
                    let lv = self.low[&v];
                    self.low.insert(v, lv.min(iw));
                }
            }
            if self.low[&v] == self.index[&v] {
                let mut comp = Vec::new();
                while let Some(w) = self.stack.pop() {
                    self.on.remove(&w);
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                let self_loop = self.edges.get(&v).is_some_and(|s| s.contains(&v));
                if comp.len() > 1 || self_loop {
                    self.cyclic.extend(comp);
                }
            }
        }
    }
    let mut t = T {
        edges,
        index: HashMap::new(),
        low: HashMap::new(),
        stack: Vec::new(),
        on: BTreeSet::new(),
        next: 0,
        cyclic: Vec::new(),
    };
    let mut nodes: Vec<u32> = edges.keys().copied().collect();
    nodes.sort_unstable();
    for v in nodes {
        if !t.index.contains_key(&v) {
            t.visit(v);
        }
    }
    t.cyclic
        .into_iter()
        .min_by_key(|s| match sites.get(*s as usize) {
            Some((None, span)) => (0, span.start),
            Some((Some(_), span)) => (1, span.start),
            None => (2, 0),
        })
}
