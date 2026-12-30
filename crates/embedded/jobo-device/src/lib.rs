//! The engine's logic, apart from the hardware (milestone 4 design,
//! §5.3, §5.5): its storage as pools and what a program needs of each,
//! the descriptor `jobo build` reads, and [`Keyboard`], the main loop
//! that joins the input boundary, the runtime with the interpreter, and
//! delivery. The engine (plan 6b) only reads pins, talks USB and waits.
//!
//! It is linked into every firmware, so it uses no `std` and no
//! allocator, and has no `unsafe`. It never panics itself, whatever the
//! bytecode or the descriptor holds. `jobo-runtime`, which it drives,
//! panics only on a bug of Jobo itself, such as bounds the compiler got
//! wrong (CLAUDE.md; <https://github.com/yudai-nkt/jobo/issues/114>).
#![no_std]

mod descriptor;
mod keyboard;
mod link;
mod pools;
mod status;
mod wiring;

pub use descriptor::{
    DESCRIPTOR_MAGIC, DESCRIPTOR_VERSION, DESCRIPTOR_WORDS, Descriptor, DescriptorError,
};
pub use keyboard::{Keyboard, MAX_STEPS, Start};
pub use link::{Bus, UsbEvent, deliver};
pub use pools::{Capacity, NeedError, Pool, Pools, Shortfall, need};
pub use status::{Status, describe, describe_stack, open, start_run};
pub use wiring::Wiring;
