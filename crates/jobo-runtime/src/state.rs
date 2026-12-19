//! Shared state (Rule 3.6), scoped writes (Rule 6.7) and scoped adds
//! (Rule 8.8).
//!
//! The runtime keeps each variable's base value, the live scoped writes
//! and the live scoped adds; what a variable reads is worked out from
//! them, never saved and restored. Values are the behavior side's
//! (`Behaviors::Value`): the runtime clones them, and unites them with
//! the function the caller gives.

use crate::claims::ActId;

/// A live scoped write or scoped add, or an unused slot. Its value's
/// words are kept in the slice `State` is given, at the slot's place.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScopedSlot {
    w: Option<Scoped>,
}

impl ScopedSlot {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub const EMPTY: ScopedSlot = ScopedSlot { w: None };
}

/// Whether a slot holds a scoped write or a scoped add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Write,
    Add,
}

#[derive(Debug, Clone, Copy)]
struct Scoped {
    kind: Kind,
    owner: ActId,
    var: u32,
    /// Its place in the run's sequence of writes (Rule 6.7); an add's is
    /// not used, since a union does not depend on order.
    seq: u64,
}

/// The shared state of a run, in caller-given storage: each variable's
/// place among the words, the initial values (kept for a reset, Rule
/// 6.9), the base values, and the slots for scoped writes and adds, at
/// most one of each per variable per activation (Rules 7.27, 8.8), with
/// their values' words. A value is the behavior side's words; the
/// runtime copies them, and unites two values of a set as bits (a set
/// is a bit set, milestone 4 design §5.1).
pub struct State<'s> {
    offsets: &'s [u32],
    initial: &'s [u32],
    base: &'s mut [u32],
    scoped: &'s mut [ScopedSlot],
    values: &'s mut [u32],
    /// The words of the widest variable: each slot's share of `values`.
    widest: usize,
    next: u64,
}

impl<'s> State<'s> {
    /// The state at the start of a run. Variable `v` is the words
    /// `offsets[v]..offsets[v + 1]` of `initial` and `base`; `values`
    /// holds, for each slot of `scoped`, as many words as the widest
    /// variable.
    pub fn new(
        offsets: &'s [u32],
        initial: &'s [u32],
        base: &'s mut [u32],
        scoped: &'s mut [ScopedSlot],
        values: &'s mut [u32],
    ) -> Self {
        let words = offsets.last().copied().unwrap_or(0) as usize;
        if initial.len() != words || base.len() != words {
            panic!("the initial and base values are not as long as the variables' words");
        }
        if offsets.windows(2).any(|w| w[0] > w[1]) {
            panic!("the variables' offsets go back");
        }
        let widest = offsets
            .windows(2)
            .map(|w| (w[1] - w[0]) as usize)
            .max()
            .unwrap_or(0);
        if values.len() < scoped.len() * widest {
            panic!("the scoped values slice is too short for the scoped slots");
        }
        let mut s = State {
            offsets,
            initial,
            base,
            scoped,
            values,
            widest,
            next: 0,
        };
        s.clear();
        s
    }

    /// The number of variables.
    pub fn len(&self) -> u32 {
        self.offsets.len().saturating_sub(1) as u32
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The words of `var` among the variables' words.
    fn span(&self, var: u32) -> core::ops::Range<usize> {
        let v = var as usize;
        match (self.offsets.get(v), self.offsets.get(v + 1)) {
            (Some(&a), Some(&b)) => a as usize..b as usize,
            _ => panic!("no such shared state variable"),
        }
    }

    /// Slot `i`'s value, `n` words.
    fn value(&self, i: usize, n: usize) -> &[u32] {
        &self.values[i * self.widest..i * self.widest + n]
    }

    /// Writes what `var` reads into `out`: its latest live scoped write,
    /// or else its base value (Rule 6.7), united with every live scoped
    /// add of `var` (Rule 8.8).
    pub fn read(&self, var: u32, out: &mut [u32]) {
        let span = self.span(var);
        let n = span.len();
        let out = &mut out[..n];
        let live = || {
            self.scoped
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.w.map(|w| (i, w)))
                .filter(move |(_, s)| s.var == var)
        };
        let latest = live()
            .filter(|(_, s)| s.kind == Kind::Write)
            .max_by_key(|(_, s)| s.seq);
        match latest {
            Some((i, _)) => out.copy_from_slice(self.value(i, n)),
            None => out.copy_from_slice(&self.base[span]),
        }
        for (i, _) in live().filter(|(_, s)| s.kind == Kind::Add) {
            for (o, x) in out.iter_mut().zip(self.value(i, n)) {
                *o |= *x;
            }
        }
    }

    /// The base value of `var` (`base_value`, Rule 6.7).
    pub fn base(&self, var: u32) -> &[u32] {
        &self.base[self.span(var)]
    }

    /// A plain write: it changes the base value only.
    pub(crate) fn write(&mut self, var: u32, v: &[u32]) {
        let span = self.span(var);
        self.base[span].copy_from_slice(v);
        self.next += 1;
    }

    /// A scoped write of `var` by `owner`: it ends `owner`'s earlier one,
    /// if any, and is the latest.
    pub(crate) fn scoped(&mut self, owner: ActId, var: u32, v: &[u32]) {
        let seq = self.next;
        self.next += 1;
        self.put(Kind::Write, owner, var, seq, v);
    }

    /// A scoped add to `var` by `owner`: it ends `owner`'s earlier add to
    /// `var`, if any (Rule 8.8).
    pub(crate) fn add(&mut self, owner: ActId, var: u32, v: &[u32]) {
        self.put(Kind::Add, owner, var, 0, v);
    }

    /// Puts a write or add in `owner`'s slot of that kind for `var`, or
    /// else in an unused slot.
    fn put(&mut self, kind: Kind, owner: ActId, var: u32, seq: u64, value: &[u32]) {
        let n = self.span(var).len();
        let own = self.scoped.iter().position(|s| {
            s.w.is_some_and(|s| s.kind == kind && s.owner == owner && s.var == var)
        });
        let i = own.or_else(|| self.scoped.iter().position(|s| s.w.is_none()));
        let Some(i) = i else {
            panic!("the scoped-write slice is full: the program's bound is too small");
        };
        self.scoped[i].w = Some(Scoped {
            kind,
            owner,
            var,
            seq,
        });
        let w = self.widest;
        self.values[i * w..i * w + n].copy_from_slice(value);
    }

    /// Ends every scoped write and scoped add of `owner`, all at once.
    pub(crate) fn end(&mut self, owner: ActId) {
        for s in self.scoped.iter_mut() {
            if s.w.is_some_and(|s| s.owner == owner) {
                s.w = None;
            }
        }
    }

    /// Every variable at its initial value, with no scoped write or add.
    pub(crate) fn clear(&mut self) {
        self.base.copy_from_slice(self.initial);
        for s in self.scoped.iter_mut() {
            s.w = None;
        }
        self.next = 0;
    }
}

/// The scoped slots a program needs: one scoped write (Rule 6.7) and one
/// scoped add (Rule 8.8) per variable per activation. `None` if it
/// overflows.
pub fn scoped_slots(activations: u32, states: u32) -> Option<u32> {
    activations.checked_mul(states)?.checked_mul(2)
}
