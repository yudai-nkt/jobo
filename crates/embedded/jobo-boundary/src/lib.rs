//! The input boundary (Rules 4.11–4.16): from switch readings, encoder
//! phases and host events to the timestamped batches the runtime takes
//! (milestone 4 design, §5.4). It is linked into every firmware, so it
//! uses no `std` and no allocator, and never panics: the caller gives
//! it its storage as slices.
#![no_std]

mod boundary;
mod encoder;
mod key;

pub use boundary::{
    ARRIVALS_PER_SCAN, Boundary, HOST_PER_SCAN, Held, STEPS_PER_SCAN, events_per_scan,
    held_capacity,
};
pub use encoder::EncoderState;
pub use key::{Change, KeyState};
