//! What is known at compile time (Rule 7.10): an evaluator of pure
//! expressions over the IR, given what is known of the locals.
//!
//! The analyses of Rules 5.17 and 7.27 use it to learn the durations
//! and loop bounds a behavior has at each of its uses. It computes what
//! the interpreter computes: every arithmetic operator through
//! [`crate::arith`], which the interpreter and sema's evaluator share;
//! comparisons, sets and key intents as `jobo-interp`'s `unary` and
//! `binary` do. Anything that reads the run (shared state, host state,
//! `self`), changes it (claims, taps, writes) or may not end (`while`)
//! makes the whole evaluation unknown.

use crate::Program;
use crate::arith;
use crate::bounds::{children, stmt_expr};
use crate::cfg::{Behavior, Outcome, Stmt, Subject, Term};
use crate::expr::{BinOp, Expr, ExprKind, Function, Pattern, UnOp};
use crate::value::{BehaviorValue, OutputItem, Value};

/// What is known of each local slot.
pub type Env = Vec<Option<Value>>;

/// Steps one evaluation may take.
const FUEL: u32 = 100_000;
/// Calls one evaluation may nest.
const DEPTH: u32 = 64;

/// The value of `e`, given what `env` knows of the locals; `None` if
/// it is not known at compile time, or takes too long to find.
pub fn evaluate(p: &Program, e: &Expr, env: &[Option<Value>]) -> Option<Value> {
    let mut m = Machine {
        p,
        fuel: FUEL,
        depth: 0,
    };
    let mut env = env.to_vec();
    match m.expr(e, &mut env) {
        Ok(v) | Err(Stop::Return(v)) => Some(v),
        Err(Stop::Unknown) => None,
    }
}

/// The integer a value is.
pub(crate) fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Int(i) => Some(i64::from(*i)),
        _ => None,
    }
}

/// The duration a value is, in µs.
pub(crate) fn micros(v: &Value) -> Option<i64> {
    match v {
        Value::Duration(d) => Some(i64::try_from(*d).unwrap_or(i64::MAX)),
        _ => None,
    }
}

enum Stop {
    Unknown,
    Return(Value),
}

type Eval = Result<Value, Stop>;

struct Machine<'p> {
    p: &'p Program,
    fuel: u32,
    depth: u32,
}

fn set(slot: u32, v: Value, env: &mut Env) {
    let i = slot as usize;
    if env.len() <= i {
        env.resize(i + 1, None);
    }
    env[i] = Some(v);
}

/// A host key, a modifier, a key intent, or an output item that is one,
/// as a key intent: its key, adds and suppresses.
fn intent_of(v: &Value) -> Option<(Option<u8>, u8, u8)> {
    match v {
        Value::HostKey(k) => Some((Some(*k), 0, 0)),
        Value::Modifier(m) => Some((None, 1 << m, 0)),
        Value::Intent { key, add, suppress }
        | Value::Output(OutputItem::Intent { key, add, suppress }) => Some((*key, *add, *suppress)),
        _ => None,
    }
}

/// A set of modifiers as bits.
fn modifier_bits(v: &Value) -> Option<u8> {
    let Value::Set(ms) = v else { return None };
    ms.iter().try_fold(0u8, |bits, m| match m {
        Value::Modifier(m) => Some(bits | 1 << m),
        _ => None,
    })
}

fn sorted(mut vs: Vec<Value>) -> Value {
    vs.sort();
    vs.dedup();
    Value::Set(vs)
}

impl Machine<'_> {
    fn tick(&mut self) -> Result<(), Stop> {
        if self.fuel == 0 {
            return Err(Stop::Unknown);
        }
        self.fuel -= 1;
        Ok(())
    }

    fn all(&mut self, es: &[Expr], env: &mut Env) -> Result<Vec<Value>, Stop> {
        es.iter().map(|x| self.expr(x, env)).collect()
    }

    fn expr(&mut self, e: &Expr, env: &mut Env) -> Eval {
        self.tick()?;
        Ok(match &e.kind {
            ExprKind::Const(v) => v.clone(),
            ExprKind::Local(j) => env
                .get(*j as usize)
                .cloned()
                .flatten()
                .ok_or(Stop::Unknown)?,
            ExprKind::Call { func, args } => {
                let args = self.all(args, env)?;
                self.call(*func, args)?
            }
            ExprKind::CallValue { callee, args } => {
                let Value::Function(f) = self.expr(callee, env)? else {
                    return Err(Stop::Unknown);
                };
                let args = self.all(args, env)?;
                self.call(f, args)?
            }
            ExprKind::Unary(op, x) => {
                let v = self.expr(x, env)?;
                match (op, v) {
                    (UnOp::Neg, Value::Int(n)) => Value::Int(arith::neg(n)),
                    (UnOp::Not, Value::Bool(b)) => Value::Bool(!b),
                    (UnOp::Size, Value::Set(vs)) => {
                        Value::Int(i32::try_from(vs.len()).unwrap_or(i32::MAX))
                    }
                    // Keys are the first input sources.
                    (UnOp::SourceOfKey, Value::Key(k)) => Value::Source(k),
                    _ => return Err(Stop::Unknown),
                }
            }
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r, env)?,
            ExprKind::Field(x, i) => match self.expr(x, env)? {
                Value::Record(_, vs) => vs.get(*i as usize).cloned().ok_or(Stop::Unknown)?,
                _ => return Err(Stop::Unknown),
            },
            ExprKind::Record(t, es) => Value::Record(*t, self.all(es, env)?),
            ExprKind::Variant(t, v, es) => Value::Variant(*t, *v, self.all(es, env)?),
            ExprKind::Set(es) => sorted(self.all(es, env)?),
            ExprKind::If(c, t, o) => match self.expr(c, env)? {
                Value::Bool(true) => self.expr(t, env)?,
                Value::Bool(false) => self.expr(o, env)?,
                _ => return Err(Stop::Unknown),
            },
            ExprKind::Match(head, arms) => {
                let v = self.expr(head, env)?;
                for arm in arms {
                    if !self.matches(&arm.pattern, &v, env) {
                        continue;
                    }
                    if let Some(g) = &arm.guard {
                        match self.expr(g, env)? {
                            Value::Bool(true) => {}
                            Value::Bool(false) => continue,
                            _ => return Err(Stop::Unknown),
                        }
                    }
                    return self.expr(&arm.body, env);
                }
                return Err(Stop::Unknown);
            }
            ExprKind::Block(stmts, tail) => {
                for s in stmts {
                    self.stmt(s, env)?;
                }
                match tail {
                    Some(t) => self.expr(t, env)?,
                    None => Value::Unit,
                }
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                let (Value::Int(a), Value::Int(b)) = (self.expr(start, env)?, self.expr(end, env)?)
                else {
                    return Err(Stop::Unknown);
                };
                for i in a..b {
                    self.tick()?;
                    set(*var, Value::Int(i), env);
                    self.expr(body, env)?;
                }
                Value::Unit
            }
            // A set's elements are sorted, which is their type's order.
            ExprKind::ForIn {
                var, set: s, body, ..
            } => {
                let Value::Set(vs) = self.expr(s, env)? else {
                    return Err(Stop::Unknown);
                };
                for v in vs {
                    self.tick()?;
                    set(*var, v, env);
                    self.expr(body, env)?;
                }
                Value::Unit
            }
            ExprKind::Coerce(kind, x) => self.expr(x, env)?.coerced(*kind),
            ExprKind::Intent { key, add, suppress } => {
                let key = match self.expr(key, env)? {
                    Value::Option(None) => None,
                    Value::Option(Some(k)) => match *k {
                        Value::HostKey(k) => Some(k),
                        _ => return Err(Stop::Unknown),
                    },
                    _ => return Err(Stop::Unknown),
                };
                let add = modifier_bits(&self.expr(add, env)?).ok_or(Stop::Unknown)?;
                let suppress = modifier_bits(&self.expr(suppress, env)?).ok_or(Stop::Unknown)?;
                // The addition wins (Rule 3.12).
                Value::Intent {
                    key,
                    add,
                    suppress: suppress & !add,
                }
            }
            ExprKind::Return(x) => return Err(Stop::Return(self.expr(x, env)?)),
            ExprKind::While(..)
            | ExprKind::Host(_)
            | ExprKind::Behavior { .. }
            | ExprKind::SelfSource
            | ExprKind::State(_)
            | ExprKind::BaseValue(_) => return Err(Stop::Unknown),
        })
    }

    fn stmt(&mut self, s: &Stmt, env: &mut Env) -> Result<(), Stop> {
        match s {
            Stmt::Let(slot, x) | Stmt::Assign(slot, x) => {
                let v = self.expr(x, env)?;
                set(*slot, v, env);
            }
            Stmt::Eval(x) => {
                self.expr(x, env)?;
            }
            Stmt::Claim(_)
            | Stmt::End(_)
            | Stmt::Tap(_)
            | Stmt::Take
            | Stmt::Write(..)
            | Stmt::Scoped(..)
            | Stmt::ScopedAdd(..) => return Err(Stop::Unknown),
        }
        Ok(())
    }

    fn call(&mut self, f: u32, args: Vec<Value>) -> Eval {
        let func = self.p.functions.get(f as usize).ok_or(Stop::Unknown)?;
        if self.depth >= DEPTH {
            return Err(Stop::Unknown);
        }
        let mut env: Env = args.into_iter().map(Some).collect();
        env.resize(env.len().max(func.local_types.len()), None);
        self.depth += 1;
        let v = self.expr(&func.body, &mut env);
        self.depth -= 1;
        match v {
            Ok(v) | Err(Stop::Return(v)) => Ok(v),
            Err(Stop::Unknown) => Err(Stop::Unknown),
        }
    }

    fn binary(&mut self, op: BinOp, l: &Expr, r: &Expr, env: &mut Env) -> Eval {
        use BinOp::*;
        // `or` and `and` evaluate their right side only when needed.
        if matches!(op, Or | And) {
            let Value::Bool(a) = self.expr(l, env)? else {
                return Err(Stop::Unknown);
            };
            if a == (op == Or) {
                return Ok(Value::Bool(a));
            }
            return match self.expr(r, env)? {
                Value::Bool(b) => Ok(Value::Bool(b)),
                _ => Err(Stop::Unknown),
            };
        }
        let (a, b) = (self.expr(l, env)?, self.expr(r, env)?);
        Ok(match (op, &a, &b) {
            (Eq, _, _) => Value::Bool(a == b),
            (Ne, _, _) => Value::Bool(a != b),
            (Lt | Le | Gt | Ge, Value::Int(_), Value::Int(_))
            | (Lt | Le | Gt | Ge, Value::Duration(_), Value::Duration(_)) => {
                let o = a.cmp(&b);
                Value::Bool(match op {
                    Lt => o.is_lt(),
                    Le => o.is_le(),
                    Gt => o.is_gt(),
                    _ => o.is_ge(),
                })
            }
            (In, _, Value::Set(vs)) => Value::Bool(vs.contains(&a)),
            (Union, Value::Set(x), Value::Set(y)) => sorted(x.iter().chain(y).cloned().collect()),
            (Inter, Value::Set(x), Value::Set(y)) => {
                Value::Set(x.iter().filter(|v| y.contains(v)).cloned().collect())
            }
            (Sub, Value::Set(x), Value::Set(y)) => {
                Value::Set(x.iter().filter(|v| !y.contains(v)).cloned().collect())
            }
            (Add | Sub | Mul | Div | Rem, Value::Int(x), Value::Int(y)) => Value::Int(match op {
                Add => arith::add(*x, *y),
                Sub => arith::sub(*x, *y),
                Mul => arith::mul(*x, *y),
                Div => arith::div(*x, *y),
                _ => arith::rem(*x, *y),
            }),
            (Add, Value::Duration(x), Value::Duration(y)) => {
                Value::Duration(arith::duration_add(*x, *y))
            }
            (Sub, Value::Duration(x), Value::Duration(y)) => {
                Value::Duration(arith::duration_sub(*x, *y))
            }
            (Mul, Value::Duration(d), Value::Int(n)) | (Mul, Value::Int(n), Value::Duration(d)) => {
                Value::Duration(arith::duration_mul(*d, *n))
            }
            // Key intents (Rule 3.12): the right key, the union of adds
            // and of suppresses, the addition winning.
            (Add, _, _) => {
                let (Some((kx, ax, sx)), Some((ky, ay, sy))) = (intent_of(&a), intent_of(&b))
                else {
                    return Err(Stop::Unknown);
                };
                let add = ax | ay;
                Value::Intent {
                    key: ky.or(kx),
                    add,
                    suppress: (sx | sy) & !add,
                }
            }
            _ => return Err(Stop::Unknown),
        })
    }

    /// Whether `v` matches `pat`, binding its variables in `env`.
    fn matches(&self, pat: &Pattern, v: &Value, env: &mut Env) -> bool {
        match (pat, v) {
            (Pattern::Wild, _) => true,
            (Pattern::Bind(slot), _) => {
                set(*slot, v.clone(), env);
                true
            }
            (Pattern::Value(_, x), _) => x == v,
            (Pattern::Variant(t, var, ps), Value::Variant(t2, var2, vs)) => {
                t == t2 && var == var2 && self.all_match(ps, vs, env)
            }
            (Pattern::Record(t, ps), Value::Record(t2, vs)) => {
                t == t2 && self.all_match(ps, vs, env)
            }
            (Pattern::Some(q), Value::Option(Some(x))) => self.matches(q, x, env),
            (Pattern::None, Value::Option(None)) => true,
            (Pattern::SourceKey(k), Value::Source(s)) => k == s,
            (Pattern::SourceOfKey(q), Value::Source(s)) if *s < self.p.keys => {
                self.matches(q, &Value::Key(*s), env)
            }
            (Pattern::Or(ps), _) => ps.iter().any(|q| self.matches(q, v, env)),
            _ => false,
        }
    }

    fn all_match(&self, ps: &[Pattern], vs: &[Value], env: &mut Env) -> bool {
        ps.len() == vs.len() && ps.iter().zip(vs).all(|(q, x)| self.matches(q, x, env))
    }
}

/// How many distinct sets of arguments a behavior or a function is
/// followed with; past it, its sets are merged into one.
const CAP: usize = 64;

/// The uses of each behavior and function, followed through the
/// program (Rule 7.10): an argument handed on from a parameter is known
/// wherever that parameter is.
pub(crate) struct Uses {
    /// Per behavior: each distinct set of arguments it is made with.
    pub behaviors: Vec<Vec<Env>>,
    /// Per function: each distinct set of arguments it is called with.
    pub functions: Vec<Vec<Env>>,
    /// Every construction reached: its site (`None` for a value in a
    /// constant or a state's initial value), the behavior, the arguments.
    pub constructions: Vec<(Option<u32>, u32, Env)>,
}

#[derive(Clone, Copy)]
enum Ctx {
    Behavior(u32),
    Function(u32),
    Binding(u32),
}

/// What a body reads its locals from: its statements, its expressions
/// outside them, and the patterns that bind.
struct Body<'p> {
    params: u32,
    locals: usize,
    stmts: Vec<&'p Stmt>,
    exprs: Vec<&'p Expr>,
    patterns: Vec<&'p Pattern>,
}

fn behavior_body(b: &Behavior) -> Body<'_> {
    let mut body = Body {
        params: b.params,
        locals: b.local_types.len(),
        stmts: Vec::new(),
        exprs: Vec::new(),
        patterns: Vec::new(),
    };
    for block in &b.blocks {
        body.stmts.extend(&block.stmts);
        match &block.term {
            Term::If(c, _, _) => body.exprs.push(c),
            Term::Become { target, .. } => body.exprs.push(target),
            Term::Match(head, arms) => {
                body.exprs.push(head);
                for (pat, guard, _) in arms {
                    body.patterns.push(pat);
                    body.exprs.extend(guard.as_ref());
                }
            }
            Term::Wait {
                outcomes, timeout, ..
            } => {
                for arm in outcomes {
                    if let Outcome::Press(s) | Outcome::Release(s) = &arm.outcome
                        && let Subject::Other(Some(p))
                        | Subject::Deferred(Some(p))
                        | Subject::Source(p) = s
                    {
                        body.patterns.push(p);
                    }
                    body.exprs.extend(arm.guard.as_ref());
                }
                if let Some(t) = timeout {
                    body.exprs.push(&t.duration);
                    body.exprs.extend(t.guard.as_ref());
                }
            }
            Term::Goto(_) | Term::Finish | Term::Bootloader | Term::Reset => {}
        }
    }
    body
}

fn function_body(f: &Function) -> Body<'_> {
    Body {
        params: f.params,
        locals: f.local_types.len(),
        stmts: Vec::new(),
        exprs: vec![&f.body],
        patterns: Vec::new(),
    }
}

/// Every expression of `body`, nested ones included.
fn every_expr<'p>(body: &Body<'p>) -> Vec<&'p Expr> {
    let mut todo: Vec<&Expr> = body.exprs.clone();
    todo.extend(body.stmts.iter().filter_map(|s| stmt_expr(s)));
    let mut all = Vec::new();
    while let Some(e) = todo.pop() {
        all.push(e);
        children(e, &mut todo);
    }
    all
}

fn mark(slot: u32, other: &mut [bool]) {
    if let Some(x) = other.get_mut(slot as usize) {
        *x = true;
    }
}

/// Notes the value a `let` or an assignment writes.
fn write<'e>(s: &'e Stmt, writes: &mut [Vec<&'e Expr>]) {
    if let Stmt::Let(slot, e) | Stmt::Assign(slot, e) = s
        && let Some(w) = writes.get_mut(*slot as usize)
    {
        w.push(e);
    }
}

/// Marks the slots `p` binds.
fn bound(p: &Pattern, other: &mut [bool]) {
    match p {
        Pattern::Bind(slot) => mark(*slot, other),
        Pattern::Variant(_, _, ps) | Pattern::Record(_, ps) | Pattern::Or(ps) => {
            ps.iter().for_each(|q| bound(q, other));
        }
        Pattern::Some(q) | Pattern::SourceOfKey(q) => bound(q, other),
        Pattern::Wild | Pattern::Value(..) | Pattern::None | Pattern::SourceKey(_) => {}
    }
}

/// The locals of `body` known at compile time, given `args`: each
/// parameter as given, and each other local whose every write, a `let`
/// or an assignment anywhere in the body, is one value known from the
/// others. A local bound by a pattern or a `for` is unknown. Since every
/// local is written before it is read, a local whose every write is the
/// same value holds that value wherever it is read.
fn known_locals_of<'e>(
    p: &Program,
    body: &Body<'e>,
    all: &[&'e Expr],
    args: &[Option<Value>],
) -> Env {
    let params = body.params as usize;
    let n = body.locals.max(params);
    let mut env = args.to_vec();
    env.resize(params, None);
    env.resize(n, None);
    let mut writes: Vec<Vec<&Expr>> = vec![Vec::new(); n];
    let mut other = vec![false; n];
    for s in &body.stmts {
        write(s, &mut writes);
    }
    for q in &body.patterns {
        bound(q, &mut other);
    }
    for e in all {
        match &e.kind {
            ExprKind::Block(stmts, _) => stmts.iter().for_each(|s| write(s, &mut writes)),
            ExprKind::For { var, .. } | ExprKind::ForIn { var, .. } => mark(*var, &mut other),
            ExprKind::Match(_, arms) => arms.iter().for_each(|a| bound(&a.pattern, &mut other)),
            _ => {}
        }
    }
    // A value can follow from another local's, so until nothing changes.
    let mut changed = true;
    while changed {
        changed = false;
        for slot in params..n {
            if env[slot].is_some() || other[slot] || writes[slot].is_empty() {
                continue;
            }
            let first = evaluate(p, writes[slot][0], &env);
            if first.is_some() && writes[slot].iter().all(|w| evaluate(p, w, &env) == first) {
                env[slot] = first;
                changed = true;
            }
        }
    }
    env
}

/// The locals of behavior `b` known when it is made with `args`.
pub(crate) fn behavior_locals(p: &Program, b: &Behavior, args: &[Option<Value>]) -> Env {
    let body = behavior_body(b);
    let all = every_expr(&body);
    known_locals_of(p, &body, &all, args)
}

/// Each argument set merged into one: an argument is kept where every
/// set agrees.
fn merge(a: &Env, b: &Env) -> Env {
    let n = a.len().max(b.len());
    (0..n)
        .map(
            |i| match (a.get(i).cloned().flatten(), b.get(i).cloned().flatten()) {
                (Some(x), Some(y)) if x == y => Some(x),
                _ => None,
            },
        )
        .collect()
}

/// Adds `env` to `list`; the set to follow, if it is new.
fn add(list: &mut Vec<Env>, merged: &mut bool, env: Env) -> Option<Env> {
    if *merged {
        let m = merge(&list[0], &env);
        if m == list[0] {
            return None;
        }
        list[0] = m.clone();
        return Some(m);
    }
    if list.contains(&env) {
        return None;
    }
    if list.len() < CAP {
        list.push(env.clone());
        return Some(env);
    }
    let m = list.iter().fold(env, |m, e| merge(&m, e));
    *list = vec![m.clone()];
    *merged = true;
    Some(m)
}

struct Follow<'p> {
    p: &'p Program,
    uses: Uses,
    merged_b: Vec<bool>,
    merged_f: Vec<bool>,
    work: Vec<(Ctx, Env)>,
    /// The functions whose value is taken, which a call of an unknown
    /// function value may call.
    taken: Vec<u32>,
}

impl Follow<'_> {
    fn behavior(&mut self, site: Option<u32>, id: u32, args: Env) {
        self.uses.constructions.push((site, id, args.clone()));
        let i = id as usize;
        if let (Some(list), Some(m)) = (self.uses.behaviors.get_mut(i), self.merged_b.get_mut(i))
            && let Some(env) = add(list, m, args)
        {
            self.work.push((Ctx::Behavior(id), env));
        }
    }

    fn function(&mut self, f: u32, args: Env) {
        let i = f as usize;
        if let (Some(list), Some(m)) = (self.uses.functions.get_mut(i), self.merged_f.get_mut(i))
            && let Some(env) = add(list, m, args)
        {
            self.work.push((Ctx::Function(f), env));
        }
    }

    /// The behaviors a compile-time value holds.
    fn value(&mut self, v: &Value) {
        let mut todo = vec![v];
        while let Some(v) = todo.pop() {
            match v {
                Value::Behavior(BehaviorValue::Decl { id, args }) => {
                    self.behavior(None, *id, args.iter().cloned().map(Some).collect());
                    todo.extend(args);
                }
                Value::Record(_, vs) | Value::Variant(_, _, vs) | Value::Set(vs) => todo.extend(vs),
                Value::Option(Some(x)) => todo.push(x),
                _ => {}
            }
        }
    }

    fn run(&mut self, ctx: Ctx, args: Env) {
        let p = self.p;
        let body = match ctx {
            Ctx::Behavior(id) => match p.behaviors.get(id as usize) {
                Some(b) => behavior_body(b),
                None => return,
            },
            Ctx::Function(f) => match p.functions.get(f as usize) {
                Some(func) => function_body(func),
                None => return,
            },
            Ctx::Binding(i) => match p.bindings.get(i as usize) {
                Some(func) => function_body(func),
                None => return,
            },
        };
        let all = every_expr(&body);
        let env = known_locals_of(p, &body, &all, &args);
        let eval = |es: &[Expr]| -> Env { es.iter().map(|a| evaluate(p, a, &env)).collect() };
        for e in all {
            match &e.kind {
                ExprKind::Behavior { id, args, site } => {
                    self.behavior(Some(*site), *id, eval(args))
                }
                ExprKind::Call { func, args } => self.function(*func, eval(args)),
                ExprKind::CallValue { callee, args } => match evaluate(p, callee, &env) {
                    Some(Value::Function(f)) => self.function(f, eval(args)),
                    _ => {
                        let args = eval(args);
                        for f in self.taken.clone() {
                            self.function(f, args.clone());
                        }
                    }
                },
                ExprKind::Const(v) => self.value(v),
                _ => {}
            }
        }
    }
}

/// The functions whose value is taken somewhere in the program: those
/// a call of a function value not known at compile time may call.
pub(crate) fn taken(p: &Program) -> Vec<u32> {
    let mut taken = Vec::new();
    let mut bodies: Vec<Body<'_>> = p.behaviors.iter().map(behavior_body).collect();
    bodies.extend(p.functions.iter().chain(&p.bindings).map(function_body));
    let mut values: Vec<&Value> = p.states.iter().collect();
    for body in &bodies {
        for e in every_expr(body) {
            if let ExprKind::Const(v) = &e.kind {
                values.push(v);
            }
        }
    }
    while let Some(v) = values.pop() {
        match v {
            Value::Function(f) => {
                if !taken.contains(f) {
                    taken.push(*f);
                }
            }
            Value::Behavior(BehaviorValue::Decl { args: vs, .. })
            | Value::Record(_, vs)
            | Value::Variant(_, _, vs)
            | Value::Set(vs) => values.extend(vs),
            Value::Option(Some(x)) => values.push(x),
            _ => {}
        }
    }
    taken
}

/// Follows every use from the program's roots: the keymap, the
/// bindings, and the behavior values of states' initial values. Nothing
/// calls the keymap (Rule 10.12), so its parameters are unknown; a
/// function or behavior that no root reaches never runs.
pub(crate) fn uses(p: &Program) -> Uses {
    let taken = taken(p);
    let mut f = Follow {
        p,
        uses: Uses {
            behaviors: vec![Vec::new(); p.behaviors.len()],
            functions: vec![Vec::new(); p.functions.len()],
            constructions: Vec::new(),
        },
        merged_b: vec![false; p.behaviors.len()],
        merged_f: vec![false; p.functions.len()],
        work: Vec::new(),
        taken,
    };
    f.function(p.keymap, Vec::new());
    for i in 0..p.bindings.len() {
        f.work.push((Ctx::Binding(i as u32), Vec::new()));
    }
    for v in &p.states {
        f.value(v);
    }
    while let Some((ctx, env)) = f.work.pop() {
        f.run(ctx, env);
    }
    f.uses
}
