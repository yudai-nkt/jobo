//! Behavior values are finite (Rule 7.10). The places that make
//! behavior values form a graph, with an edge from X to S where a value
//! made at X can end up inside a value made at S. A cycle means values
//! that can grow without bound, and is an error; without one, the graph
//! bounds the data a behavior value holds (milestone 4 design, §5.1).
//!
//! A behavior value's data does not include which behavior each of its
//! nested parts is: the value's structure number names the whole tree
//! (plan 2c), so `1 + behavior_data` words hold any value.
//!
//! The analysis runs on the lowered program, where every construction
//! is explicit and numbered program-wide. Values flow through slots,
//! function results, records and patterns, per declaration and whatever
//! branch is taken, until nothing changes.

use std::collections::{BTreeSet, HashMap};

use jobo_ir as ir;
use jobo_syntax::Span;

use crate::diag::{DiagKind, Diagnostic};
use crate::units::UnitId;

/// What a slot or expression can hold, as far as behavior values go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Node {
    /// A value made at a construction site.
    Site(u32),
    /// A value with no parts that flow (an output item used as a
    /// behavior, `bootloader`, `reset`, a constant), by its data words.
    Leaf(u32),
}

/// Whose slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Owner {
    Function(u32),
    Behavior(u32),
    Binding(u32),
}

type Nodes = BTreeSet<Node>;

struct Flow<'p> {
    p: &'p ir::Program,
    slots: HashMap<(Owner, u32), Nodes>,
    results: HashMap<u32, Nodes>,
    /// For each site, what each argument can hold, and its type.
    args: HashMap<u32, Vec<(ir::TypeId, Nodes)>>,
    /// The functions used as values: what a call through a value of
    /// function type can call (Rule 7.13).
    values: BTreeSet<u32>,
    changed: bool,
}

/// Reports a place whose values can grow, and otherwise sets
/// `behavior_data`. Whether the program is free of such places.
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
    };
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
    let data = f.data();
    program.behavior_data = data;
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

    fn expr(&mut self, owner: Owner, e: &ir::Expr) -> Nodes {
        use ir::ExprKind as K;
        match &e.kind {
            K::Const(v) => {
                self.note_functions(v);
                self.constant(v, e.ty)
            }
            K::Local(i) => self.slots.get(&(owner, *i)).cloned().unwrap_or_default(),
            K::Behavior { id, args, site } => {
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
                Nodes::from([Node::Leaf(self.p.words(x.ty))])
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

    /// A constant of type `t`: a leaf, whose nested behaviors flow into
    /// their declarations' parameters.
    fn constant(&mut self, v: &ir::Value, t: ir::TypeId) -> Nodes {
        if !has_behavior(self.p, t) {
            return Nodes::new();
        }
        match self.constant_data(v, t) {
            Some(w) => Nodes::from([Node::Leaf(w)]),
            None => Nodes::new(),
        }
    }

    /// The data words of constant `v` of type `t`, flowing the
    /// arguments of the behaviors in it into their parameters.
    fn constant_data(&mut self, v: &ir::Value, t: ir::TypeId) -> Option<u32> {
        let p = self.p;
        Some(match (v, p.types.get(t)) {
            (ir::Value::Behavior(b), _) => match b {
                ir::BehaviorValue::Hold(_) => {
                    let output = p.types.list().iter().position(|x| *x == ir::Type::Output);
                    output.map_or(2, |o| p.words(o as u32))
                }
                ir::BehaviorValue::Bootloader | ir::BehaviorValue::Reset => 0,
                ir::BehaviorValue::Decl { id, args } => {
                    let params = p.behaviors.get(*id as usize)?.local_types.clone();
                    let mut w = 0;
                    for (j, (a, pt)) in args.iter().zip(params).enumerate() {
                        w += self.constant_data(a, pt)?;
                        let nodes = self.constant(a, pt);
                        self.add_slot(Owner::Behavior(*id), j as u32, &nodes);
                    }
                    w
                }
            },
            (ir::Value::Option(Some(x)), ir::Type::Option(inner)) => {
                self.constant_data(x, *inner)?
            }
            (ir::Value::Record(_, vs), ir::Type::Record { fields, .. }) => {
                let fields = fields.clone();
                let mut w = 0;
                for (x, f) in vs.iter().zip(fields) {
                    w += self.constant_data(x, f)?;
                }
                w
            }
            (ir::Value::Variant(_, i, vs), ir::Type::Enum { variants, .. }) => {
                let fields = variants.get(*i as usize)?.clone();
                let mut w = 0;
                for (x, f) in vs.iter().zip(fields) {
                    w += self.constant_data(x, f)?;
                }
                w
            }
            _ => data_words(p, t),
        })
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

    /// The most data words a behavior value holds: over every site, its
    /// arguments' data and the largest data of what each argument holds,
    /// and every leaf. The graph has no cycle here.
    fn data(&self) -> u32 {
        let mut memo: HashMap<u32, u32> = HashMap::new();
        let mut most = 0;
        let mut sites: Vec<u32> = self.args.keys().copied().collect();
        sites.sort_unstable();
        for s in sites {
            most = most.max(self.site_data(s, &mut memo));
        }
        for nodes in self.slots.values().chain(self.results.values()) {
            for n in nodes {
                if let Node::Leaf(w) = n {
                    most = most.max(*w);
                }
            }
        }
        most
    }

    fn site_data(&self, s: u32, memo: &mut HashMap<u32, u32>) -> u32 {
        if let Some(&w) = memo.get(&s) {
            return w;
        }
        // Breaks a cycle that `check` already reported, so this ends.
        memo.insert(s, 0);
        let mut w = 0;
        for (ty, nodes) in self.args.get(&s).map(|a| &a[..]).unwrap_or(&[]) {
            // An argument with several behavior parts (a record of two)
            // holds one of `nodes` in each part, all at once.
            w += data_words(self.p, *ty);
            let inner = nodes
                .iter()
                .map(|n| match n {
                    Node::Site(x) => self.site_data(*x, memo),
                    Node::Leaf(d) => *d,
                })
                .max()
                .unwrap_or(0);
            w += positions(self.p, *ty) * inner;
        }
        memo.insert(s, w);
        w
    }
}

/// How many behaviors a value of `t` holds at once, at most.
fn positions(p: &ir::Program, t: ir::TypeId) -> u32 {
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
