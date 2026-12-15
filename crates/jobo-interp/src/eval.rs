//! Evaluating expressions: a walk over the tree. Expressions never wait.

use jobo_ir::{
    BehaviorValue, BinOp, CoerceKind, Expr, ExprKind, HostRead, OutputItem, Pattern, Program, Stmt,
    UnOp, Value, arith,
};
use jobo_runtime::{HostState, Item};

use crate::fault::{Fault, First};

/// What evaluation passes up: `return` leaves the function.
pub(crate) enum Flow {
    Return(Value),
}

/// What a behavior's code does to its activation (Rules 3.13, 3.15,
/// 5.5): it belongs to the reaction, so a function the behavior calls
/// does it too.
pub(crate) trait Act {
    fn claim(&mut self, item: Item);
    fn end(&mut self, item: Item);
    fn tap(&mut self, item: Item);
    fn take(&mut self);
    /// What shared state variable `var` reads (Rules 6.7, 8.8).
    fn read(&self, var: u32) -> Value;
    fn base(&self, var: u32) -> Value;
    fn write(&mut self, var: u32, v: Value);
    fn scoped(&mut self, var: u32, v: Value);
    /// A scoped add to `var` (Rule 8.8).
    fn add(&mut self, var: u32, v: Value);
}

/// Shared state as the keymap and the indicator bindings see it: read
/// only, given by the language (Rules 3.8, 4.25, 6.5).
pub(crate) trait View {
    fn read(&self, var: u32) -> Value;
    fn base(&self, var: u32) -> Value;
}

/// Shared state as words, read as values of the program's types.
pub(crate) struct Words<'a, 'b> {
    pub program: &'a Program,
    pub state: &'a jobo_runtime::State<'b>,
}

impl View for Words<'_, '_> {
    fn read(&self, var: u32) -> Value {
        let t = self.program.state_types[var as usize];
        let mut w = vec![0; self.program.words(t) as usize];
        self.state.read(var, &mut w);
        self.program.decode(&w, t).unwrap_or(Value::Unit)
    }

    fn base(&self, var: u32) -> Value {
        let t = self.program.state_types[var as usize];
        self.program
            .decode(self.state.base(var), t)
            .unwrap_or(Value::Unit)
    }
}

/// `v`, a value of shared state variable `var`, as words.
pub(crate) fn state_words(program: &Program, var: u32, v: &Value) -> Vec<u32> {
    let mut w = Vec::new();
    program.encode(v, program.state_types[var as usize], &mut w);
    w
}

/// Where an expression is evaluated: the program, the frame's locals,
/// host state, the activation's own input source, and the reaction it
/// runs in (`None` for a keymap, an indicator's binding or a wait's
/// guard), or else the view of shared state it is given.
pub(crate) struct Env<'a> {
    pub program: &'a Program,
    pub locals: &'a mut Vec<Value>,
    pub host: HostState,
    pub source: Option<u16>,
    pub fault: &'a First,
    pub act: Option<&'a mut dyn Act>,
    pub view: Option<&'a dyn View>,
}

/// Calls function `func` of `program` with `args`.
pub fn call(program: &Program, func: u32, args: Vec<Value>) -> Result<Value, Fault> {
    let first = First::default();
    let v = call_with(
        program,
        func,
        args,
        HostState::default(),
        &first,
        None,
        None,
    );
    match first.get() {
        Some(f) => Err(f),
        None => Ok(v),
    }
}

pub(crate) fn call_with(
    program: &Program,
    func: u32,
    args: Vec<Value>,
    host: HostState,
    fault: &First,
    act: Option<&mut (dyn Act + '_)>,
    view: Option<&dyn View>,
) -> Value {
    let Some(f) = program.functions.get(func as usize) else {
        fault.record(Fault::Callable);
        return Value::Unit;
    };
    let mut locals = vec![Value::Unit; (f.locals as usize).max(args.len())];
    for (i, a) in args.into_iter().enumerate() {
        locals[i] = a;
    }
    let mut env = Env {
        program,
        locals: &mut locals,
        host,
        source: None,
        fault,
        // `&mut` is invariant in what it points to, so the trait object's
        // lifetime (the caller's) does not shorten to this `Env`'s by
        // itself; the cast is a coercion site that shortens it.
        act: act.map(|a| a as &mut dyn Act),
        view,
    };
    match env.eval(&f.body) {
        Ok(v) | Err(Flow::Return(v)) => v,
    }
}

/// `v` with host keys and modifiers as the key intents they stand for,
/// and outputs as what they hold, for equality (Rule 7.12).
pub(crate) fn normal(v: &Value) -> Value {
    match v {
        Value::HostKey(k) => Value::Intent {
            key: Some(*k),
            add: 0,
            suppress: 0,
        },
        Value::Modifier(m) => Value::Intent {
            key: None,
            add: 1 << m,
            suppress: 0,
        },
        Value::Output(OutputItem::Intent { key, add, suppress }) => Value::Intent {
            key: *key,
            add: *add,
            suppress: *suppress,
        },
        Value::Output(OutputItem::Consumer(c)) => Value::Consumer(*c),
        Value::Variant(t, i, vs) => Value::Variant(*t, *i, vs.iter().map(normal).collect()),
        Value::Record(t, vs) => Value::Record(*t, vs.iter().map(normal).collect()),
        Value::Set(vs) => set(vs.iter().map(normal).collect()),
        Value::Option(o) => Value::Option(o.as_ref().map(|x| Box::new(normal(x)))),
        other => other.clone(),
    }
}

fn set(mut vs: Vec<Value>) -> Value {
    vs.sort();
    vs.dedup();
    Value::Set(vs)
}

/// The key intent a host key, modifier, intent or output of one is.
pub(crate) fn intent_of(v: &Value) -> Option<(Option<u8>, u8, u8)> {
    match normal(v) {
        Value::Intent { key, add, suppress } => Some((key, add, suppress)),
        _ => None,
    }
}

impl Env<'_> {
    /// Records `f`; the value stands in for the one that could not be
    /// computed.
    pub(crate) fn fail(&self, f: Fault) -> Value {
        self.fault.record(f);
        Value::Unit
    }

    /// The local in slot `i`.
    fn local(&self, i: u32) -> Value {
        match self.locals.get(i as usize) {
            Some(v) => v.clone(),
            None => self.fail(Fault::Slot),
        }
    }

    /// Sets slot `i` to `v`.
    pub(crate) fn set(&mut self, i: u32, v: Value) {
        match self.locals.get_mut(i as usize) {
            Some(slot) => *slot = v,
            None => {
                self.fail(Fault::Slot);
            }
        }
    }

    /// `e`, which must be a `Bool`.
    pub(crate) fn cond(&mut self, e: &Expr) -> Result<bool, Flow> {
        Ok(match self.eval(e)? {
            Value::Bool(b) => b,
            _ => {
                self.fail(Fault::Operand);
                false
            }
        })
    }

    pub(crate) fn eval(&mut self, e: &Expr) -> Result<Value, Flow> {
        Ok(match &e.kind {
            ExprKind::Const(v) => v.clone(),
            ExprKind::Local(i) => self.local(*i),
            ExprKind::State(var) | ExprKind::BaseValue(var) => {
                let base = matches!(e.kind, ExprKind::BaseValue(_));
                match (&self.act, self.view) {
                    (Some(a), _) if base => a.base(*var),
                    (Some(a), _) => a.read(*var),
                    (None, Some(v)) if base => v.base(*var),
                    (None, Some(v)) => v.read(*var),
                    (None, None) => self.fail(Fault::NoState),
                }
            }
            ExprKind::SelfSource => match self.source {
                Some(s) => Value::Source(s),
                None => self.fail(Fault::Operand),
            },
            ExprKind::Call { func, args } => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a)?);
                }
                call_with(
                    self.program,
                    *func,
                    vals,
                    self.host,
                    self.fault,
                    self.act.as_deref_mut(),
                    self.view,
                )
            }
            ExprKind::CallValue { callee, args } => {
                let Value::Function(func) = self.eval(callee)? else {
                    return Ok(self.fail(Fault::Operand));
                };
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a)?);
                }
                call_with(
                    self.program,
                    func,
                    vals,
                    self.host,
                    self.fault,
                    self.act.as_deref_mut(),
                    self.view,
                )
            }
            ExprKind::Behavior { id, args, .. } => {
                if *id as usize >= self.program.behaviors.len() {
                    return Ok(self.fail(Fault::Callable));
                }
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a)?);
                }
                Value::Behavior(BehaviorValue::Decl {
                    id: *id,
                    args: vals,
                })
            }
            ExprKind::Unary(op, x) => {
                let v = self.eval(x)?;
                match (op, v) {
                    (UnOp::Neg, Value::Int(n)) => Value::Int(arith::neg(n)),
                    (UnOp::Not, Value::Bool(b)) => Value::Bool(!b),
                    (UnOp::Size, Value::Set(vs)) => Value::Int(vs.len() as i32),
                    (UnOp::SourceOfKey, Value::Key(k)) => Value::Source(k),
                    _ => self.fail(Fault::Operand),
                }
            }
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r)?,
            ExprKind::Field(x, i) => match self.eval(x)? {
                Value::Record(_, vs) => match vs.get(*i as usize) {
                    Some(v) => v.clone(),
                    None => self.fail(Fault::Operand),
                },
                _ => self.fail(Fault::Operand),
            },
            ExprKind::Record(t, es) => {
                let mut vs = Vec::with_capacity(es.len());
                for x in es {
                    vs.push(self.eval(x)?);
                }
                Value::Record(*t, vs)
            }
            ExprKind::Variant(t, i, es) => {
                let mut vs = Vec::with_capacity(es.len());
                for x in es {
                    vs.push(self.eval(x)?);
                }
                Value::Variant(*t, *i, vs)
            }
            ExprKind::Set(es) => {
                let mut vs = Vec::with_capacity(es.len());
                for x in es {
                    vs.push(self.eval(x)?);
                }
                set(vs)
            }
            ExprKind::If(c, t, o) => {
                if self.cond(c)? {
                    self.eval(t)?
                } else {
                    self.eval(o)?
                }
            }
            ExprKind::Match(head, arms) => {
                let v = self.eval(head)?;
                for arm in arms {
                    if self.matches(&arm.pattern, &v) {
                        let pass = match &arm.guard {
                            Some(g) => self.cond(g)?,
                            None => true,
                        };
                        if pass {
                            return self.eval(&arm.body);
                        }
                    }
                }
                Value::Unit
            }
            ExprKind::Block(stmts, tail) => {
                for s in stmts {
                    self.stmt(s)?;
                }
                match tail {
                    Some(t) => self.eval(t)?,
                    None => Value::Unit,
                }
            }
            ExprKind::While(c, body) => {
                while self.cond(c)? {
                    self.eval(body)?;
                }
                Value::Unit
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
            } => {
                let (Value::Int(s), Value::Int(t)) = (self.eval(start)?, self.eval(end)?) else {
                    return Ok(self.fail(Fault::Operand));
                };
                for i in s..t {
                    self.set(*var, Value::Int(i));
                    self.eval(body)?;
                }
                Value::Unit
            }
            ExprKind::Coerce(kind, x) => coerce(*kind, self.eval(x)?),
            ExprKind::Host(read) => Value::Bool(match read {
                HostRead::Led(l) => self.host.leds & (1 << l) != 0,
                HostRead::Suspended => self.host.suspended,
            }),
            ExprKind::Intent { key, add, suppress } => {
                let key = match self.eval(key)? {
                    Value::Option(Some(k)) => match *k {
                        Value::HostKey(k) => Some(k),
                        _ => {
                            self.fail(Fault::Operand);
                            None
                        }
                    },
                    Value::Option(None) => None,
                    _ => {
                        self.fail(Fault::Operand);
                        None
                    }
                };
                let bits = |v: Value| match v {
                    Value::Set(ms) => ms.iter().fold(0u8, |b, m| match m {
                        Value::Modifier(m) => b | (1 << m),
                        _ => b,
                    }),
                    _ => 0,
                };
                let add = bits(self.eval(add)?);
                let suppress = bits(self.eval(suppress)?);
                // The addition wins (Rule 3.12).
                Value::Intent {
                    key,
                    add,
                    suppress: suppress & !add,
                }
            }
            ExprKind::Return(x) => return Err(Flow::Return(self.eval(x)?)),
        })
    }

    pub(crate) fn stmt(&mut self, s: &Stmt) -> Result<(), Flow> {
        match s {
            Stmt::Let(i, e) | Stmt::Assign(i, e) => {
                let v = self.eval(e)?;
                self.set(*i, v);
            }
            Stmt::Eval(e) => {
                self.eval(e)?;
            }
            Stmt::Claim(e) | Stmt::End(e) | Stmt::Tap(e) => {
                let v = self.eval(e)?;
                let Some(item) = item_of(&v) else {
                    self.fail(Fault::NotItem);
                    return Ok(());
                };
                let Some(act) = self.act.as_deref_mut() else {
                    self.fail(Fault::NoReaction);
                    return Ok(());
                };
                match s {
                    Stmt::Claim(_) => act.claim(item),
                    Stmt::End(_) => act.end(item),
                    _ => act.tap(item),
                }
            }
            Stmt::Write(var, e) | Stmt::Scoped(var, e) | Stmt::ScopedAdd(var, e) => {
                let v = self.eval(e)?;
                let Some(act) = self.act.as_deref_mut() else {
                    self.fail(Fault::NoReaction);
                    return Ok(());
                };
                match s {
                    Stmt::Write(..) => act.write(*var, v),
                    Stmt::Scoped(..) => act.scoped(*var, v),
                    _ => act.add(*var, v),
                }
            }
            Stmt::Take => match self.act.as_deref_mut() {
                Some(act) => act.take(),
                None => {
                    self.fail(Fault::NoReaction);
                }
            },
        }
        Ok(())
    }

    fn binary(&mut self, op: BinOp, l: &Expr, r: &Expr) -> Result<Value, Flow> {
        if let BinOp::And | BinOp::Or = op {
            let a = self.cond(l)?;
            if a == (op == BinOp::Or) {
                return Ok(Value::Bool(a));
            }
            return Ok(Value::Bool(self.cond(r)?));
        }
        let a = self.eval(l)?;
        let b = self.eval(r)?;
        use BinOp::*;
        Ok(match (op, &a, &b) {
            (Eq, _, _) => Value::Bool(normal(&a) == normal(&b)),
            (Ne, _, _) => Value::Bool(normal(&a) != normal(&b)),
            (Lt, Value::Int(x), Value::Int(y)) => Value::Bool(x < y),
            (Le, Value::Int(x), Value::Int(y)) => Value::Bool(x <= y),
            (Gt, Value::Int(x), Value::Int(y)) => Value::Bool(x > y),
            (Ge, Value::Int(x), Value::Int(y)) => Value::Bool(x >= y),
            (Lt, Value::Duration(x), Value::Duration(y)) => Value::Bool(x < y),
            (Le, Value::Duration(x), Value::Duration(y)) => Value::Bool(x <= y),
            (Gt, Value::Duration(x), Value::Duration(y)) => Value::Bool(x > y),
            (Ge, Value::Duration(x), Value::Duration(y)) => Value::Bool(x >= y),
            (In, _, Value::Set(vs)) => {
                let x = normal(&a);
                Value::Bool(vs.iter().any(|v| normal(v) == x))
            }
            (Union, Value::Set(_), Value::Set(_)) => {
                let mut v = a.clone();
                v.union_with(&b);
                v
            }
            (Inter, Value::Set(x), Value::Set(y)) => {
                Value::Set(x.iter().filter(|v| y.contains(v)).cloned().collect())
            }
            (Sub, Value::Set(x), Value::Set(y)) => {
                Value::Set(x.iter().filter(|v| !y.contains(v)).cloned().collect())
            }
            (Add, Value::Int(x), Value::Int(y)) => Value::Int(arith::add(*x, *y)),
            (Sub, Value::Int(x), Value::Int(y)) => Value::Int(arith::sub(*x, *y)),
            (Mul, Value::Int(x), Value::Int(y)) => Value::Int(arith::mul(*x, *y)),
            (Div, Value::Int(x), Value::Int(y)) => Value::Int(arith::div(*x, *y)),
            (Rem, Value::Int(x), Value::Int(y)) => Value::Int(arith::rem(*x, *y)),
            (Add, Value::Duration(x), Value::Duration(y)) => {
                Value::Duration(arith::duration_add(*x, *y))
            }
            (Sub, Value::Duration(x), Value::Duration(y)) => {
                Value::Duration(arith::duration_sub(*x, *y))
            }
            (Mul, Value::Duration(d), Value::Int(n)) | (Mul, Value::Int(n), Value::Duration(d)) => {
                Value::Duration(arith::duration_mul(*d, *n))
            }
            // Key intents (Rule 3.12, #30): the right key, the union of
            // adds and of suppresses, the addition winning.
            (Add, _, _) => match (intent_of(&a), intent_of(&b)) {
                (Some((kx, ax, sx)), Some((ky, ay, sy))) => {
                    let add = ax | ay;
                    Value::Intent {
                        key: ky.or(kx),
                        add,
                        suppress: (sx | sy) & !add,
                    }
                }
                _ => self.fail(Fault::Operand),
            },
            _ => self.fail(Fault::Operand),
        })
    }

    /// Whether `v` matches `pat`, binding its variables.
    pub(crate) fn matches(&mut self, pat: &Pattern, v: &Value) -> bool {
        match (pat, v) {
            (Pattern::Wild, _) => true,
            (Pattern::Bind(i), _) => {
                self.set(*i, v.clone());
                true
            }
            (Pattern::Value(_, x), _) => normal(x) == normal(v),
            (Pattern::Variant(t, i, ps), Value::Variant(u, j, vs)) => {
                t == u && i == j && ps.iter().zip(vs).all(|(p, x)| self.matches(p, x))
            }
            (Pattern::Record(t, ps), Value::Record(u, vs)) => {
                t == u && ps.iter().zip(vs).all(|(p, x)| self.matches(p, x))
            }
            (Pattern::Some(p), Value::Option(Some(x))) => self.matches(p, x),
            (Pattern::None, Value::Option(None)) => true,
            (Pattern::SourceKey(k), Value::Source(s)) => k == s,
            // Sources are keys first, then encoder steps.
            (Pattern::SourceOfKey(p), Value::Source(s)) => {
                *s < self.program.keys && self.matches(p, &Value::Key(*s))
            }
            (Pattern::Or(ps), _) => ps.iter().any(|p| self.matches(p, v)),
            _ => false,
        }
    }
}

/// A coercion of Rule 7.7 (or 8.4) at run time.
pub(crate) fn coerce(kind: CoerceKind, v: Value) -> Value {
    v.coerced(kind)
}

/// The claimable item an output value stands for (Rule 3.11).
pub(crate) fn item_of(v: &Value) -> Option<Item> {
    match normal(v) {
        Value::Intent { key, add, suppress } => Some(match (key, add, suppress) {
            (Some(k), 0, 0) => Item::HostKey(k),
            (None, m, 0) if m.count_ones() == 1 => Item::Modifier(m.trailing_zeros() as u8),
            _ => Item::Intent { key, add, suppress },
        }),
        Value::Consumer(c) => Some(Item::Consumer(c)),
        _ => None,
    }
}
