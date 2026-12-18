//! The bytecode region of flash, as a slice.

/// Where `jobo build` writes the bytecode, and how long the region is
/// (`docs/implementation/engine.md`, "Flash layout").
pub const REGION_ADDRESS: u32 = 0xDD000;
pub const REGION_LEN: u32 = 0x10000;

/// The bytecode region.
pub fn region() -> &'static [u8] {
    // SAFETY: the region lies inside the nRF52840's flash, which is
    // mapped for reading at these addresses at all times, and nothing
    // in the engine writes flash (it never enables the NVMC for
    // writing), so the bytes do not change while the slice lives. Only
    // the bootloader rewrites it, and only while the engine is not
    // running.
    unsafe { core::slice::from_raw_parts(REGION_ADDRESS as *const u8, REGION_LEN as usize) }
}
