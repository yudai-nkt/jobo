//! The engine's pools are `static` arrays: every element has a `const`
//! empty value (plan 6b, Task 1).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_boundary::{EncoderState, KeyState};
use jobo_bytecode::Layout;
use jobo_delivery::Report;
use jobo_device::{Capacity, Pools};
use jobo_interp::ActSlot;
use jobo_runtime::{ActivationSlot, ClaimSlot, DeferredSlot, Input, Key, ScopedSlot, Time};

const N: usize = 4;

const ACTS: [ActivationSlot; N] = [ActivationSlot::EMPTY; N];
const CLAIMS: [ClaimSlot; N] = [ClaimSlot::EMPTY; N];
const DEFERRED: [DeferredSlot; N] = [DeferredSlot::EMPTY; N];
const SCOPED: [ScopedSlot; N] = [ScopedSlot::EMPTY; N];
const SLOTS: [ActSlot; N] = [ActSlot::EMPTY; N];
const LAYOUTS: [Layout; N] = [Layout::EMPTY; N];
const KEYS: [KeyState; N] = [KeyState::EMPTY; N];
const ENCODERS: [EncoderState; N] = [EncoderState::EMPTY; N];
const INPUTS: [Input; N] = [Input::EMPTY; N];
const BACKLOG: [(Time, Report); N] = [(0, Report::EMPTY); N];

#[test]
fn pools_from_consts() {
    let mut words = [0u32; N];
    let (mut acts, mut claims, mut deferred, mut scoped) = (ACTS, CLAIMS, DEFERRED, SCOPED);
    let (mut slots, mut layouts, mut keys, mut encoders) = (SLOTS, LAYOUTS, KEYS, ENCODERS);
    let (mut stamps, mut inputs, mut backlog) = ([0 as Time; N], INPUTS, BACKLOG);
    let pools = Pools {
        words: &mut words,
        acts: &mut acts,
        claims: &mut claims,
        deferred: &mut deferred,
        scoped: &mut scoped,
        slots: &mut slots,
        layouts: &mut layouts,
        keys: &mut keys,
        encoders: &mut encoders,
        stamps: &mut stamps,
        inputs: &mut inputs,
        backlog: &mut backlog,
        depth: 7,
    };
    let n = N as u32;
    assert_eq!(
        pools.capacity(),
        Capacity {
            words: n,
            activations: n,
            claims: n,
            deferred: n,
            scoped: n,
            slots: n,
            layouts: n,
            keys: n,
            encoders: n,
            held: n,
            backlog: n,
            depth: 7,
        }
    );
}

#[test]
fn empty_is_default() {
    assert_eq!(Layout::EMPTY, Layout::default());
    assert_eq!(Report::EMPTY, Report::default());
    assert_eq!(Input::EMPTY, Input::Press(Key(0)));
    let debug = |a: &dyn core::fmt::Debug, b: &dyn core::fmt::Debug| {
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    };
    debug(&ActivationSlot::EMPTY, &ActivationSlot::default());
    debug(&ClaimSlot::EMPTY, &ClaimSlot::default());
    debug(&DeferredSlot::EMPTY, &DeferredSlot::default());
    debug(&ScopedSlot::EMPTY, &ScopedSlot::default());
    debug(&ActSlot::EMPTY, &ActSlot::default());
    debug(&KeyState::EMPTY, &KeyState::default());
    debug(
        &EncoderState::EMPTY,
        &EncoderState::new(jobo_bytecode::EncoderSetting {
            resolution: 1,
            reversed: false,
        }),
    );
}
