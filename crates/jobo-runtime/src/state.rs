//! Shared state (Rule 3.6) and scoped writes (Rule 6.7).
//!
//! The runtime keeps each variable's base value and the live scoped
//! writes; what a variable reads is worked out from them, never saved
//! and restored. Values are the behavior side's (`Behaviors::Value`):
//! the runtime only clones them.

use crate::claims::ActId;

/// A live scoped write, or an unused slot.
pub struct ScopedSlot<V> {
    w: Option<Scoped<V>>,
}

struct Scoped<V> {
    owner: ActId,
    var: u32,
    /// Its place in the run's sequence of writes (Rule 6.7).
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
                owner: s.owner,
                var: s.var,
                seq: s.seq,
                value: s.value.clone(),
            }),
        }
    }
}

/// The shared state of a run, in caller-given storage: the initial
/// values (kept for a reset, Rule 6.9), the base values and the slots
/// for scoped writes, at most one per variable per activation (Rule
/// 7.27).
pub struct State<'s, V> {
    initial: &'s [V],
    base: &'s mut [V],
    scoped: &'s mut [ScopedSlot<V>],
    next: u64,
}

impl<'s, V: Clone> State<'s, V> {
    /// The state at the start of a run: `base` gets `initial`.
    pub fn new(initial: &'s [V], base: &'s mut [V], scoped: &'s mut [ScopedSlot<V>]) -> Self {
        if initial.len() != base.len() {
            panic!("the base values slice is not as long as the initial values");
        }
        let mut s = State {
            initial,
            base,
            scoped,
            next: 0,
        };
        s.clear();
        s
    }

    /// What `var` reads: its latest live scoped write, or else its base
    /// value (Rule 6.7).
    pub fn read(&self, var: u32) -> &V {
        let latest = self
            .scoped
            .iter()
            .filter_map(|s| s.w.as_ref())
            .filter(|s| s.var == var)
            .max_by_key(|s| s.seq);
        match latest {
            Some(s) => &s.value,
            None => self.base(var),
        }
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
        let w = Some(Scoped {
            owner,
            var,
            seq,
            value: v,
        });
        let own = self.scoped.iter().position(|s| {
            s.w.as_ref()
                .is_some_and(|s| s.owner == owner && s.var == var)
        });
        let i = own.or_else(|| self.scoped.iter().position(|s| s.w.is_none()));
        match i {
            Some(i) => self.scoped[i].w = w,
            None => panic!("the scoped-write slice is full: the program's bound is too small"),
        }
    }

    /// Ends every scoped write of `owner`, all at once.
    pub(crate) fn end(&mut self, owner: ActId) {
        for s in self.scoped.iter_mut() {
            if s.w.as_ref().is_some_and(|s| s.owner == owner) {
                s.w = None;
            }
        }
    }

    /// Every variable at its initial value, with no scoped write.
    pub(crate) fn clear(&mut self) {
        self.base.clone_from_slice(self.initial);
        for s in self.scoped.iter_mut() {
            s.w = None;
        }
        self.next = 0;
    }
}
