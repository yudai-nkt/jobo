//! Delivery (Rules 4.20–4.23, 6.9): which of the reports a run commits
//! reach the host, and when (milestone 4 design, §5.4). It is linked
//! into every firmware, so it uses no `std` and no allocator, and never
//! panics: the caller gives it the backlog as a slice, sized by the
//! program's burst (Rule 7.23).
#![no_std]

mod delivery;
mod order;

pub use delivery::{Action, Delivery, Protocol, Report, Settings, backlog_len};
