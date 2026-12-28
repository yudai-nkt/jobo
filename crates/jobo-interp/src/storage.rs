//! The storage the caller gives the interpreter: nothing is allocated
//! (milestone 4 design, §5.3). [`Sizes`] gives every slice's length from
//! the program's bounds (Rule 7.27), the runtime's slices included.

use jobo_bytecode::{Bytecode, Layout, MAX_NESTING};

/// What the interpreter runs in.
pub struct Storage<'s> {
    /// One frame of `Sizes::frame_words` words per activation, by
    /// activation number: its locals while it runs, or what its code
    /// became.
    pub frames: &'s mut [u32],
    /// One slot per activation, by activation number.
    pub slots: &'s mut [ActSlot],
    /// The value stack: temporaries, and the locals of called functions.
    pub stack: &'s mut [u32],
    /// One entry per type of the program.
    pub layouts: &'s mut [Layout],
    /// The deepest nesting of calls and expressions. Jobo has no
    /// recursion (Rule 7.16), so only damaged bytecode reaches it; it
    /// keeps the Rust stack bounded.
    pub max_depth: u32,
    /// The most expressions one call or reaction evaluates. Every loop
    /// is bounded (Rule 7.16), so only damaged bytecode reaches it.
    pub max_steps: u32,
}

/// What an activation is doing between reactions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SlotKind {
    #[default]
    Free,
    /// A declared behavior, waiting in a block.
    Decl,
    /// An output item held while its press is (Rule 3.7); the item's two
    /// words are the frame's first.
    Hold,
    /// Its code became another behavior, whose words are in the frame,
    /// until the runtime starts it (Rule 5.10).
    Successor,
}

/// One activation's state between reactions.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActSlot {
    pub(crate) kind: SlotKind,
    /// The declared behavior, by index.
    pub(crate) behavior: u32,
    /// Its own input source, by index.
    pub(crate) source: u16,
    /// The block it waits in.
    pub(crate) block: u32,
}

impl ActSlot {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub const EMPTY: ActSlot = ActSlot {
        kind: SlotKind::Free,
        behavior: 0,
        source: 0,
        block: 0,
    };
}

/// The length of every slice one run takes, in its elements, from the
/// bounds the bytecode carries (Rule 7.27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// Activations: one per input source (Rule 5.14); resident
    /// activations are not implemented.
    pub activations: u32,
    /// The runtime's claim slots: each activation's bound.
    pub claims: u32,
    /// The runtime's deferred slots (`jobo_runtime::deferred_slots`).
    pub deferred: u32,
    /// The runtime's scoped slots (`jobo_runtime::scoped_slots`).
    pub scoped: u32,
    /// The words of the scoped slots' values: the widest variable's per
    /// slot.
    pub values: u32,
    /// The words of one activation's frame: the most of any behavior's
    /// locals, a behavior value (`1 + behavior_data`), and a held item.
    pub frame_words: u32,
    /// The words of the value stack.
    pub stack: u32,
    /// The deepest nesting, `Storage::max_depth`.
    pub depth: u32,
    /// The number of types, the entries of `Storage::layouts`.
    pub types: u32,
}

impl Sizes {
    /// The sizes of `code`, using `layouts` (at least one entry per
    /// type) as scratch; `None` if the bytecode is ill-formed or a size
    /// overflows.
    pub fn of(code: &Bytecode<'_>, layouts: &mut [Layout]) -> Option<Sizes> {
        let types = code.types_len();
        let layouts = layouts.get_mut(..types as usize)?;
        code.layouts(layouts)?;
        let info = code.info()?;
        // The interpreter recurses once per level of nesting: more than
        // its native stack is sized for is damaged bytecode.
        if info.depth > MAX_NESTING {
            return None;
        }
        let mut frame = info.behavior_data.checked_add(1)?.max(2);
        for i in 0..code.behaviors_len() {
            let b = code.behavior(i)?;
            let mut words = 0u32;
            for t in b.local_types {
                words = words.checked_add(layouts.get(t as usize)?.words)?;
            }
            frame = frame.max(words);
        }
        let activations = (info.encoders as u32)
            .checked_mul(2)?
            .checked_add(info.keys as u32)?;
        let mut widest = 0u32;
        for i in 0..code.states_len() {
            let (t, _) = code.state(i)?;
            widest = widest.max(layouts.get(t as usize)?.words);
        }
        let scoped = jobo_runtime::scoped_slots(activations, code.states_len())?;
        Some(Sizes {
            activations,
            claims: activations.checked_mul(info.claims)?,
            deferred: jobo_runtime::deferred_slots(
                info.deferral_capacity,
                info.handovers,
                activations,
            )?,
            scoped,
            values: scoped.checked_mul(widest)?,
            frame_words: frame,
            stack: info.stack,
            depth: info.depth,
            types,
        })
    }
}
