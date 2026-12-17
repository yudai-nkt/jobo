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
use crate::cfg::Stmt;
use crate::expr::{BinOp, Expr, ExprKind, Pattern, UnOp};
use crate::value::{OutputItem, Value};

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
        | Value::Output(OutputItem::Intent { key, add, suppress }) => {
            Some((*key, *add, *suppress))
        }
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
