//! Effects (ch. 6; Rules 6.1–6.5, 6.9, 7.14). Each function and behavior
//! has an effect list, written or inferred as the union of what its body
//! performs (Rule 6.2). Declarations are visited callees first (`graph`),
//! so the list of everything a body calls is known when it is checked.

use std::collections::{HashMap, HashSet};

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use crate::builtins::Vocab;
use crate::diag::{DiagKind, Diagnostic, Effect, EffectKind, Place};
use crate::graph;
use crate::names::{DeclId, Entity, LocalId};
use crate::program::Program;
use crate::test_blocks::Hidden;
use crate::types::Ty;
use crate::walk::{self, Node};

/// The effect kinds of Rule 6.1, one bit each, in the order of
/// [`KINDS`].
const AWAIT: u8 = 1;
const CLAIM: u8 = 1 << 1;
const READS: u8 = 1 << 2;
const WRITES: u8 = 1 << 3;
const HOST: u8 = 1 << 4;
const SYSTEM: u8 = 1 << 5;

const KINDS: [(&str, EffectKind); 6] = [
    ("await", EffectKind::Await),
    ("claim", EffectKind::Claim),
    ("reads", EffectKind::Reads),
    ("writes", EffectKind::Writes),
    ("host", EffectKind::Host),
    ("system", EffectKind::System),
];

fn kind_bit(name: &str) -> Option<u8> {
    KINDS.iter().position(|(k, _)| *k == name).map(|i| 1 << i)
}

/// The lowest kind in `bits`.
fn first_kind(bits: u8) -> EffectKind {
    KINDS[bits.trailing_zeros() as usize].1
}

/// A set of effects: kinds, and parameters of the declaration whose code
/// is being looked at, by position, each standing for the effects of its
/// argument (Rule 6.3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Effects {
    pub kinds: u8,
    pub params: Vec<u32>,
}

impl Effects {
    fn of(kinds: u8) -> Self {
        Effects {
            kinds,
            params: Vec::new(),
        }
    }

    fn param(i: u32) -> Self {
        Effects {
            kinds: 0,
            params: vec![i],
        }
    }

    fn is_empty(&self) -> bool {
        self.kinds == 0 && self.params.is_empty()
    }

    pub(crate) fn union(&mut self, other: &Effects) {
        self.kinds |= other.kinds;
        for p in &other.params {
            if !self.params.contains(p) {
                self.params.push(*p);
            }
        }
        self.params.sort_unstable();
    }

    /// The kinds of `self` not in `of`, and its first parameter not in
    /// `of`.
    fn missing(&self, of: &Effects) -> (u8, Option<u32>) {
        let param = self.params.iter().find(|p| !of.params.contains(p));
        (self.kinds & !of.kinds, param.copied())
    }
}

/// The declaration a call or a behavior value names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Callee {
    Local(DeclId),
    Imported(u32, u32),
}

/// A function a value of function type may be (Rule 7.13): a declared
/// one, or an anonymous one by its span's start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cand {
    Decl(Callee),
    Anon(u32),
}

/// The candidates of a value of function type, and the effects of what
/// it may be besides them: a parameter, or a value not followed here
/// (a field, a function's result). A call of the latter may call any
/// function passed to it.
#[derive(Debug, Default)]
struct Cands {
    list: Vec<Cand>,
    rest: Effects,
    unknown: bool,
}

/// What the guarded parameters of Rule 5.3 belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Owner {
    Item(u32),
    Anon(u32),
}

/// The guarded parameters of each imported function or behavior, by
/// module (in the importing module's table) and item: `None` when
/// unknown, which counts every function-typed parameter as guarded.
pub(crate) type ImportedGuarded<'a> = &'a dyn Fn(u32, u32) -> Option<Vec<u32>>;

/// What is known of a body's locals, for the effects of the behaviors
/// they hold (Rule 6.2, last bullet).
#[derive(Default)]
struct Scope<'a> {
    /// The declaration's parameters that hold a behavior or a function,
    /// by position.
    params: HashMap<LocalId, u32>,
    /// The values assigned to each variable.
    values: HashMap<LocalId, Vec<&'a Expr>>,
    /// For a pattern's binding, the head of its `match`.
    origins: HashMap<LocalId, &'a Expr>,
}

/// One effectful operation of a body.
struct Op {
    span: Span,
    fx: Effects,
    /// Reading host state directly: the keymap and bindings may, since
    /// the language gives it to them (Rule 6.5).
    read: bool,
}

struct Fx<'p> {
    p: &'p Program<'p>,
    /// The effect list of each function and behavior of the module,
    /// written or inferred, by item.
    lists: HashMap<u32, Effects>,
    /// For each function whose result holds a behavior: the effects of
    /// the behaviors it returns, in terms of its parameters.
    returns: HashMap<u32, Effects>,
    /// For each constant: the effects of the behaviors it holds.
    consts: HashMap<u32, Effects>,
    /// For each anonymous function, by its span's start: what a call of
    /// it performs, in terms of its own parameters (Rule 7.13).
    anon: HashMap<u32, Effects>,
    /// For each anonymous function: the effects of the behaviors and
    /// functions it returns, in terms of its own parameters.
    anon_returns: HashMap<u32, Effects>,
    /// For each function, behavior and anonymous function: the
    /// parameters whose effects a wait's guard performs, directly or by
    /// passing them on (Rule 5.3). Their arguments must only read, at
    /// each use.
    guarded: HashMap<Owner, Vec<u32>>,
    imported_guarded: ImportedGuarded<'p>,
}

/// What the effects of a module's code are, for the passes after.
pub(crate) struct Lists {
    /// The effect list of each function and behavior, by item.
    pub decls: HashMap<u32, Effects>,
    /// What a call of each anonymous function performs, by its span's
    /// start (Rule 7.13).
    pub anon: HashMap<u32, Effects>,
    /// The guarded parameters of each function and behavior, by item
    /// (Rule 5.3), for the modules that import this one.
    pub guarded: HashMap<u32, Vec<u32>>,
}

/// Checks the effects of every declaration; `imported` gives the
/// guarded parameters of imported declarations.
pub(crate) fn check(p: &Program, imported: ImportedGuarded, out: &mut Vec<Diagnostic>) -> Lists {
    let fx = run(p, imported, out);
    let guarded = fx
        .guarded
        .iter()
        .filter_map(|(o, g)| match o {
            Owner::Item(i) => Some((*i, g.clone())),
            Owner::Anon(_) => None,
        })
        .collect();
    Lists {
        decls: fx.lists,
        anon: fx.anon,
        guarded,
    }
}

/// Checks, and gives what was worked out.
fn run<'p>(p: &'p Program<'p>, imported: ImportedGuarded<'p>, out: &mut Vec<Diagnostic>) -> Fx<'p> {
    let mut fx = Fx {
        p,
        lists: HashMap::new(),
        returns: HashMap::new(),
        consts: HashMap::new(),
        anon: HashMap::new(),
        anon_returns: HashMap::new(),
        guarded: HashMap::new(),
        imported_guarded: imported,
    };
    for i in graph::post_order(&graph::references(p)) {
        let Some(d) = p.checked(i as usize) else {
            continue;
        };
        fx.anonymous(d, out);
        match &d.kind {
            DeclKind::Fn {
                params,
                effects,
                body,
                ret,
                ..
            } => {
                fx.callable(
                    i,
                    params,
                    effects.as_deref(),
                    body,
                    Some(ret.is_some()),
                    out,
                );
                // An assertion is pure, whatever its list would be
                // inferred as (Rule 6.5).
                if p.hidden(i) == Some(Hidden::Assertion) {
                    fx.pure(d, Place::Assertion, false, out);
                }
            }
            DeclKind::Behavior {
                params,
                effects,
                body,
                ..
            } => fx.callable(i, params, effects.as_deref(), body, None, out),
            DeclKind::Const { value, .. } => {
                let scope = fx.scope(&[], d);
                let e = fx.behavior_value(&scope, value, &mut HashSet::new());
                fx.consts.insert(i, e);
            }
            DeclKind::Keymap { .. } => fx.pure(d, Place::Keymap, true, out),
            DeclKind::Base { .. } | DeclKind::Layer { .. } => fx.pure(d, Place::Block, false, out),
            DeclKind::Bind { .. } => fx.pure(d, Place::Binding, true, out),
            _ => {}
        }
        after_bootloader(p, d, out);
        become_outside_behavior(d, out);
    }
    fx.guard_uses(out);
    fx
}

impl<'p> Fx<'p> {
    /// A function (`function` is whether its result type is written) or
    /// a behavior (`None`).
    fn callable(
        &mut self,
        i: u32,
        params: &[Param],
        written: Option<&[Name]>,
        body: &Block,
        function: Option<bool>,
        out: &mut Vec<Diagnostic>,
    ) {
        let p = self.p;
        let TopItem::Decl(d) = &p.module.items[i as usize] else {
            return;
        };
        returns_behavior_params(p, params, out);
        let scope = self.scope(params, d);
        let written = written.map(|names| self.written_list(&scope, params, names, function, out));
        let ops = self.perform(&scope, d, None);
        let is_fn = function.is_some();
        let guarded = guards(d, &ops, out);
        self.guarded.insert(Owner::Item(i), guarded);
        let list = match written {
            Some(w) => {
                for op in &ops {
                    let (kinds, param) = op.fx.missing(&w);
                    let banned = if is_fn { kinds & (AWAIT | SYSTEM) } else { 0 };
                    let kind = if banned != 0 {
                        DiagKind::EffectNotAllowedHere {
                            effect: first_kind(banned),
                            place: Place::Function,
                        }
                    } else if kinds != 0 {
                        DiagKind::EffectNotListed {
                            effect: Effect::Kind(first_kind(kinds)),
                        }
                    } else if let Some(param) = param {
                        DiagKind::EffectNotListed {
                            effect: Effect::Param {
                                name: params[param as usize].name.span,
                            },
                        }
                    } else {
                        continue;
                    };
                    out.push(Diagnostic::new(op.span, kind));
                }
                w
            }
            None => {
                let mut list = Effects::default();
                for op in &ops {
                    let banned = op.fx.kinds & (AWAIT | SYSTEM);
                    if is_fn && banned != 0 {
                        out.push(Diagnostic::new(
                            op.span,
                            DiagKind::EffectNotAllowedHere {
                                effect: first_kind(banned),
                                place: Place::Function,
                            },
                        ));
                    }
                    list.union(&op.fx);
                }
                if is_fn {
                    // Reported: callers are not told again.
                    list.kinds &= !(AWAIT | SYSTEM);
                }
                list
            }
        };
        self.lists.insert(i, list);
        if is_fn && self.returns_behavior(DeclId(i)) {
            let mut returned = Effects::default();
            let mut seen = HashSet::new();
            if let Some(Stmt::Expr(last)) = body.items.last().map(|it| &it.stmt) {
                returned.union(&self.behavior_value(&scope, last, &mut seen));
            }
            walk::block(body, &mut |n| {
                if let Node::Stmt(Stmt::Return(Some(e), _)) = n {
                    returned.union(&self.behavior_value(&scope, e, &mut seen));
                }
            });
            self.returns.insert(i, returned);
        }
    }

    fn returns_behavior(&self, d: DeclId) -> bool {
        match self.p.decl_ty(d) {
            Some(crate::infer::DeclTy::Callable { ret, .. }) => self.p.holds_behavior(*ret),
            _ => false,
        }
    }

    /// A written effect list (Rules 6.1, 6.3, 6.5).
    fn written_list(
        &self,
        scope: &Scope,
        params: &[Param],
        names: &[Name],
        function: Option<bool>,
        out: &mut Vec<Diagnostic>,
    ) -> Effects {
        let mut list = Effects::default();
        for n in names {
            if let Some(bit) = kind_bit(&n.text) {
                if function.is_some() && bit & (AWAIT | SYSTEM) != 0 {
                    out.push(Diagnostic::new(
                        n.span,
                        DiagKind::EffectNotAllowedHere {
                            effect: first_kind(bit),
                            place: Place::Function,
                        },
                    ));
                }
                list.kinds |= bit;
                continue;
            }
            let param = params.iter().position(|q| q.name.text == n.text);
            let holds = param.and_then(|i| {
                let l = self.p.local(&params[i].name)?;
                scope.params.get(&l).copied()
            });
            // A parameter Rule 6.3 excludes is reported at its type.
            let excluded = param.is_some_and(|i| {
                self.p
                    .local(&params[i].name)
                    .and_then(|l| self.p.typed.locals.get(&l))
                    .is_some_and(|&t| excluded(self.p, t))
            });
            match holds {
                Some(i) => list.union(&Effects::param(i)),
                None if excluded => {}
                None => out.push(Diagnostic::new(n.span, DiagKind::UnknownEffect)),
            }
        }
        list
    }

    /// What is known of the locals of declaration `d`, whose parameters
    /// are `params`.
    fn scope<'a>(&self, params: &[Param], d: &'a Decl) -> Scope<'a> {
        let p = self.p;
        let mut scope = Scope::default();
        for (i, q) in params.iter().enumerate() {
            let Some(l) = p.local(&q.name) else { continue };
            let Some(&t) = p.typed.locals.get(&l) else {
                continue;
            };
            // A parameter Rule 6.3 excludes is reported once: its
            // effects are not asked for.
            if p.holds_behavior(t) && !excluded(p, t) {
                scope.params.insert(l, i as u32);
            }
        }
        walk::decl(d, &mut |n| match n {
            Node::Stmt(Stmt::Let { name, value, .. }) => {
                if let Some(l) = p.local(name) {
                    scope.values.entry(l).or_default().push(value);
                }
            }
            Node::Stmt(Stmt::Assign { place, value, .. }) => {
                if let ExprKind::Name(name) = &place.kind
                    && let Some(l) = p.local(name)
                {
                    scope.values.entry(l).or_default().push(value);
                }
            }
            Node::Pattern {
                pattern,
                head: Some(head),
            } => walk::bindings(pattern, &mut |name| {
                if let Some(l) = p.local(name) {
                    scope.origins.insert(l, head);
                }
            }),
            _ => {}
        });
        scope
    }

    /// The effectful operations of `d`'s bodies (Rule 6.2): those of
    /// the anonymous function `within`, or, if `None`, those outside
    /// every anonymous function (an anonymous function's effects count
    /// where it is called, Rule 7.13).
    fn perform(&self, scope: &Scope, d: &Decl, within: Option<Span>) -> Vec<Op> {
        let p = self.p;
        let anons = walk::anonymous_spans(d);
        let mut ops = Vec::new();
        let mut op = |span: Span, fx: Effects, read: bool| {
            if !fx.is_empty() && walk::innermost(&anons, span) == within {
                ops.push(Op { span, fx, read });
            }
        };
        // The state variables that plain and scoped writes write: their
        // names there are no reads.
        let mut written = HashSet::new();
        walk::decl(d, &mut |n| {
            if let Node::Stmt(Stmt::Assign { place, .. } | Stmt::Scoped { place, .. }) = n
                && let Some(span) = self.state_root(place)
            {
                written.insert(span);
            }
        });
        walk::decl(d, &mut |n| match n {
            Node::Expr(e) => match &e.kind {
                ExprKind::Wait { .. } => op(e.span, Effects::of(AWAIT), false),
                // Reading shared state; the keymap and the bindings may,
                // since the language gives it to them (Rule 6.5).
                // `base_value(x)` reads through its argument.
                ExprKind::Name(_)
                    if matches!(p.entity(e.span), Entity::State(_))
                        && !written.contains(&e.span) =>
                {
                    op(e.span, Effects::of(READS), true)
                }
                ExprKind::Field { expr, .. }
                    if matches!(expr.kind, ExprKind::Name(_))
                        && p.entity(expr.span) == Entity::Vocab(Vocab::Host) =>
                {
                    op(e.span, Effects::of(HOST), true)
                }
                ExprKind::Call { callee, args } => {
                    if p.typed.actions.contains(&e.span) {
                        op(e.span, Effects::of(SYSTEM), false);
                    } else if let Some(c) = self.callee(callee) {
                        if self.is_function(c) {
                            let fx = self.call(scope, c, args, &mut HashSet::new());
                            op(e.span, fx, false);
                        }
                    } else if let Some(fx) = self.call_value(scope, callee, args) {
                        op(e.span, fx, false);
                    }
                }
                _ => {}
            },
            Node::Stmt(s) => match s {
                Stmt::Take(span) => op(*span, Effects::of(AWAIT), false),
                Stmt::Assign { place, .. } | Stmt::Scoped { place, .. }
                    if self.state_root(place).is_some() =>
                {
                    op(place.span, Effects::of(WRITES), false)
                }
                Stmt::Claim(e) | Stmt::End(e) => op(e.span, Effects::of(CLAIM), false),
                // A tap of a `Behavior` is a type error (Rule 5.11),
                // reported once: it claims nothing here.
                Stmt::Tap(e) if !matches!(p.ty_at(e.span), Some(Ty::Behavior)) => {
                    op(e.span, Effects::of(CLAIM), false)
                }
                // Outside a behavior, `become` is reported on its own
                // (Rule 6.5), not by the effects of its target.
                Stmt::Become { target: e, .. }
                    if matches!(d.kind, DeclKind::Behavior { .. }) && within.is_none() =>
                {
                    let fx = self.behavior_value(scope, e, &mut HashSet::new());
                    op(e.span, fx, false);
                }
                _ => {}
            },
            Node::Pattern { .. } => {}
        });
        ops
    }

    /// The name of the state variable that `place` writes, if it is one
    /// (`x` of `x := v` or `x.f := v`).
    fn state_root(&self, place: &Expr) -> Option<Span> {
        let mut root = place;
        while let ExprKind::Field { expr, .. } = &root.kind {
            root = expr;
        }
        match self.p.entity(root.span) {
            Entity::State(_) => Some(root.span),
            _ => None,
        }
    }

    /// The keymap, a base or layer block, or a binding: no effects. The
    /// keymap and bindings may read what the language gives them
    /// (`reads_given`, Rules 3.8, 4.25, 6.5); a block may not, since
    /// state reaches it only through the keymap (Rule 8.1).
    fn pure(&self, d: &Decl, place: Place, reads_given: bool, out: &mut Vec<Diagnostic>) {
        let scope = self.scope(&[], d);
        for op in self.perform(&scope, d, None) {
            if (op.read && reads_given) || op.fx.kinds == 0 {
                continue;
            }
            out.push(Diagnostic::new(
                op.span,
                DiagKind::EffectNotAllowedHere {
                    effect: first_kind(op.fx.kinds),
                    place,
                },
            ));
        }
    }

    fn callee(&self, callee: &Expr) -> Option<Callee> {
        match self.p.entity(callee.span) {
            Entity::Fn(d) | Entity::Behavior(d) => Some(Callee::Local(d)),
            Entity::Imported(m, i) => Some(Callee::Imported(m, i)),
            _ => None,
        }
    }

    fn decl_of(&self, c: Callee) -> Option<&'p Decl> {
        let p = self.p;
        match c {
            Callee::Local(d) => match &p.module.items[d.0 as usize] {
                TopItem::Decl(d) => Some(d),
                _ => None,
            },
            Callee::Imported(m, i) => p.table.imported[m as usize].decl(i),
        }
    }

    fn is_function(&self, c: Callee) -> bool {
        matches!(self.decl_of(c).map(|d| &d.kind), Some(DeclKind::Fn { .. }))
    }

    fn params_of(&self, c: Callee) -> &'p [Param] {
        match self.decl_of(c).map(|d| &d.kind) {
            Some(DeclKind::Fn { params, .. } | DeclKind::Behavior { params, .. }) => params,
            _ => &[],
        }
    }

    /// The effect list of a function or behavior: an imported one's is
    /// written (Rule 7.14).
    fn list_of(&self, c: Callee) -> Effects {
        match c {
            Callee::Local(d) => self.lists.get(&d.0).cloned().unwrap_or_default(),
            Callee::Imported(..) => {
                let Some(d) = self.decl_of(c) else {
                    return Effects::default();
                };
                let (params, names) = match &d.kind {
                    DeclKind::Fn {
                        params, effects, ..
                    }
                    | DeclKind::Behavior {
                        params, effects, ..
                    } => (params, effects.as_deref().unwrap_or(&[])),
                    _ => return Effects::default(),
                };
                let mut list = Effects::default();
                for n in names {
                    match kind_bit(&n.text) {
                        Some(bit) => list.kinds |= bit,
                        None => {
                            if let Some(i) = params.iter().position(|q| q.name.text == n.text) {
                                list.union(&Effects::param(i as u32));
                            }
                        }
                    }
                }
                list
            }
        }
    }

    /// `list` with each parameter replaced by the effects of its
    /// argument in `args`, as a call of `c` passes them (Rule 6.2).
    /// `seen` is the walk's, as in [`Fx::behavior_value`].
    fn substitute(
        &self,
        scope: &Scope,
        c: Callee,
        list: &Effects,
        args: &[Arg],
        seen: &mut HashSet<LocalId>,
    ) -> Effects {
        let mut fx = Effects::of(list.kinds);
        if list.params.is_empty() {
            return fx;
        }
        let given = arguments(self.params_of(c), args);
        for &i in &list.params {
            if let Some(Some(arg)) = given.get(i as usize) {
                fx.union(&self.behavior_value(scope, arg, seen));
            }
        }
        fx
    }

    /// What a call of the function `c` performs.
    fn call(&self, scope: &Scope, c: Callee, args: &[Arg], seen: &mut HashSet<LocalId>) -> Effects {
        let list = self.list_of(c);
        self.substitute(scope, c, &list, args, seen)
    }

    /// The effects of the behaviors the value of `e` can be (Rule 6.2),
    /// in terms of the parameters of `scope`'s declaration. `seen` holds
    /// the variables this walk has followed, through arguments and calls
    /// through values too: what they hold is already in its result, so
    /// one is followed once. That ends a walk through a variable assigned
    /// a value made from itself, such as `cur := hop(tap: cur)`
    /// (https://github.com/yudai-nkt/jobo/issues/97).
    fn behavior_value(&self, scope: &Scope, e: &Expr, seen: &mut HashSet<LocalId>) -> Effects {
        let p = self.p;
        if p.typed.actions.contains(&e.span) || is_action(p, e) {
            return Effects::of(SYSTEM);
        }
        let mut fx = Effects::default();
        match &e.kind {
            ExprKind::Name(n) => match p.entity(n.span) {
                Entity::Local(l) => {
                    if let Some(&i) = scope.params.get(&l) {
                        return Effects::param(i);
                    }
                    if !seen.insert(l) {
                        return fx;
                    }
                    for v in scope.values.get(&l).into_iter().flatten() {
                        fx.union(&self.behavior_value(scope, v, seen));
                    }
                    if let Some(head) = scope.origins.get(&l) {
                        fx.union(&self.behavior_value(scope, head, seen));
                    }
                }
                Entity::Const(d) => {
                    if let Some(c) = self.consts.get(&d.0) {
                        fx.union(c);
                    }
                }
                // A function used as a value (Rule 7.13): what a call of
                // it performs, and what the functions it returns do.
                Entity::Fn(d) => {
                    fx.kinds |= self.lists.get(&d.0).map_or(0, |l| l.kinds);
                    fx.kinds |= self.returns.get(&d.0).map_or(0, |r| r.kinds);
                }
                _ => {}
            },
            // As a value: what a call of it performs, and what the
            // functions it returns do; its parameters stand for what its
            // callers pass.
            ExprKind::AnonFn { .. } => {
                fx.kinds |= self.anon.get(&e.span.start).map_or(0, |a| a.kinds);
                fx.kinds |= self.anon_returns.get(&e.span.start).map_or(0, |a| a.kinds);
            }
            ExprKind::Call { callee, args } => match self.callee(callee) {
                Some(c) if self.is_function(c) => {
                    let returned = match c {
                        Callee::Local(d) => self.returns.get(&d.0).cloned().unwrap_or_default(),
                        // An imported function writes no body to look
                        // into: every argument may be returned.
                        Callee::Imported(..) => Effects {
                            kinds: 0,
                            params: (0..self.params_of(c).len() as u32).collect(),
                        },
                    };
                    fx.union(&self.substitute(scope, c, &returned, args, seen));
                }
                Some(c) => {
                    let list = self.list_of(c);
                    fx.union(&self.substitute(scope, c, &list, args, seen));
                }
                // A call through a value gives what its candidates
                // return (Rule 7.13).
                None if matches!(p.ty_at(callee.span), Some(Ty::Fn(..))) => {
                    fx.union(&self.through_value(scope, callee, args, true, seen));
                }
                // A variant, `Some`, `kb`, ...: what its parts hold.
                None => {
                    for a in args {
                        fx.union(&self.behavior_value(scope, &a.value, seen));
                    }
                }
            },
            ExprKind::Field { expr, .. } => fx.union(&self.behavior_value(scope, expr, seen)),
            ExprKind::Record { fields, .. } => {
                for (_, v) in fields {
                    fx.union(&self.behavior_value(scope, v, seen));
                }
            }
            ExprKind::Block(b) => fx.union(&self.block_value(scope, b, seen)),
            ExprKind::If {
                then, otherwise, ..
            } => {
                fx.union(&self.block_value(scope, then, seen));
                if let Some(o) = otherwise {
                    fx.union(&self.behavior_value(scope, o, seen));
                }
            }
            ExprKind::Match { body, .. } => {
                for item in &body.items {
                    match &item.kind {
                        MatchItemKind::Branch(b) => {
                            if let Stmt::Expr(v) = &b.body {
                                fx.union(&self.behavior_value(scope, v, seen));
                            }
                        }
                        MatchItemKind::Grid(g) => {
                            for cell in g.rows.iter().flatten() {
                                if let Cell::Expr(v) = cell {
                                    fx.union(&self.behavior_value(scope, v, seen));
                                }
                            }
                        }
                        MatchItemKind::Elided(_) => {}
                    }
                }
            }
            _ => {}
        }
        // An output item or key intent used as a behavior (Rule 3.7).
        if matches!(
            p.ty_at(e.span),
            Some(Ty::HostKey | Ty::Modifier | Ty::ConsumerControl | Ty::KeyIntent | Ty::Output)
        ) {
            fx.kinds |= AWAIT | CLAIM;
        }
        fx
    }

    /// What a call through a value of function type performs (Rule
    /// 7.13): the union of what its candidates do with these arguments.
    /// `None` if `callee` is no such value.
    fn call_value(&self, scope: &Scope, callee: &Expr, args: &[Arg]) -> Option<Effects> {
        if !matches!(self.p.ty_at(callee.span), Some(Ty::Fn(..))) {
            return None;
        }
        Some(self.through_value(scope, callee, args, false, &mut HashSet::new()))
    }

    /// A call through the value `callee` with `args`: what it performs,
    /// or, if `returned`, what the value it gives holds. `seen` is the
    /// walk's, as in [`Fx::behavior_value`].
    fn through_value(
        &self,
        scope: &Scope,
        callee: &Expr,
        args: &[Arg],
        returned: bool,
        seen: &mut HashSet<LocalId>,
    ) -> Effects {
        let p = self.p;
        let cands = self.candidates(scope, callee, seen);
        let mut fx = cands.rest.clone();
        if cands.unknown {
            // It may call any function passed to it.
            for a in args {
                if p.ty_at(a.value.span).is_some() && self.holds_function(&a.value) {
                    fx.union(&self.behavior_value(scope, &a.value, seen));
                }
            }
        }
        for c in cands.list {
            match c {
                Cand::Decl(c) if returned => {
                    let ret = match c {
                        Callee::Local(d) => self.returns.get(&d.0).cloned().unwrap_or_default(),
                        Callee::Imported(..) => Effects {
                            kinds: 0,
                            params: (0..self.params_of(c).len() as u32).collect(),
                        },
                    };
                    fx.union(&self.substitute(scope, c, &ret, args, seen));
                }
                Cand::Decl(c) => fx.union(&self.call(scope, c, args, seen)),
                Cand::Anon(start) => {
                    let map = if returned {
                        &self.anon_returns
                    } else {
                        &self.anon
                    };
                    let list = map.get(&start).cloned().unwrap_or_default();
                    fx.kinds |= list.kinds;
                    for &i in &list.params {
                        if let Some(a) = args.get(i as usize) {
                            fx.union(&self.behavior_value(scope, &a.value, seen));
                        }
                    }
                }
            }
        }
        fx
    }

    /// Whether the value of `e` can hold a function or a behavior.
    fn holds_function(&self, e: &Expr) -> bool {
        let p = self.p;
        p.typed
            .exprs
            .get(&e.span)
            .is_some_and(|&t| p.holds_behavior(t))
    }

    /// The functions a value of function type may be (Rule 7.13: they
    /// are known at compile time). `walked` is the effect walk's `seen`,
    /// as in [`Fx::behavior_value`], for the effects of what is not
    /// followed here.
    fn candidates(&self, scope: &Scope, e: &Expr, walked: &mut HashSet<LocalId>) -> Cands {
        let mut out = Cands::default();
        let mut seen = HashSet::new();
        let mut consts = HashSet::new();
        self.candidates_into(scope, e, &mut seen, &mut consts, walked, &mut out);
        out
    }

    fn candidates_into(
        &self,
        scope: &Scope,
        e: &Expr,
        seen: &mut HashSet<LocalId>,
        consts: &mut HashSet<u32>,
        walked: &mut HashSet<LocalId>,
        out: &mut Cands,
    ) {
        let p = self.p;
        let add = |out: &mut Cands, c: Cand| {
            if !out.list.contains(&c) {
                out.list.push(c);
            }
        };
        match &e.kind {
            ExprKind::Name(n) => match p.entity(n.span) {
                Entity::Fn(d) => add(out, Cand::Decl(Callee::Local(d))),
                Entity::Imported(m, i) => add(out, Cand::Decl(Callee::Imported(m, i))),
                Entity::Local(l) => {
                    if let Some(&i) = scope.params.get(&l) {
                        out.rest.union(&Effects::param(i));
                        out.unknown = true;
                        return;
                    }
                    if !seen.insert(l) {
                        return;
                    }
                    for v in scope.values.get(&l).into_iter().flatten() {
                        self.candidates_into(scope, v, seen, consts, walked, out);
                    }
                    if let Some(head) = scope.origins.get(&l) {
                        out.rest.union(&self.behavior_value(scope, head, walked));
                        out.unknown = true;
                    }
                }
                Entity::Const(d) => {
                    if !consts.insert(d.0) {
                        return;
                    }
                    if let TopItem::Decl(c) = &p.module.items[d.0 as usize]
                        && let DeclKind::Const { value, .. } = &c.kind
                    {
                        self.candidates_into(&Scope::default(), value, seen, consts, walked, out);
                    }
                }
                _ => {}
            },
            ExprKind::AnonFn { .. } => add(out, Cand::Anon(e.span.start)),
            ExprKind::Block(b) => {
                if let Some(Stmt::Expr(v)) = b.items.last().map(|it| &it.stmt) {
                    self.candidates_into(scope, v, seen, consts, walked, out);
                }
            }
            ExprKind::If {
                then, otherwise, ..
            } => {
                if let Some(Stmt::Expr(v)) = then.items.last().map(|it| &it.stmt) {
                    self.candidates_into(scope, v, seen, consts, walked, out);
                }
                if let Some(o) = otherwise {
                    self.candidates_into(scope, o, seen, consts, walked, out);
                }
            }
            ExprKind::Match { body, .. } => {
                for item in &body.items {
                    match &item.kind {
                        MatchItemKind::Branch(b) => {
                            if let Stmt::Expr(v) = &b.body {
                                self.candidates_into(scope, v, seen, consts, walked, out);
                            }
                        }
                        MatchItemKind::Grid(g) => {
                            for cell in g.rows.iter().flatten() {
                                if let Cell::Expr(v) = cell {
                                    self.candidates_into(scope, v, seen, consts, walked, out);
                                }
                            }
                        }
                        MatchItemKind::Elided(_) => {}
                    }
                }
            }
            // A field, a function's result, ...: not followed.
            _ => {
                out.rest.union(&self.behavior_value(scope, e, walked));
                out.unknown = true;
            }
        }
    }

    /// Checks each anonymous function of `d` as a function body (Rules
    /// 6.3, 6.5, 7.13), innermost first, and records what a call of it
    /// performs and what it returns.
    fn anonymous(&mut self, d: &Decl, out: &mut Vec<Diagnostic>) {
        let mut found: Vec<&Expr> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n
                && matches!(e.kind, ExprKind::AnonFn { .. })
            {
                found.push(e);
            }
        });
        for e in found.into_iter().rev() {
            let ExprKind::AnonFn { params, body, .. } = &e.kind else {
                continue;
            };
            returns_behavior_params(self.p, params, out);
            let scope = self.scope(params, d);
            let mut list = Effects::default();
            for op in self.perform(&scope, d, Some(e.span)) {
                let banned = op.fx.kinds & (AWAIT | SYSTEM);
                if banned != 0 {
                    out.push(Diagnostic::new(
                        op.span,
                        DiagKind::EffectNotAllowedHere {
                            effect: first_kind(banned),
                            place: Place::Function,
                        },
                    ));
                }
                let mut fx = op.fx.clone();
                fx.kinds &= !(AWAIT | SYSTEM);
                list.union(&fx);
            }
            let mut seen = HashSet::new();
            let returned = self.block_value(&scope, body, &mut seen);
            self.anon.insert(e.span.start, list);
            self.anon_returns.insert(e.span.start, returned);
        }
    }

    /// The guarded parameters of what a call names.
    fn guarded_of(&self, c: Cand) -> Vec<u32> {
        match c {
            Cand::Decl(Callee::Local(d)) => self
                .guarded
                .get(&Owner::Item(d.0))
                .cloned()
                .unwrap_or_default(),
            Cand::Anon(start) => self
                .guarded
                .get(&Owner::Anon(start))
                .cloned()
                .unwrap_or_default(),
            Cand::Decl(c @ Callee::Imported(m, i)) => {
                (self.imported_guarded)(m, i).unwrap_or_else(|| {
                    // Unknown: every function-typed parameter.
                    self.params_of(c)
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| matches!(q.ty, Some(Type::Fn { .. })))
                        .map(|(k, _)| k as u32)
                        .collect()
                })
            }
        }
    }

    /// The arguments a call in a body gives for guarded parameters.
    fn guarded_arguments<'e>(
        &self,
        scope: &Scope,
        callee: &'e Expr,
        args: &'e [Arg],
    ) -> Vec<&'e Expr> {
        let mut found = Vec::new();
        if let Some(c) = self.callee(callee) {
            let given = arguments(self.params_of(c), args);
            for g in self.guarded_of(Cand::Decl(c)) {
                if let Some(Some(arg)) = given.get(g as usize) {
                    found.push(*arg);
                }
            }
        } else if matches!(self.p.ty_at(callee.span), Some(Ty::Fn(..))) {
            // Through a value: positional arguments, for each candidate.
            for c in self.candidates(scope, callee, &mut HashSet::new()).list {
                for g in self.guarded_of(c) {
                    if let Some(a) = args.get(g as usize)
                        && !found.iter().any(|x: &&Expr| x.span == a.value.span)
                    {
                        found.push(&a.value);
                    }
                }
            }
        }
        found
    }

    /// Rule 5.3 at each use: the arguments for guarded parameters only
    /// read. A parameter passed on as such an argument is guarded too,
    /// to a fixed point, so a finding is reported at the outermost use
    /// that gives the argument, never in the library.
    fn guard_uses(&mut self, out: &mut Vec<Diagnostic>) {
        let p = self.p;
        let mut report = false;
        loop {
            let mut changed = false;
            for i in 0..p.module.items.len() {
                let Some(d) = p.checked(i) else { continue };
                let params: &[Param] = match &d.kind {
                    DeclKind::Fn { params, .. } | DeclKind::Behavior { params, .. } => params,
                    _ => &[],
                };
                let anons = walk::anonymous_spans(d);
                // The declaration's own code, then each anonymous
                // function's, each with its own parameters.
                let mut owners: Vec<(Owner, Scope, Option<Span>)> =
                    vec![(Owner::Item(i as u32), self.scope(params, d), None)];
                walk::decl(d, &mut |n| {
                    if let Node::Expr(e) = n
                        && let ExprKind::AnonFn { params, .. } = &e.kind
                    {
                        owners.push((
                            Owner::Anon(e.span.start),
                            self.scope(params, d),
                            Some(e.span),
                        ));
                    }
                });
                for (owner, scope, within) in owners {
                    let mut found: Vec<(Span, Effects)> = Vec::new();
                    walk::decl(d, &mut |n| {
                        let Node::Expr(Expr {
                            kind: ExprKind::Call { callee, args },
                            span,
                        }) = n
                        else {
                            return;
                        };
                        if walk::innermost(&anons, *span) != within {
                            return;
                        }
                        for arg in self.guarded_arguments(&scope, callee, args) {
                            let fx = self.behavior_value(&scope, arg, &mut HashSet::new());
                            found.push((arg.span, fx));
                        }
                    });
                    for (span, fx) in found {
                        if report {
                            let bad = fx.kinds & !READS;
                            if bad != 0 {
                                out.push(Diagnostic::new(
                                    span,
                                    DiagKind::EffectNotAllowedHere {
                                        effect: first_kind(bad),
                                        place: Place::Guard,
                                    },
                                ));
                            }
                        } else if !fx.params.is_empty() {
                            let mine = self.guarded.entry(owner).or_default();
                            for q in fx.params {
                                if !mine.contains(&q) {
                                    mine.push(q);
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
            if report {
                break;
            }
            if !changed {
                report = true;
            }
        }
    }

    fn block_value(&self, scope: &Scope, b: &Block, seen: &mut HashSet<LocalId>) -> Effects {
        match b.items.last().map(|it| &it.stmt) {
            Some(Stmt::Expr(v)) => self.behavior_value(scope, v, seen),
            _ => Effects::default(),
        }
    }
}

/// `bootloader(…)` or `reset()`.
fn is_action(p: &Program, e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call { callee, .. }
        if matches!(p.entity(callee.span), Entity::Vocab(Vocab::Bootloader | Vocab::Reset)))
}

/// The argument for each parameter, as Rule 11.12 matches them:
/// positional ones in order, then named ones by label.
pub(crate) fn arguments<'a>(params: &[Param], args: &'a [Arg]) -> Vec<Option<&'a Expr>> {
    let mut given = vec![None; params.len()];
    let mut next = 0;
    for a in args {
        let slot = match &a.label {
            None => {
                next += 1;
                Some(next - 1)
            }
            Some(label) => params
                .iter()
                .position(|q| q.label.as_ref().unwrap_or(&q.name).text == label.text),
        };
        if let Some(i) = slot
            && i < given.len()
            && given[i].is_none()
        {
            given[i] = Some(&a.value);
        }
    }
    given
}

/// Whether a parameter of type `t` is one Rule 6.3 excludes: of a
/// function type whose result holds a behavior.
fn excluded(p: &Program, t: crate::types::TyId) -> bool {
    matches!(p.types.get(t), Ty::Fn(_, r) if p.contains_behavior(*r))
}

/// Rule 6.3: a parameter of a function type whose result holds a
/// behavior is not allowed, since the effects of the behaviors it
/// returns could not be named.
fn returns_behavior_params(p: &Program, params: &[Param], out: &mut Vec<Diagnostic>) {
    for q in params {
        let (Some(t), Some(l)) = (&q.ty, p.local(&q.name)) else {
            continue;
        };
        let Some(&ty) = p.typed.locals.get(&l) else {
            continue;
        };
        if excluded(p, ty) {
            out.push(Diagnostic::new(
                crate::types::type_span(t),
                DiagKind::FunctionReturnsBehavior,
            ));
        }
    }
}

/// Rule 5.3: a wait's guard may read shared state and performs no other
/// effect, also through the functions it calls. One error per guard.
/// Gives the parameters whose effects a guard performs: their arguments
/// are checked at each use.
fn guards(d: &Decl, ops: &[Op], out: &mut Vec<Diagnostic>) -> Vec<u32> {
    let mut spans: Vec<Span> = Vec::new();
    walk::decl(d, &mut |n| {
        if let Node::Expr(Expr {
            kind: ExprKind::Wait { branches, .. },
            ..
        }) = n
        {
            spans.extend(
                branches
                    .iter()
                    .filter_map(|b| b.guard.as_ref().map(|g| g.span)),
            );
        }
    });
    let mut guarded: Vec<u32> = Vec::new();
    for &g in &spans {
        for op in ops {
            if g.start <= op.span.start && op.span.end <= g.end {
                for &q in &op.fx.params {
                    if !guarded.contains(&q) {
                        guarded.push(q);
                    }
                }
            }
        }
    }
    for g in spans {
        let inside = ops.iter().find(|op| {
            g.start <= op.span.start && op.span.end <= g.end && op.fx.kinds & !READS != 0
        });
        if let Some(op) = inside {
            out.push(Diagnostic::new(
                op.span,
                DiagKind::EffectNotAllowedHere {
                    effect: first_kind(op.fx.kinds & !READS),
                    place: Place::Guard,
                },
            ));
        }
    }
    guarded
}

/// Rule 6.9: no statement after `bootloader(…)` or `reset()` in its
/// block. Only the block that holds it: a statement after an `if` whose
/// branch enters the bootloader is allowed.
/// Rule 6.5: `become`, with or without `tap`, only in a behavior.
/// An anonymous function is a function, also inside a behavior.
fn become_outside_behavior(d: &Decl, out: &mut Vec<Diagnostic>) {
    let behavior = matches!(d.kind, DeclKind::Behavior { .. });
    let anons = walk::anonymous_spans(d);
    walk::decl(d, &mut |n| {
        if let Node::Stmt(s @ Stmt::Become { .. }) = n
            && (!behavior || walk::innermost(&anons, stmt_span(s)).is_some())
        {
            out.push(Diagnostic::new(
                stmt_span(s),
                DiagKind::BecomeOutsideBehavior,
            ));
        }
    });
}

fn after_bootloader(p: &Program, d: &Decl, out: &mut Vec<Diagnostic>) {
    let mut check = |b: &Block| {
        let ends = b
            .items
            .iter()
            .position(|it| matches!(&it.stmt, Stmt::Expr(e) if p.typed.actions.contains(&e.span)));
        if let Some(i) = ends
            && let Some(next) = b.items.get(i + 1)
        {
            out.push(Diagnostic::new(
                stmt_span(&next.stmt),
                DiagKind::AfterBootloader,
            ));
        }
    };
    for b in walk::blocks(d) {
        check(b);
    }
}

/// Where a statement is.
pub(crate) fn stmt_span(s: &Stmt) -> Span {
    match s {
        Stmt::Let { name, value, .. } => name.span.to(value.span),
        Stmt::Assign { place, value, .. } | Stmt::Scoped { place, value, .. } => {
            place.span.to(value.span)
        }
        Stmt::Tap(e)
        | Stmt::Become { target: e, .. }
        | Stmt::Claim(e)
        | Stmt::End(e)
        | Stmt::Expr(e) => e.span,
        Stmt::Return(_, span) | Stmt::Take(span) | Stmt::Elided(span) => *span,
    }
}

#[cfg(test)]
mod tests {
    // Tests may format; the rule (clippy.toml) is for the library.
    #![allow(clippy::disallowed_macros)]
    use super::*;
    use crate::Modules;

    const HARDWARE: &str = "import intrinsic.mcu;\n\
        board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; }; }\n\
        hardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); }; layout { K0 K1; }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\n\
        main = Firmware { hardware: Pad, keymap: keys };\n\
        behavior toh(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
          match await { release(self) => (); after(d) => (); };\n\
        }\n\
        behavior hostly() involves await, host { if host.caps_lock { match await { release(self) => (); }; }; }\n";

    /// The effects of the value of each `let` in `src`'s declarations
    /// (after `HARDWARE`), as kinds and parameter positions.
    fn let_values(src: &str) -> Vec<(u8, Vec<u32>)> {
        let module = jobo_syntax::parse_module(&format!("{HARDWARE}{src}")).tree;
        let mut found = Vec::new();
        let mut errors = Vec::new();
        crate::with_program(&module, &Modules(&[]), &mut errors, &mut |p, out| {
            let fx = run(p, &|_, _| None, out);
            for item in &p.module.items {
                let TopItem::Decl(d) = item else { continue };
                let params: &[Param] = match &d.kind {
                    DeclKind::Behavior { params, .. } | DeclKind::Fn { params, .. } => params,
                    _ => &[],
                };
                let scope = fx.scope(params, d);
                walk::decl(d, &mut |n| {
                    if let Node::Stmt(Stmt::Let { value, .. }) = n {
                        let e = fx.behavior_value(&scope, value, &mut HashSet::new());
                        found.push((e.kinds, e.params));
                    }
                });
            }
        });
        assert!(errors.is_empty(), "{errors:?}");
        found
    }

    #[test]
    fn review_focus_4_behavior_arguments_give_their_effects() {
        let src = "fn f() {\n\
              let a = toh(tap: A, hold: LCtrl, term: 200ms);\n\
              let b = toh(tap: Space, hold: hostly(), term: 200ms);\n\
              let c = toh(tap: A, hold: toh(tap: C, hold: hostly(), term: 500ms), term: 200ms);\n\
            }\n\
            keymap keys { _ => A; }\n";
        assert_eq!(
            let_values(src),
            [
                (AWAIT | CLAIM, vec![]),
                (AWAIT | CLAIM | HOST, vec![]),
                (AWAIT | CLAIM | HOST, vec![]),
            ]
        );
    }

    #[test]
    fn a_behavior_parameter_stands_for_its_argument() {
        // Inside `wrap`, `x` is its parameter 1: the name, not effects.
        let src = "behavior wrap(n: Int, x: Behavior) {\n\
              let v = toh(tap: x, hold: A, term: 1ms);\n\
              let w = toh(tap: C, hold: x, term: 1ms);\n\
            }\n\
            keymap keys { _ => A; }\n";
        assert_eq!(
            let_values(src),
            [(AWAIT | CLAIM, vec![1]), (AWAIT | CLAIM, vec![1])]
        );
    }

    #[test]
    fn tv_6_19_a_record_argument_gives_the_union_of_its_behaviors() {
        let src = "type Steps = { first: Behavior, second: Behavior, third: Behavior };\n\
            behavior dance3(steps s: Steps) involves await, s { match await { release(self) => (); }; }\n\
            fn f() { let d = dance3(steps: Steps { first: A, second: hostly(), third: bootloader() }); }\n\
            keymap keys { _ => A; }\n";
        assert_eq!(let_values(src), [(AWAIT | CLAIM | HOST | SYSTEM, vec![])]);
    }

    #[test]
    fn a_function_returning_a_behavior_gives_what_it_returns() {
        let src = "fn hrm(k: HostKey, b: Behavior) -> Behavior { toh(tap: k, hold: b, term: 200ms); }\n\
            fn f() { let h = hrm(A, hostly()); }\n\
            keymap keys { _ => A; }\n";
        assert_eq!(let_values(src), [(AWAIT | CLAIM | HOST, vec![])]);
    }
}
