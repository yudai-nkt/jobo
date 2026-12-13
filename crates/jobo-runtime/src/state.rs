//! Shared state (Rule 3.6), scoped writes (Rule 6.7) and scoped adds
//! (Rule 8.8).
//!
//! The runtime keeps each variable's base value, the live scoped writes
//! and the live scoped adds; what a variable reads is worked out from
//! them, never saved and restored. Values are the behavior side's
//! (`Behaviors::Value`): the runtime clones them, and unites them with
//! the function the caller gives.

use crate::claims::ActId;

/// A live scoped write or scoped add, or an unused slot.
pub struct ScopedSlot<V> {
    w: Option<Scoped<V>>,
}

/// Whether a slot holds a scoped write or a scoped add.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Write,
    Add,
}

struct Scoped<V> {
    kind: Kind,
    owner: ActId,
    var: u32,
    /// Its place in the run's sequence of writes (Rule 6.7); an add's is
    /// not used, since a union does not depend on order.
    seq: u64,
    value: V,
}

impl<V> Default for ScopedSlot<V> {
    fn default() -> Self {
        ScopedSlot { w: None }
    }
}

impl<V: Clone> Clone for ScopedSlot<V> {
    fn clone(&self) -> Self {
        ScopedSlot {
            w: self.w.as_ref().map(|s| Scoped {
                kind: s.kind,
                owner: s.owner,
                var: s.var,
                seq: s.seq,
                value: s.value.clone(),
            }),
        }
    }
}

/// The shared state of a run, in caller-given storage: the initial
/// values (kept for a reset, Rule 6.9), the base values, and the slots
/// for scoped writes and adds, at most one of each per variable per
/// activation (Rules 7.27, 8.8). `union` joins two values of a set.
pub struct State<'s, V> {
    initial: &'s [V],
    base: &'s mut [V],
    scoped: &'s mut [ScopedSlot<V>],
    union: fn(&mut V, &V),
    next: u64,
}

impl<'s, V: Clone> State<'s, V> {
    /// The state at the start of a run: `base` gets `initial`. The
    /// runtime calls `union` only to work out a read.
    pub fn new(
        initial: &'s [V],
        base: &'s mut [V],
        scoped: &'s mut [ScopedSlot<V>],
        union: fn(&mut V, &V),
    ) -> Self {
        if initial.len() != base.len() {
            panic!("the base values slice is not as long as the initial values");
        }
        let mut s = State {
            initial,
            base,
            scoped,
            union,
            next: 0,
        };
        s.clear();
        s
    }

    /// What `var` reads: its latest live scoped write, or else its base
    /// value (Rule 6.7), united with every live scoped add of `var`
    /// (Rule 8.8).
    pub fn read(&self, var: u32) -> V {
        let live = || {
            self.scoped
                .iter()
                .filter_map(|s| s.w.as_ref())
                .filter(move |s| s.var == var)
        };
        let latest = live()
            .filter(|s| s.kind == Kind::Write)
            .max_by_key(|s| s.seq);
        let mut v = match latest {
            Some(s) => s.value.clone(),
            None => self.base(var).clone(),
        };
        for s in live().filter(|s| s.kind == Kind::Add) {
            (self.union)(&mut v, &s.value);
        }
        v
    }

    /// The base value of `var` (`base_value`, Rule 6.7).
    pub fn base(&self, var: u32) -> &V {
        &self.base[var as usize]
    }

    /// A plain write: it changes the base value only.
    pub(crate) fn write(&mut self, var: u32, v: V) {
        self.base[var as usize] = v;
        self.next += 1;
    }

    /// A scoped write of `var` by `owner`: it ends `owner`'s earlier one,
    /// if any, and is the latest.
    pub(crate) fn scoped(&mut self, owner: ActId, var: u32, v: V) {
        let seq = self.next;
        self.next += 1;
        self.put(Kind::Write, owner, var, seq, v);
    }

    /// A scoped add to `var` by `owner`: it ends `owner`'s earlier add to
    /// `var`, if any (Rule 8.8).
    pub(crate) fn add(&mut self, owner: ActId, var: u32, v: V) {
        self.put(Kind::Add, owner, var, 0, v);
    }

    /// Puts a write or add in `owner`'s slot of that kind for `var`, or
    /// else in an unused slot.
    fn put(&mut self, kind: Kind, owner: ActId, var: u32, seq: u64, value: V) {
        let w = Some(Scoped {
            kind,
            owner,
            var,
            seq,
            value,
        });
        let own = self.scoped.iter().position(|s| {
            s.w.as_ref()
                .is_some_and(|s| s.kind == kind && s.owner == owner && s.var == var)
        });
        let i = own.or_else(|| self.scoped.iter().position(|s| s.w.is_none()));
        match i {
            Some(i) => self.scoped[i].w = w,
            None => panic!("the scoped-write slice is full: the program's bound is too small"),
        }
    }

    /// Ends every scoped write and scoped add of `owner`, all at once.
    pub(crate) fn end(&mut self, owner: ActId) {
        for s in self.scoped.iter_mut() {
            if s.w.as_ref().is_some_and(|s| s.owner == owner) {
                s.w = None;
            }
        }
    }

    /// Every variable at its initial value, with no scoped write or add.
    pub(crate) fn clear(&mut self) {
        self.base.clone_from_slice(self.initial);
        for s in self.scoped.iter_mut() {
            s.w = None;
        }
        self.next = 0;
    }
}
