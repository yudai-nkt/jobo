//! The engine's storage: one pool per kind of slot and one pool of
//! words (owner's choice in plan 6a; `docs/implementation/engine.md`).
//! A pool's capacity is a count, which means the same on the development
//! machine and on the MCU, so `jobo build` and the engine compare the
//! same numbers.

use jobo_boundary::{EncoderState, KeyState, held_capacity};
use jobo_bytecode::{Bytecode, Layout};
use jobo_delivery::{Report, backlog_len};
use jobo_interp::{ActSlot, Sizes};
use jobo_runtime::{ActivationSlot, ClaimSlot, DeferredSlot, Input, ScopedSlot, Time};

/// A pool of the engine's storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    /// Words: frames, the value stack, shared state.
    Words,
    Activations,
    Claims,
    Deferred,
    Scoped,
    /// The interpreter's activation slots.
    Slots,
    /// Type layouts.
    Layouts,
    Keys,
    Encoders,
    /// Input events held by the input boundary.
    Held,
    /// The output backlog.
    Backlog,
    /// The nesting levels the engine's native stack holds: not a slice,
    /// since the interpreter nests on the stack
    /// (`docs/implementation/engine.md`).
    Depth,
}

impl Pool {
    /// The pool's name in messages, the same for `jobo build` and the
    /// engine's diagnostics.
    pub fn name(self) -> &'static str {
        match self {
            Pool::Words => "words",
            Pool::Activations => "activations",
            Pool::Claims => "claims",
            Pool::Deferred => "deferred-event slots",
            Pool::Scoped => "scoped-write slots",
            Pool::Slots => "interpreter slots",
            Pool::Layouts => "type layouts",
            Pool::Keys => "keys",
            Pool::Encoders => "encoders",
            Pool::Held => "held input events",
            Pool::Backlog => "backlog report slots",
            Pool::Depth => "nesting levels",
        }
    }
}

/// The size of each pool, in its elements: what an engine has, or what
/// a program needs. Its fields are in the descriptor's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capacity {
    pub words: u32,
    pub activations: u32,
    pub claims: u32,
    pub deferred: u32,
    pub scoped: u32,
    pub slots: u32,
    pub layouts: u32,
    pub keys: u32,
    pub encoders: u32,
    pub held: u32,
    pub backlog: u32,
    pub depth: u32,
}

/// A pool too small for a program: what it needs and what there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortfall {
    pub pool: Pool,
    pub need: u32,
    pub have: u32,
}

impl Capacity {
    /// The pools, in the descriptor's order.
    pub const POOLS: [Pool; 12] = [
        Pool::Words,
        Pool::Activations,
        Pool::Claims,
        Pool::Deferred,
        Pool::Scoped,
        Pool::Slots,
        Pool::Layouts,
        Pool::Keys,
        Pool::Encoders,
        Pool::Held,
        Pool::Backlog,
        Pool::Depth,
    ];

    pub fn get(&self, pool: Pool) -> u32 {
        *self.field(pool)
    }

    pub fn set(&mut self, pool: Pool, n: u32) {
        *self.field_mut(pool) = n;
    }

    fn field(&self, pool: Pool) -> &u32 {
        match pool {
            Pool::Words => &self.words,
            Pool::Activations => &self.activations,
            Pool::Claims => &self.claims,
            Pool::Deferred => &self.deferred,
            Pool::Scoped => &self.scoped,
            Pool::Slots => &self.slots,
            Pool::Layouts => &self.layouts,
            Pool::Keys => &self.keys,
            Pool::Encoders => &self.encoders,
            Pool::Held => &self.held,
            Pool::Backlog => &self.backlog,
            Pool::Depth => &self.depth,
        }
    }

    fn field_mut(&mut self, pool: Pool) -> &mut u32 {
        match pool {
            Pool::Words => &mut self.words,
            Pool::Activations => &mut self.activations,
            Pool::Claims => &mut self.claims,
            Pool::Deferred => &mut self.deferred,
            Pool::Scoped => &mut self.scoped,
            Pool::Slots => &mut self.slots,
            Pool::Layouts => &mut self.layouts,
            Pool::Keys => &mut self.keys,
            Pool::Encoders => &mut self.encoders,
            Pool::Held => &mut self.held,
            Pool::Backlog => &mut self.backlog,
            Pool::Depth => &mut self.depth,
        }
    }

    /// Whether every pool of `self` holds what `need` asks; the first
    /// that does not, in the descriptor's order.
    pub fn fits(&self, need: &Capacity) -> Result<(), Shortfall> {
        for pool in Capacity::POOLS {
            let (need, have) = (need.get(pool), self.get(pool));
            if need > have {
                return Err(Shortfall { pool, need, have });
            }
        }
        Ok(())
    }
}

/// Why a program's needs could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedError {
    /// The layouts given as scratch are fewer than the program's types,
    /// this many.
    Layouts(u32),
    /// The bytecode does not read, or a size overflows.
    Bytecode,
}

/// The engine's storage, as the caller's slices.
pub struct Pools<'a> {
    pub words: &'a mut [u32],
    pub acts: &'a mut [ActivationSlot],
    pub claims: &'a mut [ClaimSlot],
    pub deferred: &'a mut [DeferredSlot],
    pub scoped: &'a mut [ScopedSlot],
    pub slots: &'a mut [ActSlot],
    pub layouts: &'a mut [Layout],
    pub keys: &'a mut [KeyState],
    pub encoders: &'a mut [EncoderState],
    pub stamps: &'a mut [Time],
    pub inputs: &'a mut [Input],
    pub backlog: &'a mut [(Time, Report)],
    /// The nesting levels the caller's stack holds.
    pub depth: u32,
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Pools<'_> {
    /// What these slices hold. The held events need both a stamp and an
    /// input, so the shorter of the two counts.
    pub fn capacity(&self) -> Capacity {
        Capacity {
            words: count(self.words.len()),
            activations: count(self.acts.len()),
            claims: count(self.claims.len()),
            deferred: count(self.deferred.len()),
            scoped: count(self.scoped.len()),
            slots: count(self.slots.len()),
            layouts: count(self.layouts.len()),
            keys: count(self.keys.len()),
            encoders: count(self.encoders.len()),
            held: count(self.stamps.len().min(self.inputs.len())),
            backlog: count(self.backlog.len()),
            depth: self.depth,
        }
    }
}

/// What a program needs, with the interpreter's sizes and the words of
/// its shared state, which [`crate::Keyboard::new`] uses to split the
/// word pool.
pub(crate) struct Needs {
    pub capacity: Capacity,
    pub sizes: Sizes,
    pub state_words: u32,
}

/// The most indicators the runtime keeps (in one word).
const MAX_INDICATORS: u16 = 64;

pub(crate) fn needs(code: &Bytecode<'_>, layouts: &mut [Layout]) -> Result<Needs, NeedError> {
    let types = code.types_len();
    let layouts = layouts
        .get_mut(..types as usize)
        .ok_or(NeedError::Layouts(types))?;
    let bad = NeedError::Bytecode;
    let sizes = Sizes::of(code, layouts).ok_or(bad)?;
    let info = code.info().ok_or(bad)?;
    let timing = code.timing().ok_or(bad)?;
    if info.indicators > MAX_INDICATORS {
        return Err(bad);
    }
    let mut state_words: u32 = 0;
    for i in 0..code.states_len() {
        let (t, _) = code.state(i).ok_or(bad)?;
        let n = layouts.get(t as usize).ok_or(bad)?.words;
        state_words = state_words.checked_add(n).ok_or(bad)?;
    }
    let frames = sizes
        .activations
        .checked_mul(sizes.frame_words)
        .ok_or(bad)?;
    // Frames, the value stack, the scoped values, the variables'
    // offsets, and their initial and base values.
    let words = [
        frames,
        sizes.stack,
        sizes.values,
        code.states_len().checked_add(1).ok_or(bad)?,
        state_words,
        state_words,
    ]
    .iter()
    .try_fold(0u32, |a, &b| a.checked_add(b))
    .ok_or(bad)?;
    let held = held_capacity(
        info.keys,
        info.encoders,
        timing.latency,
        timing.scan_period,
        false,
    );
    Ok(Needs {
        capacity: Capacity {
            words,
            activations: sizes.activations,
            claims: sizes.claims,
            deferred: sizes.deferred,
            scoped: sizes.scoped,
            slots: sizes.activations,
            layouts: types,
            keys: u32::from(info.keys),
            encoders: u32::from(info.encoders),
            held: u32::try_from(held).map_err(|_| bad)?,
            backlog: u32::try_from(backlog_len(info.burst)).map_err(|_| bad)?,
            depth: info.depth,
        },
        sizes,
        state_words,
    })
}

/// What `code` needs of each pool: exactly what
/// [`crate::Keyboard::new`] takes. `layouts` is scratch, at least one
/// entry per type of the program.
pub fn need(code: &Bytecode<'_>, layouts: &mut [Layout]) -> Result<Capacity, NeedError> {
    needs(code, layouts).map(|n| n.capacity)
}
