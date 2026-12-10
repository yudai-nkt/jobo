//! Host state (Rule 4.24).

use crate::event::HostLed;

/// One `Bool` per host LED, and `host.suspended`; all false at the start
/// of a run (Rule 4.24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HostState {
    /// One bit per [`HostLed`], in its order.
    pub leds: u8,
    pub suspended: bool,
}

impl HostState {
    pub fn led(&self, l: HostLed) -> bool {
        self.leds & (1 << l as u8) != 0
    }
}
