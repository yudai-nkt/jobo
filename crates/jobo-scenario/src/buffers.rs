//! The storage of one run on the development machine: every slice the
//! runtime and the interpreter take, sized for the program's bytecode.

use jobo_bytecode::{Bytecode, Layout};
use jobo_interp::{ActSlot, Fault, Interp, Sizes, Storage};
use jobo_runtime::{ActivationSlot, ClaimSlot, DeferredSlot, Runtime, ScopedSlot, State};

use crate::call::{MAX_DEPTH, MAX_STEPS, STACK};

/// Generous slot counts, until plan 3 computes the program's bounds.
const ACTIVATIONS: usize = 64;
const CLAIMS: usize = 256;

/// Every slice of one run, owned.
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
        let widest = offsets.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0);
        // At most one scoped write (Rule 7.27) and one scoped add (Rule
        // 8.8) per variable per activation.
        let scoped = ACTIVATIONS * code.states_len() as usize * 2;
        // Two deferred slots per event of the capacity (`Runtime::new`).
        let deferred = (info.deferral_capacity as usize)
            .checked_mul(2)
            .filter(|n| *n <= 1 << 16)
            .ok_or(bad)?;
        if info.indicators > 64 {
            return Err(bad);
        }
        Ok(Buffers {
            acts: vec![ActivationSlot::default(); ACTIVATIONS],
            claims: vec![ClaimSlot::default(); CLAIMS],
            deferred: vec![DeferredSlot::default(); deferred],
            base: initial.clone(),
            offsets,
            initial,
            scoped: vec![ScopedSlot::default(); scoped],
            values: vec![0; scoped * widest as usize],
            frames: vec![0; ACTIVATIONS * sizes.frame_words as usize],
            slots: vec![ActSlot::default(); ACTIVATIONS],
            stack: vec![0; STACK],
            layouts,
            max_depth: MAX_DEPTH,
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
        let rt = Runtime::new(*indicators, acts, claims, deferred, state);
        Ok((rt, interp))
    }
}
