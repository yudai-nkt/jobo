//! Bounds on the storage one run needs (Rule 7.27; milestone 4 plan 3):
//! the claims one activation holds at once, and the value stack and
//! nesting the interpreter reaches.
//!
//! The stack and the nesting mirror `jobo-interp`: what each expression
//! pushes while it is evaluated (`machine.rs`), what packing and
//! unpacking a behavior value take (`pack.rs`), and where a reaction,
//! the keymap and a binding start (`behavior.rs`). Each count names the
//! interpreter function it follows. A host run sized exactly from them
//! faults on any underestimate it meets, so the conformance suite checks
//! the mirror.

use std::collections::{HashMap, HashSet};

use crate::Program;
use crate::cfg::{Behavior, Outcome, Stmt, Subject, Term};
use crate::expr::{BinOp, Expr, ExprKind, Pattern, UnOp};
use crate::types::{Type, TypeId};
use crate::value::{BehaviorValue, Value};

/// The bounds of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bounds {
    /// The claims one activation holds at once, at most, counting the
    /// one a `tap` holds for an instant (Rules 3.13, 3.15, 5.17).
    pub claims: u32,
    /// The words of the value stack.
    pub stack: u32,
    /// The deepest nesting of the interpreter's evaluation: calls,
    /// expressions and patterns.
    pub depth: u32,
    /// The most report changes one timestamp can commit (Rule 7.23),
    /// saturating at `u32::MAX`.
    pub burst: u32,
}

/// A `for` loop that can begin claims, whose bounds the analysis cannot
/// evaluate: a bound that depends on more than constants and the
/// arguments its callers give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForBound;

/// The bounds of `p`.
pub fn bounds(p: &Program) -> Result<Bounds, ForBound> {
    let mut a = Analysis::new(p, false);
    let claims = a.claims()?;
    Ok(Bounds {
        claims,
        burst: crate::burst::burst(p, claims),
        ..need_only(p)
    })
}

/// The stack and nesting of `p`, without claims.
pub(crate) fn need_only(p: &Program) -> Bounds {
    let need = Analysis::new(p, false).program_need();
    Bounds {
        claims: 0,
        burst: 0,
        stack: need.stack,
        depth: need.depth.max(1),
    }
}

/// The peak words an evaluation pushes above where it starts, its value
/// included, and the nesting it reaches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Need {
    stack: u32,
    depth: u32,
}

impl Need {
    fn max(self, o: Need) -> Need {
        Need {
            stack: self.stack.max(o.stack),
            depth: self.depth.max(o.depth),
        }
    }

    /// `self` on top of `words` already pushed.
    fn above(self, words: u32) -> Need {
        Need {
            stack: self.stack.saturating_add(words),
            depth: self.depth,
        }
    }

    /// One more level of nesting, as `Machine::enter` counts it.
    fn entered(self) -> Need {
        Need {
            stack: self.stack,
            depth: self.depth.saturating_add(1),
        }
    }

    fn words(stack: u32) -> Need {
        Need { stack, depth: 0 }
    }
}

pub(crate) struct Analysis<'p> {
    p: &'p Program,
    /// Whether to count the report outputs a statement can make instead
    /// of the claims it begins. A claim change outputs each report that
    /// differs, and one item is in one report; beginning a claim of an
    /// item already reported first outputs the report without it (Rule
    /// 3.16): `claim` at most two, `end` one, `tap` three.
    changes: bool,
    /// Each function's need when called, once known.
    needs: HashMap<u32, Need>,
    visiting: HashSet<u32>,
    /// Each function's claims, by the integer arguments known.
    claims: HashMap<(u32, Vec<Option<i64>>), u32>,
    claiming: HashSet<(u32, Vec<Option<i64>>)>,
}

impl<'p> Analysis<'p> {
    pub(crate) fn new(p: &'p Program, changes: bool) -> Self {
        Analysis {
            p,
            changes,
            needs: HashMap::new(),
            visiting: HashSet::new(),
            claims: HashMap::new(),
            claiming: HashSet::new(),
        }
    }

    fn words(&self, t: TypeId) -> u32 {
        self.p.words(t)
    }

    /// The behaviors a value of `t` holds at most (`Layout::positions`).
    fn positions(&self, t: TypeId) -> u32 {
        let p = self.p;
        match p.types.get(t) {
            Type::Behavior => 1,
            Type::Option(x) => self.positions(*x),
            Type::Record { fields, .. } => fields.iter().map(|f| self.positions(*f)).sum(),
            Type::Enum { variants, .. } => variants
                .iter()
                .map(|v| v.iter().map(|f| self.positions(*f)).sum::<u32>())
                .max()
                .unwrap_or(0),
            _ => 0,
        }
    }

    /// A behavior's parameter types.
    fn params(&self, id: u32) -> &[TypeId] {
        match self.p.behaviors.get(id as usize) {
            Some(b) => b.local_types.get(..b.params as usize).unwrap_or(&[]),
            None => &[],
        }
    }

    /// The most positions one parameter of any behavior has: what
    /// unpacking pushes for one parameter (`Machine::unpack`).
    fn widest_param(&self) -> u32 {
        (0..self.p.behaviors.len() as u32)
            .flat_map(|id| self.params(id).iter().map(|t| self.positions(*t)))
            .max()
            .unwrap_or(0)
    }

    /// What packing the arguments of behavior `id` takes above them
    /// (`Machine::pack`): its arguments, the data and the children, and
    /// two words per behavior of the parameter being packed.
    fn pack(&self, id: u32) -> u32 {
        let params = self.params(id);
        let args: u32 = params.iter().map(|t| self.words(*t)).sum();
        let positions: u32 = params.iter().map(|t| self.positions(*t)).sum();
        let widest = params.iter().map(|t| self.positions(*t)).max().unwrap_or(0);
        args.saturating_add(self.p.behavior_data)
            .saturating_add(positions)
            .saturating_add(2 * widest)
    }

    /// The words of the locals of a function or binding.
    fn locals(&self, types: &[TypeId]) -> u32 {
        types.iter().map(|t| self.words(*t)).sum()
    }

    /// Calling function `f`, its arguments already pushed
    /// (`Machine::invoke`): its locals, then its body, one level deeper.
    fn function(&mut self, f: u32) -> Need {
        if let Some(n) = self.needs.get(&f) {
            return *n;
        }
        // A call cycle, which Rule 7.16 rules out: nothing more.
        if !self.visiting.insert(f) {
            return Need::default();
        }
        let p = self.p;
        let need = match p.functions.get(f as usize) {
            Some(func) => {
                let locals = self.locals(&func.local_types);
                self.expr(&func.body).above(locals).entered()
            }
            None => Need::default(),
        };
        self.visiting.remove(&f);
        self.needs.insert(f, need);
        need
    }

    /// Any function, for a call through a value.
    fn any_function(&mut self) -> Need {
        (0..self.p.functions.len() as u32)
            .map(|f| self.function(f))
            .fold(Need::default(), Need::max)
    }

    /// Expressions evaluated one after another, each value kept: their
    /// need, and the words they leave.
    fn seq(&mut self, es: &[Expr]) -> (Need, u32) {
        let mut need = Need::default();
        let mut pushed = 0u32;
        for x in es {
            need = need.max(self.expr(x).above(pushed));
            pushed = pushed.saturating_add(self.words(x.ty));
        }
        (need.max(Need::words(pushed)), pushed)
    }

    /// Evaluating `e` (`Machine::eval`, `Machine::eval_node`).
    fn expr(&mut self, e: &Expr) -> Need {
        let own = Need::words(self.words(e.ty));
        let need = match &e.kind {
            ExprKind::Const(v) => Need::words(self.constant(v, e.ty)),
            ExprKind::Local(_)
            | ExprKind::Host(_)
            | ExprKind::SelfSource
            | ExprKind::State(_)
            | ExprKind::BaseValue(_) => own,
            ExprKind::Call { func, args } => {
                let (a, _) = self.seq(args);
                a.max(self.function(*func))
            }
            ExprKind::CallValue { callee, args } => {
                let c = self.expr(callee);
                let (a, _) = self.seq(args);
                c.max(a).max(self.any_function())
            }
            // `Machine::unary`: the operand, then one word.
            ExprKind::Unary(_, x) => self.expr(x).max(Need::words(1)),
            ExprKind::Binary(op, l, r) => {
                let (nl, nr) = (self.expr(l), self.expr(r));
                match op {
                    // `or` and `and`: one side, then the other.
                    BinOp::Or | BinOp::And => nl.max(nr).max(Need::words(1)),
                    _ => nl.max(nr.above(self.words(l.ty))).max(own),
                }
            }
            ExprKind::Field(x, _) => self.expr(x),
            ExprKind::Record(_, es) => self.seq(es).0.max(own),
            // The tag, then the fields.
            ExprKind::Variant(_, _, es) => self.seq(es).0.above(1).max(own),
            // The set's words, then each element on top.
            ExprKind::Set(es) => {
                let n = self.words(e.ty);
                es.iter()
                    .map(|x| self.expr(x).above(n))
                    .fold(own, Need::max)
            }
            ExprKind::If(c, t, o) => self.expr(c).max(self.expr(t)).max(self.expr(o)),
            // The head stays while the patterns, guards and body run.
            ExprKind::Match(head, arms) => {
                let hw = self.words(head.ty);
                let mut need = self.expr(head).max(own);
                for arm in arms {
                    need = need.max(Need {
                        stack: 0,
                        depth: pattern_depth(&arm.pattern),
                    });
                    if let Some(g) = &arm.guard {
                        need = need.max(self.expr(g).above(hw));
                    }
                    need = need.max(self.expr(&arm.body).above(hw));
                }
                need
            }
            ExprKind::Block(stmts, tail) => {
                let mut need = own;
                for s in stmts {
                    need = need.max(self.stmt(s));
                }
                if let Some(t) = tail {
                    need = need.max(self.expr(t));
                }
                need
            }
            ExprKind::While(c, b) => self.expr(c).max(self.expr(b)).max(own),
            // Each bound, taken off; then the variable, then the body.
            ExprKind::For {
                start, end, body, ..
            } => self
                .expr(start)
                .max(self.expr(end))
                .max(self.expr(body))
                .max(Need::words(1))
                .max(own),
            // `Machine::coerce`: the operand, and at most one word more
            // or an output item held (three words) before the fit.
            ExprKind::Coerce(_, x) => {
                let xw = self.words(x.ty);
                self.expr(x)
                    .max(Need::words(xw.saturating_add(1)))
                    .max(Need::words(3))
                    .max(own)
            }
            ExprKind::Behavior { id, args, .. } => {
                let (a, _) = self.seq(args);
                a.max(Need::words(self.pack(*id))).max(own)
            }
            ExprKind::Intent { key, add, suppress } => {
                let parts = [(**key).clone(), (**add).clone(), (**suppress).clone()];
                self.seq(&parts).0.max(Need::words(1))
            }
            ExprKind::Return(x) => self.expr(x),
        };
        need.max(own).entered()
    }

    /// A statement from the top of the stack (`Machine::stmt`).
    fn stmt(&mut self, s: &Stmt) -> Need {
        match s {
            Stmt::Let(_, e)
            | Stmt::Assign(_, e)
            | Stmt::Claim(e)
            | Stmt::End(e)
            | Stmt::Tap(e)
            | Stmt::Write(_, e)
            | Stmt::Scoped(_, e)
            | Stmt::ScopedAdd(_, e)
            | Stmt::Eval(e) => self.expr(e),
            Stmt::Take => Need::default(),
        }
    }

    /// The words a constant pushes at most (`Machine::constant_tree`):
    /// a plain one its words; one that holds a behavior its parts, one
    /// after another, and packing.
    fn constant(&self, v: &Value, t: TypeId) -> u32 {
        let own = self.words(t);
        if self.positions(t) == 0 {
            return own;
        }
        let p = self.p;
        let parts = |items: &mut dyn Iterator<Item = (&Value, TypeId)>| -> u32 {
            let mut need = 0u32;
            let mut pushed = 0u32;
            for (x, xt) in items {
                need = need.max(pushed.saturating_add(self.constant(x, xt)));
                pushed = pushed.saturating_add(self.words(xt));
            }
            need.max(pushed)
        };
        let need = match (v, p.types.get(t)) {
            (Value::Behavior(BehaviorValue::Hold(_)), _) => 3,
            (Value::Behavior(BehaviorValue::Decl { id, args }), _) => {
                let params = self.params(*id);
                let mut items = args.iter().zip(params.iter().copied());
                parts(&mut items).max(self.pack(*id))
            }
            (Value::Behavior(_), _) => 1,
            (Value::Option(Some(x)), Type::Option(inner)) => {
                1u32.saturating_add(self.constant(x, *inner))
            }
            (Value::Record(_, vs), Type::Record { fields, .. }) => {
                let mut items = vs.iter().zip(fields.iter().copied());
                parts(&mut items)
            }
            (Value::Variant(_, i, vs), Type::Enum { variants, .. }) => {
                let fields = variants.get(*i as usize).cloned().unwrap_or_default();
                let mut items = vs.iter().zip(fields.iter().copied());
                1u32.saturating_add(parts(&mut items))
            }
            _ => 1,
        };
        need.max(own)
    }

    /// The need of every place the interpreter evaluates from.
    fn program_need(&mut self) -> Need {
        let p = self.p;
        let bw = p.behavior_data.saturating_add(1);
        // Starting a behavior: the keymap's call, or the successor's
        // words; then unpacking, one parameter's places on top
        // (`Interp::start`).
        let mut need = self
            .function(p.keymap)
            .max(Need::words(bw.saturating_add(self.widest_param())));
        // A test's assertion calls any function (`jobo_interp::call`).
        need = need.max(self.any_function());
        // A binding: its locals, then its body (`Interp::indicator`).
        for b in &p.bindings {
            let locals = self.locals(&b.local_types);
            need = need.max(self.expr(&b.body).above(locals));
        }
        for b in &p.behaviors {
            need = need.max(self.behavior(b));
        }
        need
    }

    /// A behavior's code, from an empty stack, its locals in its frame
    /// (`Interp::run`, `Interp::offer`, `Interp::timeout`,
    /// `Interp::full`).
    fn behavior(&mut self, b: &Behavior) -> Need {
        // Each block counts as a step at the first level.
        let mut need = Need { stack: 0, depth: 1 };
        for block in &b.blocks {
            for s in &block.stmts {
                need = need.max(self.stmt(s));
            }
            match &block.term {
                Term::If(c, _, _) => need = need.max(self.expr(c)),
                Term::Match(head, arms) => {
                    let hw = self.words(head.ty);
                    need = need.max(self.expr(head));
                    for (pat, guard, _) in arms {
                        need = need.max(Need {
                            stack: hw,
                            depth: pattern_depth(pat),
                        });
                        if let Some(g) = guard {
                            need = need.max(self.expr(g).above(hw));
                        }
                    }
                }
                Term::Wait {
                    outcomes, timeout, ..
                } => {
                    for arm in outcomes {
                        // A source matched against a pattern: one word.
                        if let Outcome::Press(s) | Outcome::Release(s) = &arm.outcome {
                            let pat = match s {
                                Subject::Other(p) | Subject::Deferred(p) => p.as_ref(),
                                Subject::Source(p) => Some(p),
                                Subject::SelfSource => None,
                            };
                            if let Some(pat) = pat {
                                need = need.max(Need {
                                    stack: 1,
                                    depth: pattern_depth(pat),
                                });
                            }
                        }
                        if let Some(g) = &arm.guard {
                            need = need.max(self.expr(g));
                        }
                    }
                    if let Some(t) = timeout {
                        need = need.max(self.expr(&t.duration));
                        if let Some(g) = &t.guard {
                            need = need.max(self.expr(g));
                        }
                    }
                }
                Term::Become { target, .. } => need = need.max(self.expr(target)),
                Term::Goto(_) | Term::Finish | Term::Bootloader | Term::Reset => {}
            }
        }
        need
    }

    /// The claims per activation: the most of any behavior, at least the
    /// one an output item held as a behavior has, and one for a tap's
    /// instant.
    fn claims(&mut self) -> Result<u32, ForBound> {
        let p = self.p;
        let made = made_with(p);
        let mut most = 1u32;
        for (id, b) in p.behaviors.iter().enumerate() {
            // Once for each set of integer arguments it is made with; with
            // none known if it is made with none.
            let unknown = vec![Vec::new()];
            let envs = made.get(&(id as u32)).unwrap_or(&unknown);
            for given in envs {
                let n = self
                    .block_counts(b, given)?
                    .into_iter()
                    .fold(0u32, u32::saturating_add);
                most = most.max(n);
            }
        }
        Ok(most.saturating_add(1))
    }

    /// Per block of `b`, made with the arguments `given`: the claims its
    /// statements and terminator begin, or the report changes they
    /// commit. A `let` known in one block stays known in the later ones.
    pub(crate) fn block_counts(
        &mut self,
        b: &Behavior,
        given: &[Option<i64>],
    ) -> Result<Vec<u32>, ForBound> {
        let mut env = given.to_vec();
        env.resize(b.local_types.len().max(env.len()), None);
        let mut out = Vec::with_capacity(b.blocks.len());
        for block in &b.blocks {
            let mut n = 0u32;
            for s in &block.stmts {
                n = n.saturating_add(self.stmt_claims(s, &mut env)?);
            }
            n = n.saturating_add(match &block.term {
                Term::If(c, _, _) => self.claims_of(c, &mut env)?,
                Term::Match(head, _) => self.claims_of(head, &mut env)?,
                Term::Become { target, .. } => self.claims_of(target, &mut env)?,
                _ => 0,
            });
            out.push(n);
        }
        Ok(out)
    }

    /// A statement's claims. A `let` of an integer the analysis can
    /// evaluate makes its slot known; any other write makes it unknown.
    fn stmt_claims(&mut self, s: &Stmt, env: &mut Vec<Option<i64>>) -> Result<u32, ForBound> {
        Ok(match s {
            Stmt::Claim(e) => {
                let n = if self.changes { 2 } else { 1 };
                self.claims_of(e, env)?.saturating_add(n)
            }
            Stmt::Let(slot, e) | Stmt::Assign(slot, e) => {
                let n = self.claims_of(e, env)?;
                let known = match s {
                    Stmt::Let(..) => int_of(e, env),
                    _ => None,
                };
                if let Some(x) = env.get_mut(*slot as usize) {
                    *x = known;
                }
                n
            }
            Stmt::End(e) if self.changes => self.claims_of(e, env)?.saturating_add(1),
            Stmt::Tap(e) if self.changes => self.claims_of(e, env)?.saturating_add(3),
            Stmt::End(e)
            | Stmt::Tap(e)
            | Stmt::Write(_, e)
            | Stmt::Scoped(_, e)
            | Stmt::ScopedAdd(_, e)
            | Stmt::Eval(e) => self.claims_of(e, env)?,
            Stmt::Take => 0,
        })
    }

    fn claims_all(&mut self, es: &[&Expr], env: &mut Vec<Option<i64>>) -> Result<u32, ForBound> {
        let mut n = 0u32;
        for x in es {
            n = n.saturating_add(self.claims_of(x, env)?);
        }
        Ok(n)
    }

    /// The claims evaluating `e` can begin, or the report changes it
    /// commits. A `for` loop counts its body once per iteration; any
    /// other loop once, since Rule 5.17 lets a loop not bounded at
    /// compile time carry no claim into its next iteration, and such a
    /// loop passes an `await` (Rule 7.16), so a burst sees one iteration
    /// of it (Rule 7.23). `env` holds the integers each slot is known to hold:
    /// the parameters the caller gave, and `let`s of constants.
    fn claims_of(&mut self, e: &Expr, env: &mut Vec<Option<i64>>) -> Result<u32, ForBound> {
        Ok(match &e.kind {
            ExprKind::For {
                var,
                start,
                end,
                body,
            } => {
                let bounds = self.claims_all(&[start, end], env)?;
                let (a, b) = (int_of(start, env), int_of(end, env));
                // The loop variable changes on every iteration.
                if let Some(x) = env.get_mut(*var as usize) {
                    *x = None;
                }
                let inner = self.claims_of(body, env)?;
                if inner == 0 {
                    bounds
                } else {
                    let (Some(a), Some(b)) = (a, b) else {
                        return Err(ForBound);
                    };
                    let times = u32::try_from((b - a).max(0)).unwrap_or(u32::MAX);
                    bounds.saturating_add(inner.saturating_mul(times))
                }
            }
            ExprKind::Block(stmts, tail) => {
                let mut n = 0u32;
                for s in stmts {
                    n = n.saturating_add(self.stmt_claims(s, env)?);
                }
                match tail {
                    Some(t) => n.saturating_add(self.claims_of(t, env)?),
                    None => n,
                }
            }
            ExprKind::If(c, t, o) => {
                let c = self.claims_of(c, env)?;
                let branch = self.claims_of(t, env)?.max(self.claims_of(o, env)?);
                c.saturating_add(branch)
            }
            ExprKind::Match(head, arms) => {
                let h = self.claims_of(head, env)?;
                let mut most = 0u32;
                for arm in arms {
                    let g = match &arm.guard {
                        Some(g) => self.claims_of(g, env)?,
                        None => 0,
                    };
                    most = most.max(g.saturating_add(self.claims_of(&arm.body, env)?));
                }
                h.saturating_add(most)
            }
            ExprKind::Call { func, args } => {
                let given: Vec<Option<i64>> = args.iter().map(|a| int_of(a, env)).collect();
                let refs: Vec<&Expr> = args.iter().collect();
                let a = self.claims_all(&refs, env)?;
                a.saturating_add(self.function_claims(*func, given)?)
            }
            ExprKind::CallValue { callee, args } => {
                let mut refs: Vec<&Expr> = args.iter().collect();
                refs.push(callee);
                let a = self.claims_all(&refs, env)?;
                let mut most = 0u32;
                for f in 0..self.p.functions.len() as u32 {
                    most = most.max(self.function_claims(f, Vec::new())?);
                }
                a.saturating_add(most)
            }
            ExprKind::Unary(_, x)
            | ExprKind::Field(x, _)
            | ExprKind::Coerce(_, x)
            | ExprKind::Return(x) => self.claims_of(x, env)?,
            ExprKind::Binary(_, l, r) | ExprKind::While(l, r) => self.claims_all(&[l, r], env)?,
            ExprKind::Record(_, es)
            | ExprKind::Variant(_, _, es)
            | ExprKind::Set(es)
            | ExprKind::Behavior { args: es, .. } => {
                let refs: Vec<&Expr> = es.iter().collect();
                self.claims_all(&refs, env)?
            }
            ExprKind::Intent { key, add, suppress } => {
                self.claims_all(&[key, add, suppress], env)?
            }
            ExprKind::Const(_)
            | ExprKind::Local(_)
            | ExprKind::Host(_)
            | ExprKind::SelfSource
            | ExprKind::State(_)
            | ExprKind::BaseValue(_) => 0,
        })
    }

    /// The claims a call of function `f` can begin, given the integer
    /// arguments known.
    fn function_claims(&mut self, f: u32, given: Vec<Option<i64>>) -> Result<u32, ForBound> {
        let key = (f, given);
        if let Some(n) = self.claims.get(&key) {
            return Ok(*n);
        }
        // A call cycle, which Rule 7.16 rules out: nothing more.
        if !self.claiming.insert(key.clone()) {
            return Ok(0);
        }
        let p = self.p;
        let n = match p.functions.get(f as usize) {
            Some(func) => {
                let mut env = key.1.clone();
                env.resize(func.local_types.len().max(env.len()), None);
                self.claims_of(&func.body, &mut env)
            }
            None => Ok(0),
        };
        self.claiming.remove(&key);
        let n = n?;
        self.claims.insert(key, n);
        Ok(n)
    }
}

/// For each behavior, the arguments it is made with, as
/// [`constructions`] gives them, each set once.
pub(crate) fn made_with(p: &Program) -> HashMap<u32, Vec<Vec<Option<i64>>>> {
    let mut made: HashMap<u32, Vec<Vec<Option<i64>>>> = HashMap::new();
    for (_, id, given) in constructions(p) {
        let list = made.entry(id).or_default();
        if !list.contains(&given) {
            list.push(given);
        }
    }
    made
}

/// Every construction of a behavior: its site (`None` for a value in a
/// constant), the behavior, and the arguments known there, an integer
/// as [`int_of`] gives it or a duration in µs as [`duration_of`] does.
/// An argument not known there is `None`.
pub(crate) fn constructions(p: &Program) -> Vec<(Option<u32>, u32, Vec<Option<i64>>)> {
    let mut made = Vec::new();
    let mut exprs: Vec<&Expr> = Vec::new();
    for f in p.functions.iter().chain(&p.bindings) {
        exprs.push(&f.body);
    }
    for b in &p.behaviors {
        for block in &b.blocks {
            for s in &block.stmts {
                exprs.extend(stmt_expr(s));
            }
            match &block.term {
                Term::If(c, _, _) => exprs.push(c),
                Term::Become { target, .. } => exprs.push(target),
                Term::Match(head, arms) => {
                    exprs.push(head);
                    exprs.extend(arms.iter().filter_map(|a| a.1.as_ref()));
                }
                Term::Wait {
                    outcomes, timeout, ..
                } => {
                    exprs.extend(outcomes.iter().filter_map(|a| a.guard.as_ref()));
                    if let Some(t) = timeout {
                        exprs.push(&t.duration);
                        exprs.extend(t.guard.as_ref());
                    }
                }
                _ => {}
            }
        }
    }
    let mut values: Vec<&Value> = p.states.iter().collect();
    while let Some(e) = exprs.pop() {
        match &e.kind {
            ExprKind::Behavior { id, args, site } => {
                let given = args.iter().map(|a| known_of(a, &[])).collect();
                made.push((Some(*site), *id, given));
            }
            ExprKind::Const(v) => values.push(v),
            _ => {}
        }
        children(e, &mut exprs);
    }
    while let Some(v) = values.pop() {
        match v {
            Value::Behavior(BehaviorValue::Decl { id, args }) => {
                let given = args
                    .iter()
                    .map(|a| match a {
                        Value::Int(i) => Some(*i as i64),
                        Value::Duration(d) => Some(i64::try_from(*d).unwrap_or(i64::MAX)),
                        _ => None,
                    })
                    .collect();
                made.push((None, *id, given));
                values.extend(args);
            }
            Value::Record(_, vs) | Value::Variant(_, _, vs) | Value::Set(vs) => values.extend(vs),
            Value::Option(Some(x)) => values.push(x),
            _ => {}
        }
    }
    made
}

pub(crate) fn stmt_expr(s: &Stmt) -> Option<&Expr> {
    match s {
        Stmt::Let(_, e)
        | Stmt::Assign(_, e)
        | Stmt::Claim(e)
        | Stmt::End(e)
        | Stmt::Tap(e)
        | Stmt::Write(_, e)
        | Stmt::Scoped(_, e)
        | Stmt::ScopedAdd(_, e)
        | Stmt::Eval(e) => Some(e),
        Stmt::Take => None,
    }
}

/// Pushes the subexpressions of `e`.
pub(crate) fn children<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
    match &e.kind {
        ExprKind::Call { args, .. }
        | ExprKind::Record(_, args)
        | ExprKind::Variant(_, _, args)
        | ExprKind::Set(args)
        | ExprKind::Behavior { args, .. } => out.extend(args),
        ExprKind::CallValue { callee, args } => {
            out.push(callee);
            out.extend(args);
        }
        ExprKind::Unary(_, x)
        | ExprKind::Field(x, _)
        | ExprKind::Coerce(_, x)
        | ExprKind::Return(x) => out.push(x),
        ExprKind::Binary(_, l, r) | ExprKind::While(l, r) => out.extend([&**l, &**r]),
        ExprKind::If(c, t, o) => out.extend([&**c, &**t, &**o]),
        ExprKind::Match(head, arms) => {
            out.push(head);
            for a in arms {
                out.extend(a.guard.as_ref());
                out.push(&a.body);
            }
        }
        ExprKind::Block(stmts, tail) => {
            out.extend(stmts.iter().filter_map(stmt_expr));
            out.extend(tail.as_deref());
        }
        ExprKind::For {
            start, end, body, ..
        } => out.extend([&**start, &**end, &**body]),
        ExprKind::Intent { key, add, suppress } => out.extend([&**key, &**add, &**suppress]),
        ExprKind::Const(_)
        | ExprKind::Local(_)
        | ExprKind::Host(_)
        | ExprKind::SelfSource
        | ExprKind::State(_)
        | ExprKind::BaseValue(_) => {}
    }
}

/// The nesting a pattern reaches (`Machine::matches`).
fn pattern_depth(p: &Pattern) -> u32 {
    let subs: &[Pattern] = match p {
        Pattern::Variant(_, _, ps) | Pattern::Record(_, ps) | Pattern::Or(ps) => ps,
        Pattern::Some(q) | Pattern::SourceOfKey(q) => std::slice::from_ref(&**q),
        _ => &[],
    };
    1 + subs.iter().map(pattern_depth).max().unwrap_or(0)
}

/// The integer or duration `e` is, from constants and the parameters in
/// `env`.
pub(crate) fn known_of(e: &Expr, env: &[Option<i64>]) -> Option<i64> {
    // A duration first: `int_of` would read a sum of durations as
    // integers, which saturate sooner.
    duration_of(e, env).or_else(|| int_of(e, env))
}

/// The duration `e` is, in µs, from constants and the parameters in
/// `env`: sums, differences and multiples by an integer, saturating at
/// 0 and at `i64::MAX`.
pub(crate) fn duration_of(e: &Expr, env: &[Option<i64>]) -> Option<i64> {
    let clamp = |v: i128| v.clamp(0, i64::MAX as i128) as i64;
    match &e.kind {
        ExprKind::Const(Value::Duration(d)) => Some(i64::try_from(*d).unwrap_or(i64::MAX)),
        ExprKind::Local(j) => env.get(*j as usize).copied().flatten(),
        ExprKind::Binary(op @ (BinOp::Add | BinOp::Sub), l, r) => {
            let (a, b) = (duration_of(l, env)? as i128, duration_of(r, env)? as i128);
            Some(clamp(if *op == BinOp::Add { a + b } else { a - b }))
        }
        ExprKind::Binary(BinOp::Mul, l, r) => {
            let (a, b) = match (duration_of(l, env), int_of(r, env)) {
                (Some(a), Some(b)) => (a, b),
                _ => (int_of(l, env)?, duration_of(r, env)?),
            };
            Some(clamp(a as i128 * b as i128))
        }
        _ => None,
    }
}

/// The integer `e` is, from constants and the parameters in `env`.
fn int_of(e: &Expr, env: &[Option<i64>]) -> Option<i64> {
    match &e.kind {
        ExprKind::Const(Value::Int(i)) => Some(*i as i64),
        ExprKind::Local(j) => env.get(*j as usize).copied().flatten(),
        ExprKind::Unary(UnOp::Neg, x) => Some(-int_of(x, env)?),
        ExprKind::Binary(op, l, r) => {
            let (a, b) = (int_of(l, env)?, int_of(r, env)?);
            let v = match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                _ => return None,
            };
            // Integers saturate (Rule 7.8).
            Some(v.clamp(i32::MIN as i64, i32::MAX as i64))
        }
        _ => None,
    }
}
