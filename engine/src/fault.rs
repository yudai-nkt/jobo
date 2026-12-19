//! Ends of a run: a panic, `reset` and `bootloader` (milestone 4 design,
//! §6.5; owner's decision 3).
//!
//! A panic writes a marker to `GPREGRET2`, which survives a system reset
//! but not a power cycle, and resets. The next start finds the marker,
//! clears it and runs nothing, so a panic that recurs at once cannot
//! loop; the diagnostics report it until the keyboard starts again.

use cortex_m::peripheral::SCB;
use nrf_pac as pac;

/// The panic marker in `GPREGRET2`.
const PANIC_MARK: u8 = 0xA5;

/// The value in `GPREGRET` with which the Adafruit nRF52 bootloader
/// stays in its UF2 mode after a reset.
const UF2_MAGIC: u8 = 0x57;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    pac::POWER.gpregret2().write(|w| w.set_gpregret(PANIC_MARK));
    SCB::sys_reset()
}

/// Whether the last run panicked; clears the marker.
pub fn take_mark() -> bool {
    let marked = pac::POWER.gpregret2().read().gpregret() == PANIC_MARK;
    pac::POWER.gpregret2().write(|w| w.set_gpregret(0));
    marked
}

/// Resets into the bootloader, which shows its USB drive.
pub fn enter_bootloader() -> ! {
    pac::POWER.gpregret().write(|w| w.set_gpregret(UF2_MAGIC));
    SCB::sys_reset()
}

/// Resets the MCU: the program starts again from its initial state.
/// With the bring-up feature `panic-on-reset`, panics instead, to check
/// the panic marker.
pub fn reset() -> ! {
    #[cfg(feature = "panic-on-reset")]
    panic!("bring-up: `reset` provokes a panic");
    #[cfg(not(feature = "panic-on-reset"))]
    SCB::sys_reset()
}
