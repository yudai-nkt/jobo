//! The stack's high-water mark, for sizing `depth` at bring-up (owner's
//! decision 5). `cortex-m-rt`'s `paint-stack` fills the stack with a
//! pattern before `main`; the deepest word no longer holding it is as
//! deep as the stack has gone.

use cortex_m_rt::STACK_PAINT_VALUE;

unsafe extern "C" {
    /// The top of the stack, where it starts (`cortex-m-rt`'s `link.x`).
    static _stack_start: u32;
    /// Its bottom: the end of the statics.
    static _stack_end: u32;
}

/// The stack's bounds, as addresses.
fn bounds() -> (usize, usize) {
    (
        core::ptr::addr_of!(_stack_end) as usize,
        core::ptr::addr_of!(_stack_start) as usize,
    )
}

/// The stack's size in bytes.
pub fn size() -> u32 {
    let (end, start) = bounds();
    (start - end) as u32
}

/// The most bytes of the stack used since the start.
pub fn high_water() -> u32 {
    let (end, start) = bounds();
    let mut at = end;
    // SAFETY: every word from `_stack_end` up to `_stack_start` is RAM
    // the stack owns, aligned to 4 bytes; reading one, even one in use,
    // changes nothing.
    while at < start && unsafe { (at as *const u32).read_volatile() } == STACK_PAINT_VALUE {
        at += 4;
    }
    (start - at) as u32
}
