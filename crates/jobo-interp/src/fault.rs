//! Ill-formed IR, which an accepted program's lowering never produces:
//! it is recorded and reported, never answered with a made-up value. A
//! panic would stop a browser page (CLAUDE.md), so it is data.

use std::cell::Cell;

/// What was wrong with the IR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// A value of the wrong kind for an operation, a field or a
    /// condition.
    Operand,
    /// A local slot outside the frame.
    Slot,
    /// A function, behavior or block number outside the program.
    Callable,
    /// The keymap gave a value that is not a behavior.
    NotBehavior,
    /// `claim`, `end` or `tap` of a value that is no output item.
    NotItem,
    /// `claim`, `end`, `tap` or `take` outside a behavior's reaction: in
    /// a keymap, an indicator's binding or a wait's guard, which the
    /// effect checks keep pure (Rules 5.3, 6.5).
    NoReaction,
    /// Shared state read where none is given: a function called with
    /// neither a reaction nor a view of the state.
    NoState,
}

/// The first fault of a run.
#[derive(Debug, Default)]
pub(crate) struct First(Cell<Option<Fault>>);

impl First {
    /// Records `f` unless a fault was recorded before.
    pub(crate) fn record(&self, f: Fault) {
        if self.0.get().is_none() {
            self.0.set(Some(f));
        }
    }

    pub(crate) fn get(&self) -> Option<Fault> {
        self.0.get()
    }
}
