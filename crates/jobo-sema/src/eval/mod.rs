//! Compile-time evaluation (Rules 7.8–7.10, 3.12). One evaluator serves
//! every compile-time context: constants' right-hand sides, arguments of
//! compile-time parameters, divisors, and the expressions that are
//! compile-time evaluable without depending on a parameter. It reports
//! saturation (a warning, at the context), division by zero, key intents
//! that contradict themselves, and cycles among constants.
//!
//! Run-time evaluation is not this module's: plan 5's interpreter works
//! on the IR.
//!
//! This file holds the evaluator's types and the pass over the module
//! (`check`). The rest is split by concern: `context` (the modules the
//! evaluator can be in, and translating values between them), `sites`
//! (the compile-time contexts of a declaration's body), `dep` (whether
//! an expression depends on run time), `machine` (evaluating
//! expressions) and `calls` (calls, in the callee's own module).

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

mod calls;
mod context;
mod dep;
mod machine;
mod sites;

use context::anonymous_functions;
use dep::Dep;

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
