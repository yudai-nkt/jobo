//! The engine's pools, as static arrays (plan 6b, owner's decision 7).

use jobo_boundary::{EncoderState, KeyState};
use jobo_bytecode::Layout;
use jobo_delivery::Report;
use jobo_device::{Capacity, Pools};
use jobo_interp::ActSlot;
use jobo_runtime::{ActivationSlot, ClaimSlot, DeferredSlot, Input, ScopedSlot, Time};
use static_cell::ConstStaticCell;

/// What the engine has of each pool. `jobo build` reads it from the
/// descriptor; [`take`] gives exactly this.
pub const CAPACITY: Capacity = Capacity {
    words: 8192,
    activations: 256,
    claims: 512,
    deferred: 512,
    scoped: 256,
    slots: 256,
    layouts: 512,
    keys: 128,
    encoders: 16,
    held: 1024,
    backlog: 512,
    // Measured at bring-up (`docs/implementation/bring-up.md`, check 5).
    depth: 491,
};

const fn n(c: u32) -> usize {
    c as usize
}

static WORDS: ConstStaticCell<[u32; n(CAPACITY.words)]> =
    ConstStaticCell::new([0; n(CAPACITY.words)]);
static ACTS: ConstStaticCell<[ActivationSlot; n(CAPACITY.activations)]> =
    ConstStaticCell::new([ActivationSlot::EMPTY; n(CAPACITY.activations)]);
static CLAIMS: ConstStaticCell<[ClaimSlot; n(CAPACITY.claims)]> =
    ConstStaticCell::new([ClaimSlot::EMPTY; n(CAPACITY.claims)]);
static DEFERRED: ConstStaticCell<[DeferredSlot; n(CAPACITY.deferred)]> =
    ConstStaticCell::new([DeferredSlot::EMPTY; n(CAPACITY.deferred)]);
static SCOPED: ConstStaticCell<[ScopedSlot; n(CAPACITY.scoped)]> =
    ConstStaticCell::new([ScopedSlot::EMPTY; n(CAPACITY.scoped)]);
static SLOTS: ConstStaticCell<[ActSlot; n(CAPACITY.slots)]> =
    ConstStaticCell::new([ActSlot::EMPTY; n(CAPACITY.slots)]);
static LAYOUTS: ConstStaticCell<[Layout; n(CAPACITY.layouts)]> =
    ConstStaticCell::new([Layout::EMPTY; n(CAPACITY.layouts)]);
static KEYS: ConstStaticCell<[KeyState; n(CAPACITY.keys)]> =
    ConstStaticCell::new([KeyState::EMPTY; n(CAPACITY.keys)]);
static ENCODERS: ConstStaticCell<[EncoderState; n(CAPACITY.encoders)]> =
    ConstStaticCell::new([EncoderState::EMPTY; n(CAPACITY.encoders)]);
static STAMPS: ConstStaticCell<[Time; n(CAPACITY.held)]> =
    ConstStaticCell::new([0; n(CAPACITY.held)]);
static INPUTS: ConstStaticCell<[Input; n(CAPACITY.held)]> =
    ConstStaticCell::new([Input::EMPTY; n(CAPACITY.held)]);
static BACKLOG: ConstStaticCell<[(Time, Report); n(CAPACITY.backlog)]> =
    ConstStaticCell::new([(0, Report::EMPTY); n(CAPACITY.backlog)]);

/// The pools. Called once, at start-up: a second call panics.
pub fn take() -> Pools<'static> {
    Pools {
        words: WORDS.take(),
        acts: ACTS.take(),
        claims: CLAIMS.take(),
        deferred: DEFERRED.take(),
        scoped: SCOPED.take(),
        slots: SLOTS.take(),
        layouts: LAYOUTS.take(),
        keys: KEYS.take(),
        encoders: ENCODERS.take(),
        stamps: STAMPS.take(),
        inputs: INPUTS.take(),
        backlog: BACKLOG.take(),
        depth: CAPACITY.depth,
    }
}
