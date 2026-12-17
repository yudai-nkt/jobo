//! The numbers of the target MCU and bootloader, in header words 4 and 5
//! (`docs/implementation/bytecode-format.md`). The compiler writes them,
//! and the engine and `jobo build` compare them with the engine's own.

/// No MCU or no bootloader named.
pub const NONE: u32 = 0;
/// The MCU `Virtual` (Rule 10.10), which has no engine.
pub const MCU_VIRTUAL: u32 = 1;
/// The MCU `nRF52840`.
pub const MCU_NRF52840: u32 = 2;
/// The bootloader `adafruit_nrf52`: UF2, the SoftDevice S140 kept.
pub const BOOT_ADAFRUIT_NRF52: u32 = 1;
