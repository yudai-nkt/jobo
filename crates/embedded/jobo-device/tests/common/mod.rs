//! What the tests of the engine's logic share: the owner's Nape, and
//! owned storage for `Pools`.
#![allow(dead_code)]

use jobo_boundary::{EncoderState, KeyState};
use jobo_bytecode::{Bytecode, Layout};
use jobo_delivery::Report;
use jobo_device::{Capacity, Pools, need};
use jobo_interp::ActSlot;
use jobo_runtime::{ActivationSlot, ClaimSlot, DeferredSlot, HostEvent, Input, ScopedSlot, Time};

pub const STD: &[(&str, &str)] = &[
    (
        "std.behaviors",
        include_str!("../../../../../std/behaviors.jobo"),
    ),
    (
        "std.tap_hold",
        include_str!("../../../../../std/tap_hold.jobo"),
    ),
    (
        "std.boards.xiao_nrf52840",
        include_str!("../../../../../std/boards/xiao_nrf52840.jobo"),
    ),
];

/// The owner's Nape, as `jobo build` compiles it.
pub fn nape() -> Vec<u8> {
    let src = include_str!("../../../../tools/jobo-cli/tests/programs/nape.jobo");
    let a = jobo_sema::check(src, &jobo_sema::Modules(STD));
    let ir = a.ir.clone().unwrap_or_else(|| panic!("{:?}", a.lines(src)));
    jobo_ir::to_bytecode(&ir).unwrap()
}

/// Owned storage for `Pools`, `extra` elements beyond `cap` in each.
pub struct Owned {
    words: Vec<u32>,
    acts: Vec<ActivationSlot>,
    claims: Vec<ClaimSlot>,
    deferred: Vec<DeferredSlot>,
    scoped: Vec<ScopedSlot>,
    slots: Vec<ActSlot>,
    layouts: Vec<Layout>,
    keys: Vec<KeyState>,
    encoders: Vec<EncoderState>,
    stamps: Vec<Time>,
    inputs: Vec<Input>,
    backlog: Vec<(Time, Report)>,
    depth: u32,
}

impl Owned {
    pub fn new(cap: &Capacity) -> Owned {
        let n = |x: u32| x as usize;
        Owned {
            words: vec![0; n(cap.words)],
            acts: vec![ActivationSlot::default(); n(cap.activations)],
            claims: vec![ClaimSlot::default(); n(cap.claims)],
            deferred: vec![DeferredSlot::default(); n(cap.deferred)],
            scoped: vec![ScopedSlot::default(); n(cap.scoped)],
            slots: vec![ActSlot::default(); n(cap.slots)],
            layouts: vec![Layout::default(); n(cap.layouts)],
            keys: vec![KeyState::default(); n(cap.keys)],
            encoders: vec![
                EncoderState::new(jobo_bytecode::EncoderSetting {
                    resolution: 1,
                    reversed: false
                });
                n(cap.encoders)
            ],
            stamps: vec![0; n(cap.held)],
            inputs: vec![Input::Host(HostEvent::Suspend); n(cap.held)],
            backlog: vec![(0, Report::default()); n(cap.backlog)],
            depth: cap.depth,
        }
    }

    pub fn pools(&mut self) -> Pools<'_> {
        Pools {
            words: &mut self.words,
            acts: &mut self.acts,
            claims: &mut self.claims,
            deferred: &mut self.deferred,
            scoped: &mut self.scoped,
            slots: &mut self.slots,
            layouts: &mut self.layouts,
            keys: &mut self.keys,
            encoders: &mut self.encoders,
            stamps: &mut self.stamps,
            inputs: &mut self.inputs,
            backlog: &mut self.backlog,
            depth: self.depth,
        }
    }
}

pub fn need_of(bytes: &[u8]) -> Capacity {
    let code = Bytecode::new(bytes).unwrap();
    let mut layouts = vec![Layout::default(); code.types_len() as usize];
    need(&code, &mut layouts).unwrap()
}
