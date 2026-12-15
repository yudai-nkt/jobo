//! The storage the caller gives the interpreter: nothing is allocated
//! (milestone 4 design, §5.3). The sizes come from the program's bounds
//! (Rule 7.27); until plan 3 computes them, a host gives generous ones.

use jobo_bytecode::{Bytecode, Layout};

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

/// The sizes a program's bytecode fixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// The words of one activation's frame: the most of any behavior's
    /// locals, a behavior value (`1 + behavior_data`), and a held item.
    pub frame_words: u32,
    /// The number of types, the entries of `Storage::layouts`.
    pub types: u32,
}

impl Sizes {
    /// The sizes of `code`, using `layouts` (at least one entry per
    /// type) as scratch; `None` if the bytecode is ill-formed.
    pub fn of(code: &Bytecode<'_>, layouts: &mut [Layout]) -> Option<Sizes> {
        let types = code.types_len();
        let layouts = layouts.get_mut(..types as usize)?;
        code.layouts(layouts)?;
        let info = code.info()?;
        let mut frame = info.behavior_data.checked_add(1)?.max(2);
        for i in 0..code.behaviors_len() {
            let b = code.behavior(i)?;
            let mut words = 0u32;
            for t in b.local_types {
                words = words.checked_add(layouts.get(t as usize)?.words)?;
            }
            frame = frame.max(words);
        }
        Some(Sizes {
            frame_words: frame,
            types,
        })
    }
}
