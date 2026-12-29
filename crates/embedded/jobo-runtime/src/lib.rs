//! The runtime: the semantics of chapters 3 and 5 of the specification,
//! over timestamped input events (design §5.2). It is linked into every
//! firmware, so it uses no `std` and no allocator: the caller gives it
//! its storage, sized from the program's bounds (Rule 7.27).
//!
//! It panics only on a bug of Jobo itself: bounds the compiler got
//! wrong, a check sema missed, a bytecode the writer laid out wrong, or a
//! caller that gives time out of order. A defect of the program is a
//! compile error or a start-up status, never a panic (CLAUDE.md;
//! <https://github.com/yudai-nkt/jobo/issues/114>).
#![no_std]

mod behaviors;
mod claims;
mod defer;
mod event;
mod host;
mod order;
mod queue;
mod run;
mod state;

pub use behaviors::{Behaviors, Ending, Event, Offer, Reaction, Start};
pub use claims::{ActId, ClaimSlot, Claims, ConsumerReport, Item, KeyboardReport, Output};
pub use defer::{DeferredSlot, deferred_slots};
pub use event::{Dir, Encoder, HostEvent, HostLed, Input, Key, Source, Time};
pub use host::HostState;
pub use order::order;
pub use queue::{ActivationSlot, Runtime};
pub use state::{ScopedSlot, State, scoped_slots};
