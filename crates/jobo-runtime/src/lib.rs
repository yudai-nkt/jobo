//! The runtime: the semantics of chapters 3 and 5 of the specification,
//! over timestamped input events (design §5.2). It is linked into every
//! firmware, so it uses no `std` and no allocator: the caller gives it
//! its storage, sized from the program's bounds (Rule 7.27).
#![no_std]

mod claims;
mod event;
mod order;

pub use claims::{ActId, ClaimSlot, Claims, ConsumerReport, Item, KeyboardReport, Output};
pub use event::{Dir, Encoder, HostEvent, HostLed, Input, Key, Source, Time};
pub use order::order;
