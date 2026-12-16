//! The storage of one run on the development machine: every slice the
//! runtime and the interpreter take, sized for the program's bytecode.

use jobo_bytecode::{Bytecode, Layout};
use jobo_interp::{ActSlot, Fault, Interp, Sizes, Storage};
use jobo_runtime::{ActivationSlot, ClaimSlot, DeferredSlot, Runtime, ScopedSlot, State};

use crate::call::MAX_STEPS;

/// The most elements the development machine gives one slice: more is
/// damaged bytecode, or a program no keyboard could hold.
const MOST: u32 = 1 << 24;

/// Every slice of one run, owned, each exactly as long as the program's
/// bounds say (`Sizes`).
pub struct Buffers {
    pub acts: Vec<ActivationSlot>,
    pub claims: Vec<ClaimSlot>,
    pub deferred: Vec<DeferredSlot>,
    /// Each shared state variable's first word, and the end.
    pub offsets: Vec<u32>,
    pub initial: Vec<u32>,
    pub base: Vec<u32>,
    pub scoped: Vec<ScopedSlot>,
    pub values: Vec<u32>,
    pub frames: Vec<u32>,
    pub slots: Vec<ActSlot>,
    pub stack: Vec<u32>,
    pub layouts: Vec<Layout>,
    /// The deepest nesting the interpreter may reach.
    pub max_depth: u32,
    /// The deferral capacity (Rule 5.13).
    pub capacity: u32,
    indicators: u16,
}

impl Buffers {
    /// The slices for a run of `code`, with its shared state at its
    /// initial values.
    pub fn new(code: &Bytecode<'_>) -> Result<Buffers, Fault> {
        let bad = Fault::Bytecode;
        let mut layouts = vec![Layout::default(); code.types_len() as usize];
        let sizes = Sizes::of(code, &mut layouts).ok_or(bad)?;
        let info = code.info().ok_or(bad)?;
        let mut offsets = vec![0];
        let mut initial = Vec::new();
        for i in 0..code.states_len() {
            let (t, c) = code.state(i).ok_or(bad)?;
            let n = layouts.get(t as usize).ok_or(bad)?.words;
            initial.extend(code.constant(c, n).ok_or(bad)?);
            offsets.push(initial.len() as u32);
        }
        if info.indicators > 64 {
            return Err(bad);
        }
        let frames = sizes
            .activations
            .checked_mul(sizes.frame_words)
            .ok_or(bad)?;
        let all = [
            sizes.activations,
            sizes.claims,
            sizes.deferred,
            sizes.scoped,
            sizes.values,
            frames,
            sizes.stack,
        ];
        if all.iter().any(|x| *x > MOST) {
            return Err(Fault::Storage);
        }
        let n = |x: u32| x as usize;
        Ok(Buffers {
            acts: vec![ActivationSlot::default(); n(sizes.activations)],
            claims: vec![ClaimSlot::default(); n(sizes.claims)],
            deferred: vec![DeferredSlot::default(); n(sizes.deferred)],
            base: initial.clone(),
            offsets,
            initial,
            scoped: vec![ScopedSlot::default(); n(sizes.scoped)],
            values: vec![0; n(sizes.values)],
            frames: vec![0; n(frames)],
            slots: vec![ActSlot::default(); n(sizes.activations)],
            stack: vec![0; n(sizes.stack)],
            layouts,
            max_depth: sizes.depth,
            capacity: info.deferral_capacity,
            indicators: info.indicators,
        })
    }

    /// The interpreter's storage.
    pub fn storage(&mut self) -> Storage<'_> {
        Storage {
            frames: &mut self.frames,
            slots: &mut self.slots,
            stack: &mut self.stack,
            layouts: &mut self.layouts,
            max_depth: self.max_depth,
            max_steps: MAX_STEPS,
        }
    }

    /// The runtime and the interpreter of a run of `code` over these
    /// slices.
    pub fn run<'b, 'p>(
        &'b mut self,
        code: Bytecode<'p>,
    ) -> Result<(Runtime<'b, Interp<'p, 'b>>, Interp<'p, 'b>), Fault> {
        let Buffers {
            acts,
            claims,
            deferred,
            offsets,
            initial,
            base,
            scoped,
            values,
            frames,
            slots,
            stack,
            layouts,
            max_depth,
            capacity,
            indicators,
        } = self;
        let interp = Interp::new(
            code,
            Storage {
                frames,
                slots,
                stack,
                layouts,
                max_depth: *max_depth,
                max_steps: MAX_STEPS,
            },
        )?;
        let state = State::new(offsets, initial, base, scoped, values);
        let rt = Runtime::new(*indicators, acts, claims, deferred, *capacity, state);
        Ok((rt, interp))
    }
}
