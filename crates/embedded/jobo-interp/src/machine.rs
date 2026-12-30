//! Evaluating expressions on the bytecode. Every value is words in its
//! type's layout (milestone 4 design, §5.1): an expression pushes its
//! value onto the value stack, and a call puts the callee's locals on
//! the stack too. Expressions never wait.

use jobo_bytecode::{Bytecode, Expr, Layout, NONE, Pattern, Stmt, Ty, Words, arith};
use jobo_runtime::{HostState, Item, State};

use crate::fault::{Fault, First};
use crate::storage::Storage;

/// What evaluation passes up instead of a value: `return` leaving the
/// function (its value on top of the stack), or a fault, recorded.
pub(crate) enum Flow {
    Return,
    Fault,
}

pub(crate) type R<T = ()> = Result<T, Flow>;

/// What a behavior's code does to its activation (Rules 3.13, 3.15,
/// 5.5), and the shared state it reads and writes: it belongs to the
/// reaction, so a function the behavior calls does it too.
pub(crate) trait Act {
    fn claim(&mut self, item: Item);
    fn end(&mut self, item: Item);
    fn tap(&mut self, item: Item);
    fn take(&mut self);
    /// Writes what `var` reads into `out` (Rules 6.7, 8.8).
    fn read(&self, var: u32, out: &mut [u32]);
    fn base(&self, var: u32, out: &mut [u32]);
    fn write(&mut self, var: u32, v: &[u32]);
    fn scoped(&mut self, var: u32, v: &[u32]);
    fn add(&mut self, var: u32, v: &[u32]);
}

/// Shared state as the keymap, the indicator bindings and the guards see
/// it: read only (Rules 3.8, 4.25, 5.3, 6.5).
pub(crate) trait View {
    fn read(&self, var: u32, out: &mut [u32]);
    fn base(&self, var: u32, out: &mut [u32]);
}

impl View for State<'_> {
    fn read(&self, var: u32, out: &mut [u32]) {
        State::read(self, var, out);
    }

    fn base(&self, var: u32, out: &mut [u32]) {
        let b = State::base(self, var);
        out[..b.len()].copy_from_slice(b);
    }
}

/// Where the running code's locals are: an activation's frame, or the
/// value stack from a place.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Locals {
    Frame,
    Stack(usize),
}

/// The intent word: key + 1 (0 for none), then `add` and `suppress`.
pub(crate) fn intent_word(key: Option<u8>, add: u8, suppress: u8) -> u32 {
    key.map_or(0, |k| k as u32 + 1) | (add as u32) << 8 | (suppress as u32) << 16
}

pub(crate) fn word_intent(w: u32) -> (Option<u8>, u8, u8) {
    let k = (w & 0xff) as u8;
    let key = if k == 0 { None } else { Some(k - 1) };
    (key, (w >> 8) as u8, (w >> 16) as u8)
}

/// The claimable item a key intent stands for (Rule 3.11).
pub(crate) fn intent_item(key: Option<u8>, add: u8, suppress: u8) -> Item {
    match (key, add, suppress) {
        (Some(k), 0, 0) => Item::HostKey(k),
        (None, m, 0) if m.count_ones() == 1 => Item::Modifier(m.trailing_zeros() as u8),
        _ => Item::Intent { key, add, suppress },
    }
}

/// The claimable item an output item's two words stand for.
pub(crate) fn output_item(w: &[u32]) -> Option<Item> {
    match (w.first()?, w.get(1)?) {
        (0, x) => {
            let (k, a, s) = word_intent(*x);
            Some(intent_item(k, a, s))
        }
        (1, c) => Some(Item::Consumer(u16::try_from(*c).ok()?)),
        _ => None,
    }
}

/// The evaluator over one program, its storage and where it runs.
pub(crate) struct Machine<'p, 'a> {
    pub code: &'a Bytecode<'p>,
    pub layouts: &'a [Layout],
    pub fault: &'a First,
    pub stack: &'a mut [u32],
    pub sp: usize,
    /// The activation's frame, when a behavior's code runs.
    pub frame: &'a mut [u32],
    pub locals: Locals,
    /// The running code's slot types; `None` outside any code.
    pub local_types: Option<Words<'p>>,
    pub host: HostState,
    /// The activation's own input source, in a behavior's code.
    pub source: Option<u16>,
    pub keys: u16,
    pub behavior_data: u32,
    /// The reaction the code runs in; `None` for the keymap, a binding,
    /// a guard or a test's assertion.
    pub act: Option<&'a mut dyn Act>,
    /// Shared state to read where there is no reaction.
    pub view: Option<&'a dyn View>,
    pub depth: u32,
    pub max_depth: u32,
    pub steps: u32,
    pub max_steps: u32,
}

/// Calls function `func` of `code` with `args` (its parameters' words,
/// in order), writing its result's words into `out`. Nothing is read of
/// shared state or done to an activation: a test's assertion runs so
/// (Rule 6.12).
pub fn call(
    code: &Bytecode<'_>,
    storage: &mut Storage<'_>,
    func: u32,
    args: &[u32],
    out: &mut [u32],
) -> Result<(), Fault> {
    let n = code.types_len() as usize;
    let layouts = storage.layouts.get_mut(..n).ok_or(Fault::Storage)?;
    code.layouts(layouts).ok_or(Fault::Bytecode)?;
    let info = code.info().ok_or(Fault::Bytecode)?;
    let first = First::default();
    let mut m = Machine {
        code,
        layouts,
        fault: &first,
        stack: storage.stack,
        sp: 0,
        frame: &mut [],
        locals: Locals::Stack(0),
        local_types: None,
        host: HostState::default(),
        source: None,
        keys: info.keys,
        behavior_data: info.behavior_data,
        act: None,
        view: None,
        depth: 0,
        max_depth: storage.max_depth,
        steps: 0,
        max_steps: storage.max_steps,
    };
    let done = m.load(args).and_then(|()| m.invoke(func, 0));
    if done.is_err() {
        return Err(first.get().unwrap_or(Fault::Bytecode));
    }
    let result = m.stack.get(..m.sp).ok_or(Fault::Bytecode)?;
    if result.len() != out.len() {
        return Err(Fault::Bytecode);
    }
    out.copy_from_slice(result);
    Ok(())
}

impl<'p> Machine<'p, '_> {
    /// Records `f`; the evaluation stops.
    pub(crate) fn fail<T>(&self, f: Fault) -> R<T> {
        self.fault.record(f);
        Err(Flow::Fault)
    }

    pub(crate) fn layout(&self, t: u32) -> R<Layout> {
        match self.layouts.get(t as usize) {
            Some(l) => Ok(*l),
            None => self.fail(Fault::Bytecode),
        }
    }

    pub(crate) fn words(&self, t: u32) -> R<usize> {
        Ok(self.layout(t)?.words as usize)
    }

    /// `n` zero words on top of the stack; where they start.
    pub(crate) fn alloc(&mut self, n: usize) -> R<usize> {
        let at = self.sp;
        let end = match at.checked_add(n) {
            Some(e) if e <= self.stack.len() => e,
            _ => return self.fail(Fault::Storage),
        };
        self.stack[at..end].fill(0);
        self.sp = end;
        Ok(at)
    }

    pub(crate) fn push(&mut self, w: u32) -> R {
        let at = self.alloc(1)?;
        self.stack[at] = w;
        Ok(())
    }

    /// Pushes `w`.
    pub(crate) fn load(&mut self, w: &[u32]) -> R {
        let at = self.alloc(w.len())?;
        self.stack[at..at + w.len()].copy_from_slice(w);
        Ok(())
    }

    pub(crate) fn pop1(&mut self) -> R<u32> {
        if self.sp == 0 {
            return self.fail(Fault::Bytecode);
        }
        self.sp -= 1;
        Ok(self.stack[self.sp])
    }

    /// Makes the words from `base` to the top exactly the layout of `t`:
    /// zeros pad a smaller variant; more is ill-formed.
    pub(crate) fn fit(&mut self, base: usize, t: u32) -> R {
        let n = self.words(t)?;
        let have = self.sp - base;
        if have > n {
            return self.fail(Fault::Bytecode);
        }
        self.alloc(n - have)?;
        Ok(())
    }

    /// Checks that shared state variable `var` exists and holds `n`
    /// words, before the runtime is asked for it: the runtime trusts
    /// its caller.
    fn check_state(&self, var: u32, n: usize) -> R {
        let words = match self.code.state(var) {
            Some((t, _)) => self.words(t)?,
            None => return self.fail(Fault::Bytecode),
        };
        if words != n {
            return self.fail(Fault::Bytecode);
        }
        Ok(())
    }

    /// One more level of nesting, and one more step.
    pub(crate) fn enter(&mut self) -> R {
        if self.depth >= self.max_depth {
            return self.fail(Fault::Depth);
        }
        if self.steps >= self.max_steps {
            return self.fail(Fault::Steps);
        }
        self.depth += 1;
        self.steps += 1;
        Ok(())
    }

    /// Slot `slot`'s place among the locals, and its words.
    fn place(&self, slot: u32) -> R<(usize, usize)> {
        let Some(types) = self.local_types else {
            return self.fail(Fault::Slot);
        };
        let mut off = 0usize;
        for (i, t) in types.enumerate() {
            let n = self.words(t)?;
            if i as u32 == slot {
                // The slot's last word must have a place, even on a
                // 32-bit target.
                return match off
                    .checked_add(n)
                    .and_then(|e| e.checked_add(self.stack.len()))
                {
                    Some(_) => Ok((off, n)),
                    None => self.fail(Fault::Bytecode),
                };
            }
            off = off.saturating_add(n);
        }
        self.fail(Fault::Slot)
    }

    /// Pushes local `slot`.
    fn load_local(&mut self, slot: u32) -> R {
        let (off, n) = self.place(slot)?;
        let at = self.alloc(n)?;
        match self.locals {
            Locals::Frame => match self.frame.get(off..off + n) {
                Some(w) => self.stack[at..at + n].copy_from_slice(w),
                None => return self.fail(Fault::Storage),
            },
            Locals::Stack(base) => {
                if base.saturating_add(off).saturating_add(n) > at {
                    return self.fail(Fault::Bytecode);
                }
                self.stack.copy_within(base + off..base + off + n, at);
            }
        }
        Ok(())
    }

    /// Sets local `slot` to the `n` words at `from` on the stack.
    pub(crate) fn store_local(&mut self, slot: u32, from: usize, n: usize) -> R {
        let (off, len) = self.place(slot)?;
        if len != n || from.saturating_add(n) > self.stack.len() {
            return self.fail(Fault::Bytecode);
        }
        match self.locals {
            Locals::Frame => match self.frame.get_mut(off..off + n) {
                Some(w) => w.copy_from_slice(&self.stack[from..from + n]),
                None => return self.fail(Fault::Storage),
            },
            Locals::Stack(base) => {
                if base.saturating_add(off).saturating_add(n) > self.stack.len() {
                    return self.fail(Fault::Storage);
                }
                self.stack.copy_within(from..from + n, base + off);
            }
        }
        Ok(())
    }

    /// The type of expression `r`.
    pub(crate) fn type_of(&self, r: u32) -> R<u32> {
        match self.code.expr(r) {
            Some((t, _)) => Ok(t),
            None => self.fail(Fault::Bytecode),
        }
    }

    pub(crate) fn ty(&self, t: u32) -> R<Ty<'p>> {
        match self.code.ty(t) {
            Some(x) => Ok(x),
            None => self.fail(Fault::Bytecode),
        }
    }

    /// `r`, which must be a `Bool`.
    pub(crate) fn cond(&mut self, r: u32) -> R<bool> {
        Ok(self.eval1(r)? != 0)
    }

    /// Calls function `func`, whose arguments are on the stack from
    /// `base`; leaves its result there.
    pub(crate) fn invoke(&mut self, func: u32, base: usize) -> R {
        let Some(f) = self.code.function(func) else {
            return self.fail(Fault::Callable);
        };
        let mut params = 0usize;
        let mut all = 0usize;
        for (i, t) in f.local_types.enumerate() {
            let n = self.words(t)?;
            if (i as u32) < f.params {
                params += n;
            }
            all += n;
        }
        if self.sp != base + params {
            return self.fail(Fault::Bytecode);
        }
        self.alloc(all - params)?;
        self.enter()?;
        let saved = (self.locals, self.local_types, self.source);
        self.locals = Locals::Stack(base);
        self.local_types = Some(f.local_types);
        // A function has no input source of its own (Rule 3.10).
        self.source = None;
        let done = self.eval(f.body);
        (self.locals, self.local_types, self.source) = saved;
        self.depth -= 1;
        match done {
            Ok(()) | Err(Flow::Return) => {}
            Err(Flow::Fault) => return Err(Flow::Fault),
        }
        let n = self.words(f.result)?;
        if self.sp < base + all + n {
            return self.fail(Fault::Bytecode);
        }
        self.stack.copy_within(self.sp - n..self.sp, base);
        self.sp = base + n;
        Ok(())
    }

    /// Pushes the value of expression `r`.
    pub(crate) fn eval(&mut self, r: u32) -> R {
        self.enter()?;
        let base = self.sp;
        let done = self.eval_node(r);
        self.depth -= 1;
        done?;
        // Every expression leaves exactly its type's words: what a caller
        // takes off the stack is always its operand's.
        let n = self.words(self.type_of(r)?)?;
        if base.checked_add(n) != Some(self.sp) {
            return self.fail(Fault::Bytecode);
        }
        Ok(())
    }

    /// Evaluates `r`, which must be one word, and takes that word.
    pub(crate) fn eval1(&mut self, r: u32) -> R<u32> {
        let base = self.sp;
        self.eval(r)?;
        if self.sp != base + 1 {
            return self.fail(Fault::Bytecode);
        }
        self.pop1()
    }

    fn eval_node(&mut self, r: u32) -> R {
        let Some((ty, e)) = self.code.expr(r) else {
            return self.fail(Fault::Bytecode);
        };
        let base = self.sp;
        match e {
            Expr::Const(c) => self.constant(c, ty),
            Expr::Local(s) => self.load_local(s),
            Expr::Call { func, args } => {
                for a in args {
                    self.eval(a)?;
                }
                self.invoke(func, base)
            }
            Expr::CallValue { callee, args } => {
                let func = self.eval1(callee)?;
                for a in args {
                    self.eval(a)?;
                }
                self.invoke(func, base)
            }
            Expr::Unary(op, x) => self.unary(op, x),
            Expr::Binary(op, l, r) => self.binary(op, l, r),
            Expr::Field(x, i) => {
                let xt = self.type_of(x)?;
                self.eval(x)?;
                let Ty::Record { fields, .. } = self.ty(xt)? else {
                    return self.fail(Fault::Operand);
                };
                let mut off = 0usize;
                for (j, f) in fields.enumerate() {
                    let n = self.words(f)?;
                    if j as u32 == i {
                        let end = off.checked_add(n).and_then(|e| e.checked_add(base));
                        if end.is_none_or(|e| e > self.sp) {
                            return self.fail(Fault::Bytecode);
                        }
                        self.stack.copy_within(base + off..base + off + n, base);
                        self.sp = base + n;
                        return Ok(());
                    }
                    off = off.saturating_add(n);
                }
                self.fail(Fault::Operand)
            }
            Expr::Record(_, fields) => {
                for f in fields {
                    self.eval(f)?;
                }
                self.fit(base, ty)
            }
            Expr::Variant(_, v, fields) => {
                self.push(v)?;
                for f in fields {
                    self.eval(f)?;
                }
                self.fit(base, ty)
            }
            Expr::Set(elements) => {
                let n = self.words(ty)?;
                let at = self.alloc(n)?;
                for x in elements {
                    let i = self.eval1(x)? as usize;
                    match self.stack.get_mut(at + i / 32) {
                        Some(w) if i / 32 < n => *w |= 1 << (i % 32),
                        _ => return self.fail(Fault::Operand),
                    }
                }
                Ok(())
            }
            Expr::If(c, t, o) => {
                if self.cond(c)? {
                    self.eval(t)
                } else {
                    self.eval(o)
                }
            }
            Expr::Match(head, arms) => {
                let ht = self.type_of(head)?;
                self.eval(head)?;
                let top = self.sp;
                for (pat, guard, body) in arms {
                    if self.matches(pat, base, ht)?
                        && match guard {
                            Some(g) => self.cond(g)?,
                            None => true,
                        }
                    {
                        self.eval(body)?;
                        let n = self.sp - top;
                        self.stack.copy_within(top..self.sp, base);
                        self.sp = base + n;
                        return Ok(());
                    }
                }
                // No arm: a lowering never leaves a match without one.
                self.sp = base;
                self.fit(base, ty)
            }
            Expr::Block(stmts, tail) => {
                for s in stmts {
                    self.stmt(s)?;
                }
                match tail {
                    Some(t) => self.eval(t),
                    None => self.fit(base, ty),
                }
            }
            Expr::While(c, body) => {
                while self.cond(c)? {
                    self.eval(body)?;
                    self.sp = base;
                }
                self.fit(base, ty)
            }
            Expr::For {
                var,
                start,
                end,
                body,
            } => {
                let from = self.eval1(start)? as i32;
                let to = self.eval1(end)? as i32;
                for i in from..to {
                    self.push(i as u32)?;
                    self.store_local(var, base, 1)?;
                    self.sp = base;
                    self.eval(body)?;
                    self.sp = base;
                }
                self.fit(base, ty)
            }
            // The set's words stay below the body; each element is the
            // index of its bit, lowest first, which is the order of its
            // type's values (Rule 7.11).
            Expr::ForIn { var, set, body } => {
                if !matches!(self.ty(self.type_of(set)?)?, Ty::Set(_)) {
                    return self.fail(Fault::Operand);
                }
                self.eval(set)?;
                let top = self.sp;
                for w in base..top {
                    let mut bits = self.stack[w];
                    while bits != 0 {
                        let i = ((w - base) as u32)
                            .saturating_mul(32)
                            .saturating_add(bits.trailing_zeros());
                        bits &= bits - 1;
                        self.push(i)?;
                        self.store_local(var, top, 1)?;
                        self.sp = top;
                        self.eval(body)?;
                        self.sp = top;
                    }
                }
                self.sp = base;
                self.fit(base, ty)
            }
            Expr::Coerce(kind, x) => self.coerce(kind, x, ty),
            Expr::Host(read) => {
                let on = if read == 0x100 {
                    self.host.suspended
                } else {
                    read < 8 && self.host.leds & (1 << read) != 0
                };
                self.push(on as u32)
            }
            Expr::Behavior { id, args, .. } => {
                for a in args {
                    self.eval(a)?;
                }
                self.pack(id, base)?;
                self.fit(base, ty)
            }
            Expr::Intent { key, add, suppress } => {
                self.eval(key)?;
                self.eval(add)?;
                self.eval(suppress)?;
                let (Some(&tag), Some(&k), Some(&a), Some(&s)) = (
                    self.stack.get(base),
                    self.stack.get(base + 1),
                    self.stack.get(base + 2),
                    self.stack.get(base + 3),
                ) else {
                    return self.fail(Fault::Bytecode);
                };
                let key = if tag == 1 { Some(k as u8) } else { None };
                let (add, suppress) = (a as u8, s as u8);
                self.sp = base;
                // The addition wins (Rule 3.12).
                self.push(intent_word(key, add, suppress & !add))
            }
            Expr::Return(x) => {
                self.eval(x)?;
                Err(Flow::Return)
            }
            Expr::SelfSource => match self.source {
                Some(s) => self.push(s as u32),
                None => self.fail(Fault::Operand),
            },
            Expr::State(var) | Expr::BaseValue(var) => {
                let is_base = matches!(e, Expr::BaseValue(_));
                let n = self.words(ty)?;
                if self.act.is_none() && self.view.is_none() {
                    return self.fail(Fault::NoState);
                }
                self.check_state(var, n)?;
                let at = self.alloc(n)?;
                let out = &mut self.stack[at..at + n];
                match (&self.act, self.view) {
                    (Some(a), _) if is_base => a.base(var, out),
                    (Some(a), _) => a.read(var, out),
                    (None, Some(v)) if is_base => v.base(var, out),
                    (None, Some(v)) => v.read(var, out),
                    (None, None) => return self.fail(Fault::NoState),
                }
                Ok(())
            }
        }
    }

    /// Pushes constant `c` of type `t`.
    fn constant(&mut self, c: u32, t: u32) -> R {
        self.constant_tree(c, t)
    }

    /// Pushes constant `c` of type `t`, which holds no behavior: its
    /// words are the value's.
    pub(crate) fn plain_constant(&mut self, c: u32, t: u32) -> R {
        let l = self.layout(t)?;
        let Some(w) = self.code.constant(c, l.words) else {
            return self.fail(Fault::Bytecode);
        };
        let at = self.alloc(l.words as usize)?;
        for (i, x) in w.enumerate() {
            self.stack[at + i] = x;
        }
        Ok(())
    }

    /// The key intent a value of type `t` (its words `w`) stands for: a
    /// host key, a modifier, a key intent, or an output that holds one.
    fn intent_of(&self, t: u32, w: &[u32]) -> R<(Option<u8>, u8, u8)> {
        let first = w.first().copied().unwrap_or(0);
        Ok(match self.ty(t)? {
            Ty::HostKey => (Some(first as u8), 0, 0),
            Ty::Modifier => (None, 1u8.checked_shl(first).unwrap_or(0), 0),
            Ty::Intent => word_intent(first),
            Ty::Output if first == 0 => word_intent(w.get(1).copied().unwrap_or(0)),
            _ => return self.fail(Fault::Operand),
        })
    }

    fn unary(&mut self, op: u32, x: u32) -> R {
        let xt = self.type_of(x)?;
        let base = self.sp;
        self.eval(x)?;
        let n = self.sp - base;
        let ok = match op {
            0 => matches!(self.ty(xt)?, Ty::Int) && n == 1,
            1 => matches!(self.ty(xt)?, Ty::Bool) && n == 1,
            2 => matches!(self.ty(xt)?, Ty::Set(_)),
            _ => matches!(self.ty(xt)?, Ty::Key) && n == 1,
        };
        if !ok {
            return self.fail(Fault::Operand);
        }
        let v = match op {
            // `Neg`, on an `Int`.
            0 => arith::neg(self.stack[base] as i32) as u32,
            // `Not`.
            1 => (self.stack[base] == 0) as u32,
            // `Size` of a set.
            2 => self.stack[base..base + n]
                .iter()
                .map(|w| w.count_ones())
                .sum(),
            // `SourceOfKey`: keys are the first sources.
            3 => self.stack[base],
            _ => return self.fail(Fault::Bytecode),
        };
        self.sp = base;
        self.push(v)
    }

    fn binary(&mut self, op: u32, l: u32, r: u32) -> R {
        // `or` and `and` evaluate their right side only when needed.
        if op <= 1 {
            let a = self.cond(l)?;
            if a == (op == 0) {
                return self.push(a as u32);
            }
            let b = self.cond(r)?;
            return self.push(b as u32);
        }
        let (lt, rt) = (self.type_of(l)?, self.type_of(r)?);
        let base = self.sp;
        self.eval(l)?;
        let mid = self.sp;
        self.eval(r)?;
        let (ln, rn) = (mid - base, self.sp - mid);
        let (lty, rty) = (self.ty(lt)?, self.ty(rt)?);
        let int = |m: &Self, at: usize| m.stack[at] as i32;
        let dur = |m: &Self, at: usize| m.stack[at] as u64 | (m.stack[at + 1] as u64) << 32;
        let mut out = [0u32; 2];
        let mut words = 1;
        match (op, lty, rty) {
            (2 | 3, _, _) => {
                let same = ln == rn && self.stack[base..mid] == self.stack[mid..mid + rn];
                out[0] = (same == (op == 2)) as u32;
            }
            (4..=7, Ty::Int, Ty::Int) => {
                let (a, b) = (int(self, base), int(self, mid));
                out[0] = [a < b, a <= b, a > b, a >= b][op as usize - 4] as u32;
            }
            (4..=7, Ty::Duration, Ty::Duration) => {
                let (a, b) = (dur(self, base), dur(self, mid));
                out[0] = [a < b, a <= b, a > b, a >= b][op as usize - 4] as u32;
            }
            (8, _, Ty::Set(_)) if ln == 1 => {
                let i = self.stack[base] as usize;
                out[0] = (i / 32 < rn && self.stack[mid + i / 32] & (1 << (i % 32)) != 0) as u32;
            }
            (9 | 10 | 12, Ty::Set(_), Ty::Set(_)) if ln == rn => {
                for i in 0..ln {
                    let b = self.stack[mid + i];
                    let a = &mut self.stack[base + i];
                    match op {
                        9 => *a |= b,
                        10 => *a &= b,
                        _ => *a &= !b,
                    }
                }
                self.sp = mid;
                return Ok(());
            }
            (11..=15, Ty::Int, Ty::Int) => {
                let (a, b) = (int(self, base), int(self, mid));
                out[0] = match op {
                    11 => arith::add(a, b),
                    12 => arith::sub(a, b),
                    13 => arith::mul(a, b),
                    14 => arith::div(a, b),
                    _ => arith::rem(a, b),
                } as u32;
            }
            (11 | 12, Ty::Duration, Ty::Duration) => {
                let (a, b) = (dur(self, base), dur(self, mid));
                let d = if op == 11 {
                    arith::duration_add(a, b)
                } else {
                    arith::duration_sub(a, b)
                };
                out = [d as u32, (d >> 32) as u32];
                words = 2;
            }
            (13, Ty::Duration, Ty::Int) | (13, Ty::Int, Ty::Duration) => {
                let (d, n) = if matches!(lty, Ty::Duration) {
                    (dur(self, base), int(self, mid))
                } else {
                    (dur(self, mid), int(self, base))
                };
                let d = arith::duration_mul(d, n);
                out = [d as u32, (d >> 32) as u32];
                words = 2;
            }
            // Key intents (Rule 3.12, #30): the right key, the union of
            // adds and of suppresses, the addition winning.
            (11, _, _) => {
                let (kx, ax, sx) = self.intent_of(lt, &self.stack[base..mid])?;
                let (ky, ay, sy) = self.intent_of(rt, &self.stack[mid..mid + rn])?;
                let add = ax | ay;
                out[0] = intent_word(ky.or(kx), add, (sx | sy) & !add);
            }
            _ => return self.fail(Fault::Operand),
        }
        self.sp = base;
        self.load(&out[..words])
    }

    fn coerce(&mut self, kind: u32, x: u32, ty: u32) -> R {
        let xt = self.type_of(x)?;
        let base = self.sp;
        self.eval(x)?;
        match kind {
            // `IntentOf`.
            0 => {
                let (k, a, s) = self.intent_of(xt, &self.stack[base..self.sp])?;
                self.sp = base;
                self.push(intent_word(k, a, s))?;
            }
            // `OutputOf`.
            1 => {
                let w = match self.ty(xt)? {
                    Ty::Output => return self.fit(base, ty),
                    Ty::Consumer => [1, self.stack[base]],
                    _ => {
                        let (k, a, s) = self.intent_of(xt, &self.stack[base..self.sp])?;
                        [0, intent_word(k, a, s)]
                    }
                };
                self.sp = base;
                self.load(&w)?;
            }
            // `BehaviorOf`: an output item held (Rule 3.7), structure 0.
            2 => {
                if !matches!(self.ty(xt)?, Ty::Output) || self.sp - base != 2 {
                    return self.fail(Fault::Operand);
                }
                let (a, b) = (self.stack[base], self.stack[base + 1]);
                self.sp = base;
                self.load(&[0, a, b])?;
            }
            // `SomeOf`: the tag, then the value.
            3 => {
                let n = self.sp - base;
                self.alloc(1)?;
                self.stack.copy_within(base..base + n, base + 1);
                self.stack[base] = 1;
            }
            _ => return self.fail(Fault::Bytecode),
        }
        self.fit(base, ty)
    }

    /// The claimable item expression `r` gives (Rule 3.11).
    fn item(&mut self, r: u32) -> R<Item> {
        let t = self.type_of(r)?;
        let base = self.sp;
        self.eval(r)?;
        let w = &self.stack[base..self.sp];
        let item = match self.ty(t)? {
            Ty::Output => output_item(w),
            Ty::Consumer => w
                .first()
                .and_then(|c| u16::try_from(*c).ok().map(Item::Consumer)),
            _ => match self.intent_of(t, w) {
                Ok((k, a, s)) => Some(intent_item(k, a, s)),
                Err(_) => None,
            },
        };
        self.sp = base;
        match item {
            Some(i) => Ok(i),
            None => self.fail(Fault::NotItem),
        }
    }

    pub(crate) fn stmt(&mut self, s: Stmt) -> R {
        let base = self.sp;
        let expr = || match s.expr {
            Some(e) => Ok(e),
            None => Err(()),
        };
        match s.tag {
            // `let`, assignment.
            0 | 1 => {
                let Ok(e) = expr() else {
                    return self.fail(Fault::Bytecode);
                };
                self.eval(e)?;
                self.store_local(s.a, base, self.sp - base)?;
            }
            // `claim`, `end`, `tap`.
            2..=4 => {
                let Ok(e) = expr() else {
                    return self.fail(Fault::Bytecode);
                };
                let item = self.item(e)?;
                let Some(act) = self.act.as_deref_mut() else {
                    return self.fail(Fault::NoReaction);
                };
                match s.tag {
                    2 => act.claim(item),
                    3 => act.end(item),
                    _ => act.tap(item),
                }
            }
            // `take`.
            5 => match self.act.as_deref_mut() {
                Some(act) => act.take(),
                None => return self.fail(Fault::NoReaction),
            },
            // A write, a scoped write, a scoped add.
            6..=8 => {
                let Ok(e) = expr() else {
                    return self.fail(Fault::Bytecode);
                };
                self.eval(e)?;
                if self.act.is_none() {
                    return self.fail(Fault::NoReaction);
                }
                self.check_state(s.a, self.sp - base)?;
                let v = &self.stack[base..self.sp];
                let Some(act) = self.act.as_deref_mut() else {
                    self.fault.record(Fault::NoReaction);
                    return Err(Flow::Fault);
                };
                match s.tag {
                    6 => act.write(s.a, v),
                    7 => act.scoped(s.a, v),
                    _ => act.add(s.a, v),
                }
            }
            // An expression for its effects.
            9 => {
                let Ok(e) = expr() else {
                    return self.fail(Fault::Bytecode);
                };
                self.eval(e)?;
            }
            _ => return self.fail(Fault::Bytecode),
        }
        self.sp = base;
        Ok(())
    }

    /// Whether the value of type `t` at `at` on the stack matches
    /// pattern `p`, binding its slots. `t` is `NONE` for a key matched
    /// inside a source's pattern.
    pub(crate) fn matches(&mut self, p: u32, at: usize, t: u32) -> R<bool> {
        self.enter()?;
        let done = self.match_node(p, at, t);
        self.depth -= 1;
        done
    }

    fn match_node(&mut self, p: u32, at: usize, t: u32) -> R<bool> {
        let Some(pat) = self.code.pattern(p) else {
            return self.fail(Fault::Bytecode);
        };
        let n = if t == NONE { 1 } else { self.words(t)? };
        if at + n > self.sp {
            return self.fail(Fault::Bytecode);
        }
        let word = self.stack.get(at).copied().unwrap_or(0);
        Ok(match pat {
            Pattern::Wild => true,
            Pattern::Bind(slot) => {
                self.store_local(slot, at, n)?;
                true
            }
            Pattern::Value { ty, constant } => {
                let l = self.layout(ty)?;
                let Some(c) = self.code.constant(constant, l.words) else {
                    return self.fail(Fault::Bytecode);
                };
                l.positions == 0
                    && l.words as usize == n
                    && c.enumerate().all(|(i, x)| self.stack[at + i] == x)
            }
            Pattern::Variant { variant, subs, .. } => {
                let Ty::Enum { variants, .. } = self.ty(t)? else {
                    return self.fail(Fault::Operand);
                };
                if word != variant {
                    return Ok(false);
                }
                let Some(fields) = variants.into_iter().nth(variant as usize) else {
                    return self.fail(Fault::Operand);
                };
                self.match_fields(subs, fields, at + 1)?
            }
            Pattern::Record { subs, .. } => {
                let Ty::Record { fields, .. } = self.ty(t)? else {
                    return self.fail(Fault::Operand);
                };
                self.match_fields(subs, fields, at)?
            }
            Pattern::Some(sub) => {
                let Ty::Option(inner) = self.ty(t)? else {
                    return self.fail(Fault::Operand);
                };
                word == 1 && self.matches(sub, at + 1, inner)?
            }
            Pattern::None => word == 0,
            Pattern::SourceKey(k) => word == k,
            // Sources are keys first, then encoder steps.
            Pattern::SourceOfKey(sub) => word < self.keys as u32 && self.matches(sub, at, NONE)?,
            Pattern::Or(subs) => {
                for sub in subs {
                    if self.matches(sub, at, t)? {
                        return Ok(true);
                    }
                }
                false
            }
        })
    }

    /// Whether each of `subs` matches its field, of `fields`, laid out
    /// from `at`.
    fn match_fields(&mut self, subs: Words<'_>, fields: Words<'_>, at: usize) -> R<bool> {
        let mut off = at;
        for (sub, f) in subs.zip(fields) {
            if !self.matches(sub, off, f)? {
                return Ok(false);
            }
            off += self.words(f)?;
        }
        Ok(true)
    }
}
