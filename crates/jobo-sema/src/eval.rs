//! Compile-time evaluation (Rules 7.8–7.10, 3.12). One evaluator serves
//! every compile-time context: constants' right-hand sides, arguments of
//! compile-time parameters, divisors, and the expressions that are
//! compile-time evaluable without depending on a parameter. It reports
//! saturation (a warning, at the context), division by zero, key intents
//! that contradict themselves, and cycles among constants.
//!
//! Run-time evaluation is not this module's: plan 5's interpreter works
//! on the IR.

use std::collections::{HashMap, HashSet};

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use crate::builtins::{Constant, Limit, Vocab};
use crate::diag::{CompileTimeSite, DiagKind, Diagnostic};
use crate::effects::{Effects, Lists, arguments};
use crate::graph;
use crate::names::{DeclId, Entity, KeysetId, LocalId, ModuleTable, Origin, TypeId, mirror_origin};
use crate::program::Program;
use crate::test_blocks::{self, Hidden};
use crate::units::{UnitId, Units};
use crate::walk::{self, Node};

/// `Duration.MAX`, in microseconds (Rule 7.9).
const DURATION_MAX: u64 = (1 << 63) - 1;
/// Steps one context may take: a `for` loop over a large range gives up
/// rather than run for long. A context that gives up is not reported.
const FUEL: u32 = 1_000_000;
/// Steps the whole module may take, over every context.
const TOTAL_FUEL: u64 = 10_000_000;
/// Calls one context may nest.
const DEPTH: u32 = 64;
/// Expressions one evaluation may nest, across the calls it makes: the
/// evaluator recurses, and this bounds its stack.
const FRAMES: u32 = 300;

/// A value computed at compile time.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Value {
    Int(i32),
    Duration(u64),
    Bool(bool),
    Unit,
    HostKey(u16),
    Modifier(u8),
    Consumer(u8),
    HostLed(u8),
    /// A key intent: its key, and its add and suppress sets, one bit per
    /// modifier.
    KeyIntent {
        key: Option<u16>,
        add: u8,
        suppress: u8,
    },
    /// An output item: a key intent or a consumer control in it.
    Output(Box<Value>),
    Variant(TypeId, u32, Vec<Value>),
    Record(TypeId, Vec<Value>),
    /// Elements in order, each once.
    Set(Vec<Value>),
    Option(Option<Box<Value>>),
    Key(KeysetId, u32),
    /// An input source: `Key(k)`.
    SourceKey(KeysetId, u32),
    /// An input source: a direction of an encoder.
    SourceStep(KeysetId, u32, bool),
    /// A behavior; only its structure is known (Rule 7.10).
    Behavior,
    /// A function value (Rule 7.13).
    Function(FnRef),
}

/// A declared function, program-wide: its module (`None` for the entry
/// module) and its item there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct FnId {
    pub unit: Option<UnitId>,
    pub item: u32,
}

/// The function a function value is, program-wide: a declared function,
/// or an anonymous function by its module and its span's start. The same
/// value means the same function in every module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum FnRef {
    Decl(FnId),
    Anon { unit: Option<UnitId>, start: u32 },
}

/// Why evaluation stopped.
enum Stop {
    /// Not compile-time evaluable, or given up.
    NotConstant,
    /// `return v`.
    Return(Value),
}

type Eval = Result<Value, Stop>;

/// A key intent that contradicts itself (Rule 3.12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    Conflict,
    TwoKeys,
}

/// How an expression depends on what is not known at compile time.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Dep {
    Const,
    /// On these parameters of the declaration, by position.
    Params(Vec<u32>),
    RunTime,
}

impl Dep {
    fn join(self, other: Dep) -> Dep {
        match (self, other) {
            (Dep::RunTime, _) | (_, Dep::RunTime) => Dep::RunTime,
            (Dep::Const, d) | (d, Dep::Const) => d,
            (Dep::Params(mut a), Dep::Params(b)) => {
                for p in b {
                    if !a.contains(&p) {
                        a.push(p);
                    }
                }
                Dep::Params(a)
            }
        }
    }
}

/// A module the evaluator can be in: the module being checked, or a
/// unit it imports, whose functions a call may enter.
struct Context<'p> {
    p: Program<'p>,
    unit: Option<UnitId>,
    lists: &'p HashMap<u32, Effects>,
    anon_fx: &'p HashMap<u32, Effects>,
    anons: HashMap<u32, &'p Expr>,
    /// Its constants' values; `None` for the module being checked, whose
    /// values are the pass's own.
    consts: Option<&'p HashMap<u32, Value>>,
}

/// Each anonymous function of `p`, by its span's start.
fn anonymous_functions<'p>(p: &Program<'p>) -> HashMap<u32, &'p Expr> {
    let module: &'p Module = p.module;
    let mut anons = HashMap::new();
    for (i, item) in module.items.iter().enumerate() {
        if p.gate.declaration[i] || p.gate.body[i] {
            continue;
        }
        if let TopItem::Decl(d) = item {
            walk::decl(d, &mut |n| {
                if let Node::Expr(e) = n
                    && matches!(e.kind, ExprKind::AnonFn { .. })
                {
                    anons.insert(e.span.start, e);
                }
            });
        }
    }
    anons
}

struct Pass<'p> {
    p: &'p Program<'p>,
    /// The unit being checked; `None` for the entry module.
    here: Option<UnitId>,
    /// The modules the evaluator can be in: this one first, then each
    /// unit.
    contexts: Vec<Context<'p>>,
    /// The modules this one imports, checked: an imported constant's
    /// value is the one its own module found.
    units: &'p Units,
    /// The effect lists of the module's functions and behaviors.
    lists: &'p HashMap<u32, Effects>,
    /// Each anonymous function of the module, by its span's start.
    anons: HashMap<u32, &'p Expr>,
    consts: HashMap<u32, Value>,
    /// Per function or behavior, which parameters are compile-time:
    /// marked, or required as divisors or as arguments of compile-time
    /// parameters.
    ct: HashMap<u32, Vec<bool>>,
    out: Vec<Diagnostic>,
    reported: HashSet<(Span, u8)>,
    /// Steps left for the whole module.
    fuel: std::cell::Cell<u64>,
    /// Calls of pure functions evaluated, by function and arguments:
    /// the value (none if not compile-time), and what evaluating found.
    calls: std::cell::RefCell<HashMap<(FnId, Vec<Value>), Memo>>,
    /// The instantiations checked, by function and compile-time
    /// arguments.
    instantiated: HashSet<(u32, Vec<(LocalId, Value)>)>,
    /// The declaration being checked is a test block's assertion: it
    /// holds no compile-time context, so what evaluating it finds, a
    /// saturation or a key intent problem, is not reported (Rule 7.10).
    in_test: bool,
}

/// A call evaluated once: its value, whether it saturated, and the key
/// intent problems it found.
#[derive(Clone)]
struct Memo {
    value: Option<Value>,
    saturated: bool,
    problems: Vec<Problem>,
}

/// Evaluates every compile-time context; gives the value of each
/// constant evaluated, by item.
pub(crate) fn check<'p>(
    p: &'p Program<'p>,
    lists: &'p Lists,
    units: &'p Units,
    here: Option<UnitId>,
    out: &mut Vec<Diagnostic>,
) -> HashMap<u32, Value> {
    let refs = graph::references(p);
    let anons = anonymous_functions(p);
    let mut contexts = vec![Context {
        p: *p,
        unit: here,
        lists: &lists.decls,
        anon_fx: &lists.anon,
        anons: anons.clone(),
        consts: None,
    }];
    for (i, unit) in units.list.iter().enumerate() {
        let view = unit.checked.view(&unit.module.tree);
        contexts.push(Context {
            p: view,
            unit: Some(UnitId(i as u32)),
            lists: &unit.lists.decls,
            anon_fx: &unit.lists.anon,
            anons: anonymous_functions(&view),
            consts: Some(&unit.consts),
        });
    }
    let mut pass = Pass {
        p,
        here,
        contexts,
        units,
        lists: &lists.decls,
        anons,
        consts: HashMap::new(),
        ct: HashMap::new(),
        out: Vec::new(),
        reported: HashSet::new(),
        fuel: std::cell::Cell::new(TOTAL_FUEL),
        calls: std::cell::RefCell::new(HashMap::new()),
        instantiated: HashSet::new(),
        in_test: false,
    };
    // Constants that depend on themselves (Rule 7.10), directly or
    // through the functions they call.
    let is_fn = |i: u32| matches!(&p.module.items[i as usize], TopItem::Decl(d) if matches!(d.kind, DeclKind::Fn { .. }));
    let edges: Vec<Vec<u32>> = refs
        .iter()
        .enumerate()
        .map(|(i, targets)| {
            if !is_const(p, i as u32) && !is_fn(i as u32) {
                return Vec::new();
            }
            targets
                .iter()
                .copied()
                .filter(|&t| is_const(p, t) || is_fn(t))
                .collect()
        })
        .collect();
    let cyclic = graph::on_cycles(&edges);
    for i in graph::post_order(&refs) {
        let Some(d) = p.checked(i as usize) else {
            continue;
        };
        match &d.kind {
            DeclKind::Const { name, value, .. } => {
                if cyclic[i as usize] {
                    pass.report(name.span, DiagKind::ConstantCycle);
                } else {
                    pass.constant(i, value, CompileTimeSite::Constant);
                }
            }
            // Shared state holds finite data only (Rule 7.18); its initial
            // value is a compile-time value (Rule 3.6).
            DeclKind::State { name, value, .. } => {
                let compile_time = match p.decl_ty(DeclId(i)) {
                    Some(crate::infer::DeclTy::Value(t)) => p.holds_behavior(*t),
                    _ => false,
                };
                if compile_time {
                    pass.report(name.span, DiagKind::CompileTimeState);
                } else {
                    pass.constant(i, value, CompileTimeSite::InitialValue);
                }
            }
            DeclKind::Fn { params, .. } | DeclKind::Behavior { params, .. } => {
                let marked = params.iter().map(|q| q.is_const).collect();
                pass.ct.insert(i, marked);
                // A function without parameters is evaluated once, after
                // what it calls: its calls are then looked up, and do not
                // nest the evaluator.
                if params.is_empty()
                    && matches!(d.kind, DeclKind::Fn { .. })
                    && !cyclic[i as usize]
                    && test_blocks::hidden(d).is_none()
                {
                    let none = HashMap::new();
                    let mut m = pass.machine(HashMap::new(), &none);
                    let f = FnId {
                        unit: here,
                        item: i,
                    };
                    let _ = m.call_fn(f, Vec::new(), d.span);
                }
            }
            _ => {}
        }
        pass.in_test = test_blocks::hidden(d) == Some(Hidden::Assertion);
        pass.body(i, d);
        pass.in_test = false;
    }
    out.append(&mut pass.out);
    pass.consts
}

fn is_const(p: &Program, i: u32) -> bool {
    matches!(&p.module.items[i as usize], TopItem::Decl(d) if matches!(d.kind, DeclKind::Const { .. }))
}

/// The locals of one declaration that Rule 7.10 lets a compile-time
/// evaluable expression refer to.
struct Scope<'e> {
    /// The parameters of a function or behavior, by position.
    params: HashMap<LocalId, u32>,
    /// The locals declared with `let`, by their initializers. A `var`, a
    /// `for` variable and a pattern binding are not among them.
    lets: HashMap<LocalId, &'e Expr>,
}

fn scope_of<'e>(p: &Program, d: &'e Decl) -> Scope<'e> {
    let params = params_of(d)
        .iter()
        .enumerate()
        .filter_map(|(i, q)| Some((p.local(&q.name)?, i as u32)))
        .collect();
    let mut lets = HashMap::new();
    walk::decl(d, &mut |n| {
        if let Node::Stmt(Stmt::Let {
            mutable: false,
            name,
            value,
            ..
        }) = n
            && let Some(l) = p.local(name)
        {
            lets.insert(l, value);
        }
    });
    Scope { params, lets }
}

impl<'p> Pass<'p> {
    fn report(&mut self, span: Span, kind: DiagKind) {
        let tag = DiagKind::code(&kind) as u8;
        if self.reported.insert((span, tag)) {
            self.out.push(Diagnostic::new(span, kind));
        }
    }

    /// Reports what evaluating the context at `span` found.
    fn findings(&mut self, span: Span, found: Found) {
        // An assertion is evaluated when its test runs (Rule 7.10):
        // nothing found evaluating it now is a finding.
        if self.in_test {
            return;
        }
        if found.saturated {
            self.report(span, DiagKind::ConstantSaturation);
        }
        for (at, problem) in found.problems {
            // Formed in a function the context calls: at the context.
            let at = if span.start <= at.start && at.end <= span.end {
                at
            } else {
                span
            };
            let kind = match problem {
                Problem::Conflict => DiagKind::IntentConflict,
                Problem::TwoKeys => DiagKind::TwoKeys,
            };
            self.report(at, kind);
        }
    }

    /// An evaluator, with `env` giving locals' values and `lets` the
    /// initializers of the `let`s it may read.
    fn machine<'a>(
        &'a self,
        env: HashMap<LocalId, Value>,
        lets: &'a HashMap<LocalId, &'a Expr>,
    ) -> Machine<'a, 'p> {
        Machine {
            pass: self,
            here: 0,
            boundary: None,
            env,
            lets,
            fuel: FUEL,
            depth: 0,
            frames: 0,
            found: Found::default(),
        }
    }

    /// Evaluates `e`, with `env` giving locals' values and `lets` the
    /// initializers of the `let`s it may read.
    fn evaluate(
        &self,
        e: &Expr,
        env: HashMap<LocalId, Value>,
        lets: &HashMap<LocalId, &Expr>,
    ) -> (Option<Value>, Found) {
        let mut m = self.machine(env, lets);
        let v = m.expr(e).ok();
        (v, m.found)
    }

    /// What in a constant's right-hand side is known only at run time:
    /// host state, an effectful call, a wait (Rule 7.10).
    fn run_time(&self, value: &Expr) -> bool {
        let p = self.p;
        let mut found = false;
        walk::expr(value, &mut |n| {
            let Node::Expr(e) = n else { return };
            found |= match &e.kind {
                ExprKind::Field { expr, .. } => {
                    matches!(p.entity(expr.span), Entity::Vocab(Vocab::Host))
                }
                ExprKind::Call { callee, .. } => match p.entity(callee.span) {
                    Entity::Fn(d) => !self
                        .lists
                        .get(&d.0)
                        .is_some_and(|l| l.kinds == 0 && l.params.is_empty()),
                    // A call through a value: compile-time when the value
                    // is known and its function is pure (Rule 7.13).
                    _ if matches!(p.ty_at(callee.span), Some(crate::types::Ty::Fn(..))) => {
                        match self.evaluate(callee, HashMap::new(), &HashMap::new()) {
                            (Some(Value::Function(f)), _) => !self.is_pure(f),
                            _ => true,
                        }
                    }
                    _ => false,
                },
                ExprKind::Wait { .. } | ExprKind::SelfValue => true,
                // Shared state changes at run time (Rule 3.6); this also
                // covers the argument of `base_value`.
                ExprKind::Name(_) => {
                    matches!(p.entity(e.span), Entity::Indicator(..) | Entity::State(_))
                }
                _ => false,
            };
        });
        found
    }

    /// The context of module `unit`, by index.
    fn context(&self, unit: Option<UnitId>) -> Option<usize> {
        if unit == self.here {
            return Some(0);
        }
        let u = unit?;
        (self.contexts.len() > u.0 as usize + 1).then_some(u.0 as usize + 1)
    }

    /// `v`, a value of context `from`, in context `to`'s numbers.
    fn cross(&self, from: usize, to: usize, v: &Value) -> Option<Value> {
        if from == to {
            return Some(v.clone());
        }
        let (a, b) = (&self.contexts[from], &self.contexts[to]);
        translate(self.units, (a.unit, a.p.table), (b.unit, b.p.table), v)
    }

    /// The value of imported constant `i` of `table.imported[m]` of
    /// context `at`, as its own module computed it, in that context's
    /// numbers; `None` if its module has an error in it (Rule 9.1) or
    /// the value cannot cross.
    fn imported_const(&self, at: usize, m: u32, i: u32) -> Option<Value> {
        let u = self.units.of(self.contexts[at].p.table, m)?;
        let unit = &self.units.list[u.0 as usize];
        if unit.has_error_in(unit.module.decl(i)?.span) {
            return None;
        }
        let from = self.context(Some(u))?;
        self.cross(from, at, unit.consts.get(&i)?)
    }

    /// Whether a call of `f` performs nothing, so that it can be
    /// evaluated at compile time.
    fn is_pure(&self, f: FnRef) -> bool {
        let fx = match f {
            FnRef::Decl(id) => self
                .context(id.unit)
                .and_then(|c| self.contexts[c].lists.get(&id.item)),
            FnRef::Anon { unit, start } => self
                .context(unit)
                .and_then(|c| self.contexts[c].anon_fx.get(&start)),
        };
        fx.is_some_and(|l| l.kinds == 0 && l.params.is_empty())
    }

    fn constant(&mut self, i: u32, value: &Expr, site: CompileTimeSite) {
        if self.run_time(value) {
            self.report(value.span, DiagKind::NotCompileTime { site });
            return;
        }
        if let (Some(v), found) = self.evaluate(value, HashMap::new(), &HashMap::new()) {
            self.consts.insert(i, v);
            self.findings(value.span, found);
        }
    }

    /// The checks of one declaration's bodies: divisors, arguments of
    /// compile-time parameters, and the contexts that depend on no
    /// parameter.
    fn body(&mut self, i: u32, d: &'p Decl) {
        let p = self.p;
        let scope = scope_of(p, d);
        let anons = walk::anonymous_spans(d);
        // Inside an anonymous function, its own parameters are the ones
        // a divisor or bound may need; needing one makes it a function
        // with a compile-time parameter, which cannot be a value (Rule
        // 7.13), and an anonymous function is always one.
        let anon_scopes: HashMap<u32, Scope> = anons
            .iter()
            .filter_map(|a| {
                let ExprKind::AnonFn { params, .. } = &self.anons.get(&a.start)?.kind else {
                    return None;
                };
                let params = params
                    .iter()
                    .enumerate()
                    .filter_map(|(k, q)| Some((p.local(&q.name)?, k as u32)))
                    .collect();
                Some((
                    a.start,
                    Scope {
                        params,
                        lets: scope.lets.clone(),
                    },
                ))
            })
            .collect();
        let scope_at = |span: Span| -> (&Scope, Option<Span>) {
            match walk::innermost(&anons, span) {
                Some(a) => (anon_scopes.get(&a.start).unwrap_or(&scope), Some(a)),
                None => (&scope, None),
            }
        };
        let callable = matches!(d.kind, DeclKind::Fn { .. } | DeclKind::Behavior { .. });
        let mut deps: HashMap<Span, Dep> = HashMap::new();
        let mut divisors: Vec<&Expr> = Vec::new();
        let mut bounds: Vec<&Expr> = Vec::new();
        let mut calls: Vec<(&Expr, &Expr, &[Arg])> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n {
                match &e.kind {
                    ExprKind::Binary {
                        op: BinOp::Div | BinOp::Rem,
                        rhs,
                        ..
                    } => divisors.push(rhs),
                    ExprKind::Call { callee, args } => calls.push((e, callee, args)),
                    // A range loop that does not wait has compile-time
                    // bounds (Rule 7.16).
                    ExprKind::For {
                        start,
                        end: Some(end),
                        body,
                        ..
                    } if !crate::control::waits_block(p, body) => {
                        bounds.push(start);
                        bounds.push(end);
                    }
                    _ => {}
                }
            }
        });
        let mut needed: Vec<u32> = Vec::new();
        let mut anon_needs: Vec<Span> = Vec::new();
        for bound in bounds {
            let (sc, anon) = scope_at(bound.span);
            match self.dep(sc, bound, &mut deps) {
                Dep::Const => {}
                Dep::Params(_) if anon.is_some() => anon_needs.extend(anon),
                Dep::Params(ps) if callable => needed.extend(ps),
                _ => self.report(bound.span, DiagKind::UnboundedLoop),
            }
        }
        for rhs in divisors {
            let (sc, anon) = scope_at(rhs.span);
            match self.dep(sc, rhs, &mut deps) {
                Dep::Const => {
                    if let (Some(Value::Int(0)), _) =
                        self.evaluate(rhs, HashMap::new(), &scope.lets)
                    {
                        self.report(rhs.span, DiagKind::DivisionByZero);
                    }
                }
                Dep::Params(_) if anon.is_some() => anon_needs.extend(anon),
                Dep::Params(ps) if callable => needed.extend(ps),
                _ => self.report(rhs.span, DiagKind::DivisorNotConstant),
            }
        }
        for &(call, callee, args) in &calls {
            let Some((c, cparams, ct)) = self.ct_of(callee) else {
                continue;
            };
            let given = arguments(cparams, args);
            let mut all_const = true;
            for (j, arg) in given.iter().enumerate() {
                if !ct.get(j).copied().unwrap_or(false) {
                    continue;
                }
                let Some(arg) = arg else { continue };
                let (sc, anon) = scope_at(arg.span);
                match self.dep(sc, arg, &mut deps) {
                    Dep::Const => {}
                    Dep::Params(_) if anon.is_some() => {
                        all_const = false;
                        anon_needs.extend(anon);
                    }
                    Dep::Params(ps) if callable => {
                        all_const = false;
                        needed.extend(ps);
                    }
                    _ => {
                        all_const = false;
                        self.report(
                            arg.span,
                            DiagKind::NotCompileTime {
                                site: CompileTimeSite::Argument,
                            },
                        );
                    }
                }
            }
            if all_const && let Some(c) = c {
                let mut env = HashMap::new();
                let mut ok = true;
                for (j, arg) in given.iter().enumerate() {
                    if !ct.get(j).copied().unwrap_or(false) {
                        continue;
                    }
                    let (Some(arg), Some(l)) = (arg, p.local(&cparams[j].name)) else {
                        continue;
                    };
                    match self.evaluate(arg, HashMap::new(), &scope.lets) {
                        (Some(v), _) => {
                            env.insert(l, v);
                        }
                        (None, _) => ok = false,
                    }
                }
                if ok {
                    self.instantiate(c, env, call.span, 0);
                }
            }
        }
        if callable && let Some(ct) = self.ct.get_mut(&i) {
            for q in needed {
                if let Some(slot) = ct.get_mut(q as usize) {
                    *slot = true;
                }
            }
        }
        for a in anon_needs {
            self.report(a, DiagKind::CompileTimeFunctionValue);
        }
        // A function with compile-time parameters used as a value.
        let mut callees: Vec<Span> = Vec::new();
        let mut names: Vec<&Expr> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n {
                match &e.kind {
                    ExprKind::Call { callee, .. } => callees.push(callee.span),
                    ExprKind::Name(_) => names.push(e),
                    _ => {}
                }
            }
        });
        for e in names {
            if callees.contains(&e.span) {
                continue;
            }
            let ct = match p.entity(e.span) {
                Entity::Fn(f) => self.ct.get(&f.0).is_some_and(|ct| ct.iter().any(|c| *c)),
                // An imported function marks its compile-time parameters
                // (Rule 7.6).
                Entity::Imported(m, i) => {
                    match p.table.imported[m as usize].decl(i).map(|d| &d.kind) {
                        Some(DeclKind::Fn { params, .. }) => params.iter().any(|q| q.is_const),
                        _ => false,
                    }
                }
                _ => false,
            };
            if ct {
                self.report(e.span, DiagKind::CompileTimeFunctionValue);
            }
        }
        if matches!(d.kind, DeclKind::Const { .. }) {
            return;
        }
        // The contexts that depend on no parameter, outermost first.
        let mut nodes: Vec<&Expr> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n {
                nodes.push(e);
            }
        });
        let mut inside: Option<Span> = None;
        for e in nodes {
            if inside.is_some_and(|s| s.start <= e.span.start && e.span.end <= s.end) {
                continue;
            }
            if self.dep(&scope, e, &mut deps) == Dep::Const {
                inside = Some(e.span);
                if let (Some(_), found) = self.evaluate(e, HashMap::new(), &scope.lets) {
                    self.findings(e.span, found);
                }
            }
        }
    }

    /// The local function a call names, its parameters, and which are
    /// compile-time; for an imported one, its marked parameters.
    fn ct_of(&self, callee: &Expr) -> Option<(Option<DeclId>, &'p [Param], Vec<bool>)> {
        let p = self.p;
        match p.entity(callee.span) {
            Entity::Fn(d) | Entity::Behavior(d) => {
                let TopItem::Decl(decl) = &p.module.items[d.0 as usize] else {
                    return None;
                };
                let params = params_of(decl);
                let ct = self.ct.get(&d.0)?.clone();
                ct.iter().any(|c| *c).then_some((Some(d), params, ct))
            }
            Entity::Imported(m, i) => {
                let decl = p.table.imported[m as usize].decl(i)?;
                let params = params_of(decl);
                let ct: Vec<bool> = params.iter().map(|q| q.is_const).collect();
                ct.iter().any(|c| *c).then_some((None, params, ct))
            }
            _ => None,
        }
    }

    /// Checks the divisors of `d` that its compile-time parameters fix,
    /// with their values `env`, and the calls it makes with them; a zero
    /// divisor is reported at `at`.
    fn instantiate(&mut self, d: DeclId, env: HashMap<LocalId, Value>, at: Span, depth: u32) {
        let p = self.p;
        if depth > DEPTH || self.fuel.get() == 0 {
            return;
        }
        let mut key: Vec<(LocalId, Value)> = env.iter().map(|(l, v)| (*l, v.clone())).collect();
        key.sort();
        if !self.instantiated.insert((d.0, key)) {
            return;
        }
        self.fuel.set(self.fuel.get().saturating_sub(1));
        let TopItem::Decl(decl) = &p.module.items[d.0 as usize] else {
            return;
        };
        let scope = scope_of(p, decl);
        let mut divisors: Vec<&Expr> = Vec::new();
        let mut calls: Vec<(&Expr, &[Arg])> = Vec::new();
        walk::decl(decl, &mut |n| {
            if let Node::Expr(e) = n {
                match &e.kind {
                    ExprKind::Binary {
                        op: BinOp::Div | BinOp::Rem,
                        rhs,
                        ..
                    } => divisors.push(rhs),
                    ExprKind::Call { callee, args } => calls.push((callee, args)),
                    _ => {}
                }
            }
        });
        for rhs in divisors {
            if let (Some(Value::Int(0)), _) = self.evaluate(rhs, env.clone(), &scope.lets) {
                self.report(at, DiagKind::DivisionByZero);
                return;
            }
        }
        for (callee, args) in calls {
            let Some((Some(c), cparams, ct)) = self.ct_of(callee) else {
                continue;
            };
            let given = arguments(cparams, args);
            let mut inner = HashMap::new();
            for (j, arg) in given.iter().enumerate() {
                if !ct.get(j).copied().unwrap_or(false) {
                    continue;
                }
                let (Some(arg), Some(l)) = (arg, p.local(&cparams[j].name)) else {
                    continue;
                };
                if let (Some(v), _) = self.evaluate(arg, env.clone(), &scope.lets) {
                    inner.insert(l, v);
                }
            }
            if !inner.is_empty() {
                self.instantiate(c, inner, at, depth + 1);
            }
        }
    }

    /// How `e` depends on what is not known at compile time (Rule 7.10's
    /// list of what a compile-time evaluable expression is built from).
    fn dep(&self, scope: &Scope, e: &Expr, memo: &mut HashMap<Span, Dep>) -> Dep {
        if let Some(d) = memo.get(&e.span) {
            return d.clone();
        }
        let p = self.p;
        let all = |es: &mut dyn Iterator<Item = &Expr>, memo: &mut HashMap<Span, Dep>| {
            es.fold(Dep::Const, |acc, x| acc.join(self.dep(scope, x, memo)))
        };
        let d = match &e.kind {
            ExprKind::Int(_) | ExprKind::Duration(_) | ExprKind::Bool(_) | ExprKind::Unit => {
                Dep::Const
            }
            ExprKind::Name(_) => match p.entity(e.span) {
                Entity::Local(l) => match (scope.params.get(&l), scope.lets.get(&l)) {
                    (Some(&i), _) => Dep::Params(vec![i]),
                    (None, Some(init)) => self.dep(scope, init, memo),
                    (None, None) => Dep::RunTime,
                },
                Entity::Const(_)
                | Entity::Variant(..)
                | Entity::Constant(_)
                | Entity::Limit(_)
                | Entity::Key(..)
                | Entity::Imported(..)
                | Entity::Fn(_)
                | Entity::Vocab(Vocab::None) => Dep::Const,
                _ => Dep::RunTime,
            },
            // A function value is a compile-time value (Rule 7.13).
            ExprKind::AnonFn { .. } => Dep::Const,
            ExprKind::Field { expr, .. } => {
                if p.res.entities.contains_key(&e.span) {
                    // A qualified name.
                    match p.entity(e.span) {
                        Entity::Local(_) | Entity::Error => Dep::RunTime,
                        _ => Dep::Const,
                    }
                } else if matches!(p.entity(expr.span), Entity::Vocab(Vocab::Host)) {
                    Dep::RunTime
                } else if matches!(p.entity(expr.span), Entity::Encoder(..)) {
                    Dep::Const
                } else {
                    self.dep(scope, expr, memo)
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                all(&mut [lhs.as_ref(), rhs.as_ref()].into_iter(), memo)
            }
            ExprKind::Prefix { expr, .. } => self.dep(scope, expr, memo),
            ExprKind::Call { callee, args } => {
                let pure = match p.entity(callee.span) {
                    Entity::Fn(d) => self
                        .lists
                        .get(&d.0)
                        .is_some_and(|l| l.kinds == 0 && l.params.is_empty()),
                    Entity::Behavior(_) | Entity::Block(_) | Entity::Variant(..) => true,
                    Entity::Imported(m, i) => match p.table.imported[m as usize]
                        .decl(i)
                        .map(|d| &d.kind)
                    {
                        Some(DeclKind::Behavior { .. }) => true,
                        // A pure function of its own module (Rule 7.10).
                        Some(DeclKind::Fn { .. }) => self.units.of(p.table, m).is_some_and(|u| {
                            self.is_pure(FnRef::Decl(FnId {
                                unit: Some(u),
                                item: i,
                            }))
                        }),
                        _ => false,
                    },
                    Entity::Vocab(v) => !matches!(v, Vocab::Host | Vocab::None),
                    // A call through a constant holding a pure function
                    // (Rule 7.13).
                    Entity::Const(d) => matches!(
                        self.consts.get(&d.0),
                        Some(Value::Function(f)) if self.is_pure(*f)
                    ),
                    _ => false,
                };
                if pure {
                    all(&mut args.iter().map(|a| &a.value), memo)
                } else {
                    Dep::RunTime
                }
            }
            ExprKind::Set(xs) => all(&mut xs.iter(), memo),
            ExprKind::Record { fields, .. } => all(&mut fields.iter().map(|(_, v)| v), memo),
            ExprKind::Block(b) => self.block_dep(scope, b, memo),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let mut d = self
                    .dep(scope, cond, memo)
                    .join(self.block_dep(scope, then, memo));
                if let Some(o) = otherwise {
                    d = d.join(self.dep(scope, o, memo));
                }
                d
            }
            ExprKind::Match { head, body } => {
                let mut d = self.dep(scope, head, memo);
                for item in &body.items {
                    match &item.kind {
                        MatchItemKind::Branch(b) => {
                            if let Some(g) = &b.guard {
                                d = d.join(self.dep(scope, g, memo));
                            }
                            d = d.join(match &b.body {
                                Stmt::Expr(v) => self.dep(scope, v, memo),
                                _ => Dep::RunTime,
                            });
                        }
                        _ => d = Dep::RunTime,
                    }
                }
                d
            }
            _ => Dep::RunTime,
        };
        memo.insert(e.span, d.clone());
        d
    }

    /// A block's dependence: its expressions and the initializers of its
    /// `let`s; any other statement is not compile-time.
    fn block_dep(&self, scope: &Scope, b: &Block, memo: &mut HashMap<Span, Dep>) -> Dep {
        let mut d = Dep::Const;
        for item in &b.items {
            d = d.join(match &item.stmt {
                Stmt::Expr(e)
                | Stmt::Let {
                    mutable: false,
                    value: e,
                    ..
                } => self.dep(scope, e, memo),
                _ => Dep::RunTime,
            });
        }
        d
    }
}

fn params_of(d: &Decl) -> &[Param] {
    match &d.kind {
        DeclKind::Fn { params, .. } | DeclKind::Behavior { params, .. } => params,
        _ => &[],
    }
}

/// What evaluating a context found.
#[derive(Default)]
struct Found {
    /// An operation of Rules 7.8 and 7.9 saturated.
    saturated: bool,
    /// Key intents formed that contradict themselves, where.
    problems: Vec<(Span, Problem)>,
}

/// The evaluator: one context at a time.
struct Machine<'a, 'p> {
    pass: &'a Pass<'p>,
    /// The context being evaluated in, by index into the pass's.
    here: usize,
    /// Where the evaluation left the module being checked for another
    /// module's function: what that function finds is reported there.
    boundary: Option<Span>,
    env: HashMap<LocalId, Value>,
    /// The initializers of the `let`s of the declaration being checked,
    /// read when the context refers to one.
    lets: &'a HashMap<LocalId, &'a Expr>,
    fuel: u32,
    depth: u32,
    /// Expressions being evaluated, nested.
    frames: u32,
    found: Found,
}

fn int_of(v: &Value) -> Option<i64> {
    match v {
        Value::Int(n) => Some(i64::from(*n)),
        _ => None,
    }
}

/// A host key, modifier, key intent or output of one as a key intent.
fn intent_of(v: &Value) -> Option<(Option<u16>, u8, u8)> {
    match v {
        Value::HostKey(k) => Some((Some(*k), 0, 0)),
        Value::Modifier(m) => Some((None, 1 << m, 0)),
        Value::KeyIntent { key, add, suppress } => Some((*key, *add, *suppress)),
        Value::Output(inner) => intent_of(inner),
        _ => None,
    }
}

/// `v` with host keys and modifiers as the key intents they stand for,
/// and outputs as what they hold, for equality (Rule 7.12): values of
/// one type compare equal exactly when these do.
fn normal(v: &Value) -> Value {
    match v {
        Value::HostKey(_) | Value::Modifier(_) => {
            let (key, add, suppress) = intent_of(v).unwrap_or((None, 0, 0));
            Value::KeyIntent { key, add, suppress }
        }
        Value::Output(inner) => normal(inner),
        Value::Variant(t, i, vs) => Value::Variant(*t, *i, vs.iter().map(normal).collect()),
        Value::Record(t, vs) => Value::Record(*t, vs.iter().map(normal).collect()),
        Value::Set(vs) => {
            let mut vs: Vec<Value> = vs.iter().map(normal).collect();
            vs.sort();
            vs.dedup();
            Value::Set(vs)
        }
        Value::Option(o) => Value::Option(o.as_ref().map(|x| Box::new(normal(x)))),
        other => other.clone(),
    }
}

fn set_of(mut vs: Vec<Value>) -> Value {
    vs.sort();
    vs.dedup();
    Value::Set(vs)
}

fn modifiers(bits: u8) -> Value {
    Value::Set(
        (0..8)
            .filter(|m| bits & (1 << m) != 0)
            .map(Value::Modifier)
            .collect(),
    )
}

impl<'a, 'p> Machine<'a, 'p> {
    fn tick(&mut self) -> Result<(), Stop> {
        let total = &self.pass.fuel;
        if self.fuel == 0 || total.get() == 0 {
            return Err(Stop::NotConstant);
        }
        self.fuel -= 1;
        total.set(total.get() - 1);
        Ok(())
    }

    fn int(&mut self, n: i64) -> Value {
        let clamped = n.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        if clamped != n {
            self.found.saturated = true;
        }
        Value::Int(clamped as i32)
    }

    fn duration(&mut self, n: i128) -> Value {
        let clamped = n.clamp(0, i128::from(DURATION_MAX));
        if clamped != n {
            self.found.saturated = true;
        }
        Value::Duration(clamped as u64)
    }

    /// A key intent formed here (Rule 3.12): problems are noted, and the
    /// run-time result is given (the addition wins; the right key).
    /// Records a problem found at `at`, a span of the current context:
    /// in another module than the one being checked, it is reported
    /// where the evaluation left that one, since `at` is not in its text.
    fn problem(&mut self, at: Span, k: Problem) {
        let at = if self.here == 0 {
            at
        } else {
            self.boundary.unwrap_or(at)
        };
        self.found.problems.push((at, k));
    }

    fn intent(&mut self, at: Span, key: Option<u16>, add: u8, suppress: u8) -> Value {
        if add & suppress != 0 {
            self.problem(at, Problem::Conflict);
        }
        Value::KeyIntent {
            key,
            add,
            suppress: suppress & !add,
        }
    }

    fn expr(&mut self, e: &Expr) -> Eval {
        if self.frames >= FRAMES {
            return Err(Stop::NotConstant);
        }
        self.frames += 1;
        let v = self.expr_inner(e);
        self.frames -= 1;
        v
    }

    fn expr_inner(&mut self, e: &Expr) -> Eval {
        self.tick()?;
        let p = &self.cx().p;
        match &e.kind {
            ExprKind::Int(n) => Ok(self.int(*n as i64)),
            ExprKind::Duration(us) => Ok(Value::Duration(*us)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Unit => Ok(Value::Unit),
            ExprKind::Name(_) => self.name(e.span),
            ExprKind::Field { expr, name } => {
                if p.res.entities.contains_key(&e.span) {
                    return self.name(e.span);
                }
                if let Entity::Encoder(k, i) = p.entity(expr.span) {
                    return Ok(Value::SourceStep(k, i, name.text == "cw"));
                }
                if matches!(p.entity(expr.span), Entity::Vocab(Vocab::Host)) {
                    return Err(Stop::NotConstant);
                }
                let base = self.expr(expr)?;
                match base {
                    Value::Record(t, vs) => {
                        let i = p.info.defs[t.0 as usize]
                            .fields
                            .iter()
                            .position(|(f, _)| *f == name.text)
                            .ok_or(Stop::NotConstant)?;
                        vs.get(i).cloned().ok_or(Stop::NotConstant)
                    }
                    other => {
                        let (key, add, suppress) = intent_of(&other).ok_or(Stop::NotConstant)?;
                        match name.text.as_str() {
                            "key" => Ok(Value::Option(key.map(|k| Box::new(Value::HostKey(k))))),
                            "add" => Ok(modifiers(add)),
                            "suppress" => Ok(modifiers(suppress)),
                            _ => Err(Stop::NotConstant),
                        }
                    }
                }
            }
            ExprKind::Prefix { op, expr } => match (op, self.expr(expr)?) {
                (PrefixOp::Neg, Value::Int(n)) => Ok(self.int(-i64::from(n))),
                (PrefixOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                _ => Err(Stop::NotConstant),
            },
            ExprKind::Binary { op, lhs, rhs } => self.binary(e.span, *op, lhs, rhs),
            ExprKind::Call { callee, args } => self.call(callee, args),
            ExprKind::AnonFn { .. } => Ok(Value::Function(FnRef::Anon {
                unit: self.cx().unit,
                start: e.span.start,
            })),
            ExprKind::Set(xs) => {
                let mut vs = Vec::new();
                for x in xs {
                    vs.push(self.expr(x)?);
                }
                Ok(set_of(vs))
            }
            ExprKind::Record { path, fields } => {
                let span = match path.as_slice() {
                    [n] => n.span,
                    [a, b] => a.span.to(b.span),
                    _ => return Err(Stop::NotConstant),
                };
                let Entity::Type(t) = p.entity(span) else {
                    return Err(Stop::NotConstant);
                };
                let defs = &p.info.defs[t.0 as usize].fields;
                let mut vs = vec![Value::Unit; defs.len()];
                for (label, v) in fields {
                    let i = defs
                        .iter()
                        .position(|(f, _)| *f == label.text)
                        .ok_or(Stop::NotConstant)?;
                    vs[i] = self.expr(v)?;
                }
                Ok(Value::Record(t, vs))
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => match self.expr(cond)? {
                Value::Bool(true) => self.block(then),
                Value::Bool(false) => match otherwise {
                    Some(o) => self.expr(o),
                    None => Ok(Value::Unit),
                },
                _ => Err(Stop::NotConstant),
            },
            ExprKind::Match { head, body } => {
                let v = self.expr(head)?;
                for item in &body.items {
                    let MatchItemKind::Branch(b) = &item.kind else {
                        return Err(Stop::NotConstant);
                    };
                    if !self.pattern(&b.pattern, &v)? {
                        continue;
                    }
                    if let Some(g) = &b.guard
                        && self.expr(g)? != Value::Bool(true)
                    {
                        continue;
                    }
                    return self.stmt_value(&b.body);
                }
                Err(Stop::NotConstant)
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
            } => {
                let l = p.local(var).ok_or(Stop::NotConstant)?;
                let items: Vec<Value> = match end {
                    Some(end) => {
                        let (a, b) = (self.expr(start)?, self.expr(end)?);
                        let (Value::Int(a), Value::Int(b)) = (a, b) else {
                            return Err(Stop::NotConstant);
                        };
                        if i64::from(b) - i64::from(a) > i64::from(self.fuel) {
                            return Err(Stop::NotConstant);
                        }
                        (a..b.max(a)).map(Value::Int).collect()
                    }
                    None => match self.expr(start)? {
                        Value::Set(vs) => vs,
                        _ => return Err(Stop::NotConstant),
                    },
                };
                for v in items {
                    self.env.insert(l, v);
                    self.block(body)?;
                }
                Ok(Value::Unit)
            }
            _ => Err(Stop::NotConstant),
        }
    }

    /// The value of the `let` `l`, from its initializer. What evaluating
    /// the initializer finds is reported at the initializer, its own
    /// context, not again at each context that reads it.
    fn read_let(&mut self, l: LocalId, init: &Expr) -> Eval {
        let outer = std::mem::take(&mut self.found);
        let v = self.expr(init);
        self.found = outer;
        let v = v?;
        self.env.insert(l, v.clone());
        Ok(v)
    }

    fn name(&mut self, span: Span) -> Eval {
        let cx = self.cx();
        let p = &cx.p;
        match p.entity(span) {
            Entity::Local(l) => match (self.env.get(&l), self.lets.get(&l)) {
                (Some(v), _) => Ok(v.clone()),
                (None, Some(init)) => self.read_let(l, init),
                (None, None) => Err(Stop::NotConstant),
            },
            Entity::Const(d) => cx
                .consts
                .unwrap_or(&self.pass.consts)
                .get(&d.0)
                .cloned()
                .ok_or(Stop::NotConstant),
            Entity::Variant(t, i) => Ok(Value::Variant(t, i, Vec::new())),
            Entity::Constant(c) => Ok(constant(c)),
            Entity::Limit(l) => Ok(match l {
                Limit::IntMin => Value::Int(i32::MIN),
                Limit::IntMax => Value::Int(i32::MAX),
                Limit::DurationMax => Value::Duration(DURATION_MAX),
            }),
            Entity::Key(k, i) => Ok(Value::Key(k, i)),
            Entity::Fn(d) => Ok(Value::Function(FnRef::Decl(FnId {
                unit: cx.unit,
                item: d.0,
            }))),
            Entity::Vocab(Vocab::None) => Ok(Value::Option(None)),
            Entity::Imported(m, i) => match p.table.imported[m as usize].decl(i).map(|d| &d.kind) {
                Some(DeclKind::Const { .. }) => self
                    .pass
                    .imported_const(self.here, m, i)
                    .ok_or(Stop::NotConstant),
                Some(DeclKind::Fn { .. }) => {
                    let unit = self.pass.units.of(p.table, m).ok_or(Stop::NotConstant)?;
                    Ok(Value::Function(FnRef::Decl(FnId {
                        unit: Some(unit),
                        item: i,
                    })))
                }
                _ => Err(Stop::NotConstant),
            },
            _ => Err(Stop::NotConstant),
        }
    }

    fn binary(&mut self, at: Span, op: BinOp, lhs: &Expr, rhs: &Expr) -> Eval {
        match op {
            BinOp::And | BinOp::Or => {
                let Value::Bool(l) = self.expr(lhs)? else {
                    return Err(Stop::NotConstant);
                };
                if l == (op == BinOp::Or) {
                    return Ok(Value::Bool(l));
                }
                return match self.expr(rhs)? {
                    v @ Value::Bool(_) => Ok(v),
                    _ => Err(Stop::NotConstant),
                };
            }
            _ => {}
        }
        let l = self.expr(lhs)?;
        let r = self.expr(rhs)?;
        use BinOp::*;
        Ok(match (op, &l, &r) {
            (Eq, _, _) => Value::Bool(normal(&l) == normal(&r)),
            (Ne, _, _) => Value::Bool(normal(&l) != normal(&r)),
            (Lt | Le | Gt | Ge, Value::Int(a), Value::Int(b)) => Value::Bool(compare(op, a, b)),
            (Lt | Le | Gt | Ge, Value::Duration(a), Value::Duration(b)) => {
                Value::Bool(compare(op, a, b))
            }
            (In, _, Value::Set(vs)) => {
                let x = normal(&l);
                Value::Bool(vs.iter().any(|v| normal(v) == x))
            }
            (Union, Value::Set(a), Value::Set(b)) => set_of(a.iter().chain(b).cloned().collect()),
            (Inter, Value::Set(a), Value::Set(b)) => {
                Value::Set(a.iter().filter(|x| b.contains(x)).cloned().collect())
            }
            (Sub, Value::Set(a), Value::Set(b)) => {
                Value::Set(a.iter().filter(|x| !b.contains(x)).cloned().collect())
            }
            (Add | Sub | Mul, Value::Int(a), Value::Int(b)) => {
                let (a, b) = (i64::from(*a), i64::from(*b));
                self.int(match op {
                    Add => a + b,
                    Sub => a - b,
                    _ => a * b,
                })
            }
            (Div | Rem, Value::Int(a), Value::Int(b)) => {
                let (a, b) = (i64::from(*a), i64::from(*b));
                if b == 0 {
                    return Err(Stop::NotConstant);
                }
                // Truncating toward zero; the remainder has the sign of
                // the left operand (Rule 7.8).
                self.int(if op == Div { a / b } else { a % b })
            }
            (Add | Sub, Value::Duration(a), Value::Duration(b)) => {
                let (a, b) = (i128::from(*a), i128::from(*b));
                self.duration(if op == Add { a + b } else { a - b })
            }
            (Mul, Value::Duration(d), Value::Int(n)) | (Mul, Value::Int(n), Value::Duration(d)) => {
                self.duration(i128::from(*d) * i128::from(*n))
            }
            (Add, _, _) => {
                let (Some((kx, ax, sx)), Some((ky, ay, sy))) = (intent_of(&l), intent_of(&r))
                else {
                    return Err(Stop::NotConstant);
                };
                if kx.is_some() && ky.is_some() {
                    self.problem(at, Problem::TwoKeys);
                }
                self.intent(at, ky.or(kx), ax | ay, sx | sy)
            }
            _ => return Err(Stop::NotConstant),
        })
    }

    fn call(&mut self, callee: &Expr, args: &[Arg]) -> Eval {
        let cx = self.cx();
        let p = &cx.p;
        let named = match &callee.kind {
            ExprKind::Name(_) => {
                !matches!(p.entity(callee.span), Entity::Local(_) | Entity::Const(_))
            }
            ExprKind::Field { .. } => p.res.entities.contains_key(&callee.span),
            _ => false,
        };
        if !named {
            // A call through a value (Rule 7.13): positional arguments.
            let Value::Function(f) = self.expr(callee)? else {
                return Err(Stop::NotConstant);
            };
            let mut values = Vec::new();
            for a in args {
                values.push(self.expr(&a.value)?);
            }
            return match f {
                FnRef::Decl(id) => self.call_fn(id, values, callee.span),
                FnRef::Anon { unit, start } => self.call_anon(unit, start, values, callee.span),
            };
        }
        let entity = p.entity(callee.span);
        match entity {
            Entity::Variant(t, i) => {
                let mut vs = Vec::new();
                for a in args {
                    vs.push(self.expr(&a.value)?);
                }
                Ok(Value::Variant(t, i, vs))
            }
            Entity::Behavior(_) | Entity::Block(_) => {
                for a in args {
                    self.expr(&a.value)?;
                }
                Ok(Value::Behavior)
            }
            Entity::Imported(m, i) => match p.table.imported[m as usize].decl(i).map(|d| &d.kind) {
                Some(DeclKind::Behavior { .. }) => {
                    for a in args {
                        self.expr(&a.value)?;
                    }
                    Ok(Value::Behavior)
                }
                // A function of another module, evaluated there.
                Some(DeclKind::Fn { params, .. }) => {
                    let unit = self.pass.units.of(p.table, m).ok_or(Stop::NotConstant)?;
                    let values = self.arguments(params, args)?;
                    let f = FnId {
                        unit: Some(unit),
                        item: i,
                    };
                    self.call_fn(f, values, callee.span)
                }
                _ => Err(Stop::NotConstant),
            },
            Entity::Fn(d) => {
                let TopItem::Decl(decl) = &p.module.items[d.0 as usize] else {
                    return Err(Stop::NotConstant);
                };
                let DeclKind::Fn { params, .. } = &decl.kind else {
                    return Err(Stop::NotConstant);
                };
                let values = self.arguments(params, args)?;
                let f = FnId {
                    unit: cx.unit,
                    item: d.0,
                };
                self.call_fn(f, values, callee.span)
            }
            Entity::Vocab(v) => self.vocab(callee.span, v, args),
            _ => Err(Stop::NotConstant),
        }
    }

    /// The values of the arguments `args` gives `params`.
    fn arguments(&mut self, params: &[Param], args: &[Arg]) -> Result<Vec<Value>, Stop> {
        let given = arguments(params, args);
        let mut values = Vec::new();
        for a in &given {
            values.push(self.expr(a.ok_or(Stop::NotConstant)?)?);
        }
        Ok(values)
    }

    /// The context being evaluated in.
    fn cx(&self) -> &'a Context<'p> {
        &self.pass.contexts[self.here]
    }

    /// Enters context `to` for a call at `at`; gives what to restore.
    fn enter(&mut self, to: usize, at: Span) -> (usize, Option<Span>) {
        let saved = (self.here, self.boundary);
        if self.here == 0 && to != 0 {
            self.boundary = Some(at);
        }
        self.here = to;
        saved
    }

    /// A call of the pure function `f` with these arguments (in the
    /// current context's numbers), at `at`; evaluated once per module
    /// checked: later calls replay what the first found. A function of
    /// another module is evaluated there, its arguments and result
    /// translated at the boundary.
    fn call_fn(&mut self, f: FnId, values: Vec<Value>, at: Span) -> Eval {
        let pass = self.pass;
        let target = pass.context(f.unit).ok_or(Stop::NotConstant)?;
        let tcx = &pass.contexts[target];
        let pure = pass.is_pure(FnRef::Decl(f));
        if !pure || self.depth >= DEPTH {
            return Err(Stop::NotConstant);
        }
        let TopItem::Decl(decl) = &tcx.p.module.items[f.item as usize] else {
            return Err(Stop::NotConstant);
        };
        let DeclKind::Fn { params, body, .. } = &decl.kind else {
            return Err(Stop::NotConstant);
        };
        let values = values
            .iter()
            .map(|v| pass.cross(self.here, target, v))
            .collect::<Option<Vec<_>>>()
            .ok_or(Stop::NotConstant)?;
        let key = (f, values);
        let memo = pass.calls.borrow().get(&key).cloned();
        let memo = match memo {
            Some(m) => m,
            None => {
                let mut frame = HashMap::new();
                for (q, v) in params.iter().zip(&key.1) {
                    let l = tcx.p.local(&q.name).ok_or(Stop::NotConstant)?;
                    frame.insert(l, v.clone());
                }
                let saved_env = std::mem::replace(&mut self.env, frame);
                let saved_found = std::mem::take(&mut self.found);
                let saved_cx = self.enter(target, at);
                self.depth += 1;
                let value = match self.block(body) {
                    Ok(v) | Err(Stop::Return(v)) => Some(v),
                    Err(Stop::NotConstant) => None,
                };
                self.depth -= 1;
                (self.here, self.boundary) = saved_cx;
                self.env = saved_env;
                let found = std::mem::replace(&mut self.found, saved_found);
                let m = Memo {
                    value,
                    saturated: found.saturated,
                    problems: found.problems.into_iter().map(|(_, k)| k).collect(),
                };
                pass.calls.borrow_mut().insert(key, m.clone());
                m
            }
        };
        // What the call found is the context's (Rule 7.10): reported
        // there, since the function's text is outside it.
        let span = if target == 0 { decl.span } else { at };
        self.found.saturated |= memo.saturated;
        for k in memo.problems {
            self.problem(span, k);
        }
        let value = memo.value.ok_or(Stop::NotConstant)?;
        pass.cross(target, self.here, &value)
            .ok_or(Stop::NotConstant)
    }

    /// A call of the anonymous function at `start` of module `unit`, if
    /// it is pure, at `at`.
    fn call_anon(
        &mut self,
        unit: Option<UnitId>,
        start: u32,
        values: Vec<Value>,
        at: Span,
    ) -> Eval {
        let pass = self.pass;
        let target = pass.context(unit).ok_or(Stop::NotConstant)?;
        let tcx = &pass.contexts[target];
        if !pass.is_pure(FnRef::Anon { unit, start }) || self.depth >= DEPTH {
            return Err(Stop::NotConstant);
        }
        let Some(ExprKind::AnonFn { params, body, .. }) = tcx.anons.get(&start).map(|e| &e.kind)
        else {
            return Err(Stop::NotConstant);
        };
        let mut frame = HashMap::new();
        for (q, v) in params.iter().zip(values) {
            let l = tcx.p.local(&q.name).ok_or(Stop::NotConstant)?;
            let v = pass.cross(self.here, target, &v).ok_or(Stop::NotConstant)?;
            frame.insert(l, v);
        }
        let saved = std::mem::replace(&mut self.env, frame);
        let saved_cx = self.enter(target, at);
        self.depth += 1;
        let value = match self.block(body) {
            Ok(v) | Err(Stop::Return(v)) => Ok(v),
            Err(e) => Err(e),
        };
        self.depth -= 1;
        (self.here, self.boundary) = saved_cx;
        self.env = saved;
        pass.cross(target, self.here, &value?)
            .ok_or(Stop::NotConstant)
    }

    fn vocab(&mut self, at: Span, v: Vocab, args: &[Arg]) -> Eval {
        let one = |m: &mut Self| -> Eval {
            match args {
                [a] => m.expr(&a.value),
                _ => Err(Stop::NotConstant),
            }
        };
        match v {
            Vocab::Some => Ok(Value::Option(Some(Box::new(one(self)?)))),
            Vocab::Kb | Vocab::Consumer => Ok(Value::Output(Box::new(one(self)?))),
            Vocab::Key => match one(self)? {
                Value::Key(k, i) => Ok(Value::SourceKey(k, i)),
                _ => Err(Stop::NotConstant),
            },
            Vocab::Size => match one(self)? {
                Value::Set(vs) => Ok(Value::Int(vs.len() as i32)),
                _ => Err(Stop::NotConstant),
            },
            Vocab::Intent => {
                let (mut key, mut add, mut suppress) = (None, 0u8, 0u8);
                for (i, a) in args.iter().enumerate() {
                    let v = self.expr(&a.value)?;
                    match (i, a.label.as_ref().map(|l| l.text.as_str())) {
                        (0, None) => {
                            key = match v {
                                Value::Option(None) => None,
                                Value::Option(Some(k)) | Value::Output(k) => match *k {
                                    Value::HostKey(k) => Some(k),
                                    _ => return Err(Stop::NotConstant),
                                },
                                Value::HostKey(k) => Some(k),
                                _ => return Err(Stop::NotConstant),
                            }
                        }
                        (_, Some(label @ ("add" | "suppress"))) => {
                            let Value::Set(ms) = v else {
                                return Err(Stop::NotConstant);
                            };
                            let mut bits = 0u8;
                            for m in ms {
                                let Value::Modifier(m) = m else {
                                    return Err(Stop::NotConstant);
                                };
                                bits |= 1 << m;
                            }
                            if label == "add" {
                                add = bits;
                            } else {
                                suppress = bits;
                            }
                        }
                        _ => return Err(Stop::NotConstant),
                    }
                }
                Ok(self.intent(at, key, add, suppress))
            }
            Vocab::Bootloader | Vocab::Reset => {
                for a in args {
                    self.expr(&a.value)?;
                }
                Ok(Value::Behavior)
            }
            _ => Err(Stop::NotConstant),
        }
    }

    fn block(&mut self, b: &Block) -> Eval {
        let mut last = Value::Unit;
        for item in &b.items {
            last = Value::Unit;
            match &item.stmt {
                Stmt::Let { name, value, .. } => {
                    let v = self.expr(value)?;
                    let l = self.cx().p.local(name).ok_or(Stop::NotConstant)?;
                    self.env.insert(l, v);
                }
                Stmt::Assign {
                    place,
                    op: AssignOp::Set,
                    value,
                } => {
                    let ExprKind::Name(name) = &place.kind else {
                        return Err(Stop::NotConstant);
                    };
                    let v = self.expr(value)?;
                    let l = self.cx().p.local(name).ok_or(Stop::NotConstant)?;
                    self.env.insert(l, v);
                }
                Stmt::Expr(e) => last = self.expr(e)?,
                Stmt::Return(e, _) => {
                    let v = match e {
                        Some(e) => self.expr(e)?,
                        None => Value::Unit,
                    };
                    return Err(Stop::Return(v));
                }
                _ => return Err(Stop::NotConstant),
            }
        }
        Ok(last)
    }

    fn stmt_value(&mut self, s: &Stmt) -> Eval {
        match s {
            Stmt::Expr(e) => self.expr(e),
            Stmt::Return(e, _) => {
                let v = match e {
                    Some(e) => self.expr(e)?,
                    None => Value::Unit,
                };
                Err(Stop::Return(v))
            }
            _ => Err(Stop::NotConstant),
        }
    }

    /// Whether `v` matches `pat`, binding its names.
    fn pattern(&mut self, pat: &Pattern, v: &Value) -> Result<bool, Stop> {
        let p = &self.cx().p;
        Ok(match &pat.kind {
            PatternKind::Wildcard => true,
            PatternKind::Bind(n) => {
                let l = p.local(n).ok_or(Stop::NotConstant)?;
                self.env.insert(l, v.clone());
                true
            }
            PatternKind::Int(n) => int_of(v) == Some(*n),
            PatternKind::Duration(d) => *v == Value::Duration(*d),
            PatternKind::Bool(b) => *v == Value::Bool(*b),
            PatternKind::Unit => *v == Value::Unit,
            PatternKind::Or(ps) => {
                for q in ps {
                    if self.pattern(q, v)? {
                        return Ok(true);
                    }
                }
                false
            }
            PatternKind::Path { args, .. } => {
                let none: &[Pattern] = &[];
                let args = args.as_deref().unwrap_or(none);
                match p.entity(pat.span) {
                    Entity::Variant(t, i) => match v {
                        Value::Variant(u, j, vs) if *u == t && *j == i => {
                            for (q, x) in args.iter().zip(vs) {
                                if !self.pattern(q, x)? {
                                    return Ok(false);
                                }
                            }
                            true
                        }
                        _ => false,
                    },
                    Entity::Key(k, i) => {
                        matches!(v, Value::Key(j, n) | Value::SourceKey(j, n) if *j == k && *n == i)
                    }
                    Entity::Constant(_) | Entity::Limit(_) | Entity::Const(_) => {
                        normal(&self.name(pat.span)?) == normal(v)
                    }
                    Entity::Vocab(voc) => match (voc, v, args) {
                        (Vocab::None, Value::Option(None), _) => true,
                        (Vocab::Some, Value::Option(Some(x)), [q]) => self.pattern(q, x)?,
                        (Vocab::Kb | Vocab::Consumer, Value::Output(x), [q]) => {
                            let is_cc = matches!(**x, Value::Consumer(_));
                            (is_cc == (voc == Vocab::Consumer)) && self.pattern(q, x)?
                        }
                        (Vocab::Key, Value::SourceKey(k, i), [q]) => {
                            self.pattern(q, &Value::Key(*k, *i))?
                        }
                        (Vocab::Key, Value::SourceStep(..), _) => false,
                        (Vocab::Some | Vocab::None, Value::Option(_), _) => false,
                        _ => return Err(Stop::NotConstant),
                    },
                    _ => return Err(Stop::NotConstant),
                }
            }
            PatternKind::Record { fields, .. } => {
                let Value::Record(t, vs) = v else {
                    return Err(Stop::NotConstant);
                };
                let defs = &p.info.defs[t.0 as usize].fields;
                for (label, sub) in fields {
                    let i = defs
                        .iter()
                        .position(|(f, _)| *f == label.text)
                        .ok_or(Stop::NotConstant)?;
                    let x = &vs[i];
                    match sub {
                        Some(q) => {
                            if !self.pattern(q, x)? {
                                return Ok(false);
                            }
                        }
                        None => {
                            let l = p.local(label).ok_or(Stop::NotConstant)?;
                            self.env.insert(l, x.clone());
                        }
                    }
                }
                true
            }
            PatternKind::Elided | PatternKind::Error => return Err(Stop::NotConstant),
        })
    }
}

fn compare<T: Ord>(op: BinOp, a: T, b: T) -> bool {
    match op {
        BinOp::Lt => a < b,
        BinOp::Le => a <= b,
        BinOp::Gt => a > b,
        _ => a >= b,
    }
}

fn constant(c: Constant) -> Value {
    match c {
        Constant::HostKey(k) => Value::HostKey(k),
        Constant::Modifier(m) => Value::Modifier(m),
        Constant::Consumer(c) => Value::Consumer(c),
        Constant::HostLed(l) => Value::HostLed(l),
    }
}

/// `v`, a value of module `from` (its unit, `None` for the entry
/// module, and its table), in the numbers of module `to`; `None` for
/// what cannot cross: a type `to` has no mirror of, or a key of another
/// keyset than the program's.
fn translate(
    units: &Units,
    from: (Option<UnitId>, &ModuleTable),
    to: (Option<UnitId>, &ModuleTable),
    v: &Value,
) -> Option<Value> {
    let all = |vs: &[Value]| -> Option<Vec<Value>> {
        vs.iter().map(|x| translate(units, from, to, x)).collect()
    };
    let ty = |t: TypeId| -> Option<TypeId> {
        let o = match from.1.types[t.0 as usize].origin {
            Some(o) => o,
            None => Origin {
                unit: from.0?,
                ty: t,
            },
        };
        let o = mirror_origin(units, o.unit, o.ty);
        if to.0 == Some(o.unit) {
            Some(o.ty)
        } else {
            to.1.mirrors.get(&o).copied()
        }
    };
    // The program's keyset, which every module has, by index (Rule
    // 10.8).
    let keyset = |k: KeysetId| -> Option<KeysetId> {
        (from.1.program_keyset == Some(k)).then_some(to.1.program_keyset)?
    };
    Some(match v {
        Value::Variant(t, i, vs) => Value::Variant(ty(*t)?, *i, all(vs)?),
        Value::Record(t, vs) => Value::Record(ty(*t)?, all(vs)?),
        Value::Set(vs) => Value::Set(all(vs)?),
        Value::Option(x) => Value::Option(match x {
            Some(x) => Some(Box::new(translate(units, from, to, x)?)),
            None => None,
        }),
        Value::Output(x) => Value::Output(Box::new(translate(units, from, to, x)?)),
        Value::Key(k, i) => Value::Key(keyset(*k)?, *i),
        Value::SourceKey(k, i) => Value::SourceKey(keyset(*k)?, *i),
        Value::SourceStep(k, e, cw) => Value::SourceStep(keyset(*k)?, *e, *cw),
        other => other.clone(),
    })
}
