//! The engine descriptor: what a prebuilt engine is, for `jobo build`
//! (`docs/implementation/engine.md`). The engine holds it as a static
//! made by [`Descriptor::to_words`]; `jobo build` finds it in the engine
//! binary by its magic.

use crate::pools::Capacity;

/// The bytes `JOBO-EN1`, as two little-endian words.
pub const DESCRIPTOR_MAGIC: [u32; 2] = [u32::from_le_bytes(*b"JOBO"), u32::from_le_bytes(*b"-EN1")];

/// The descriptor format's version. Like the bytecode's
/// (`jobo_bytecode::VERSION`), it stays 0 until Jobo's first release:
/// until then the format changes without a new version, and `jobo build`
/// takes only an engine built by the same build of Jobo. Engines built
/// before this rule carry version 1 (19 words, without `depth`), which
/// `find` refuses.
pub const DESCRIPTOR_VERSION: u32 = 0;

/// The descriptor's words: the magic, the version, five words, then one
/// per pool.
pub const DESCRIPTOR_WORDS: usize = 8 + Capacity::POOLS.len();

/// What a prebuilt engine is: the target it runs on, where it and the
/// bytecode go in flash, and its storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Descriptor {
    /// The MCU and the bootloader (`jobo_bytecode::target`).
    pub mcu: u32,
    pub bootloader: u32,
    /// Where the engine binary's first byte is flashed.
    pub app_address: u32,
    /// The bytecode region: its address and its length in bytes.
    pub bytecode_address: u32,
    pub bytecode_len: u32,
    pub capacity: Capacity,
}

/// Why an engine binary has no descriptor `jobo build` can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptorError {
    /// No magic at a 4-byte-aligned offset.
    Missing,
    /// The magic more than once: which one is meant is unclear.
    Twice,
    /// The magic, but the binary ends before the descriptor does.
    Truncated,
    /// A descriptor of another format version.
    Version,
}

impl Descriptor {
    /// The descriptor as words, for the engine's static.
    pub const fn to_words(&self) -> [u32; DESCRIPTOR_WORDS] {
        let c = &self.capacity;
        [
            DESCRIPTOR_MAGIC[0],
            DESCRIPTOR_MAGIC[1],
            DESCRIPTOR_VERSION,
            self.mcu,
            self.bootloader,
            self.app_address,
            self.bytecode_address,
            self.bytecode_len,
            c.words,
            c.activations,
            c.claims,
            c.deferred,
            c.scoped,
            c.slots,
            c.layouts,
            c.keys,
            c.encoders,
            c.held,
            c.backlog,
            c.depth,
        ]
    }

    /// The descriptor in `w`, its words, whose version is checked.
    fn from_words(w: &[u32; DESCRIPTOR_WORDS]) -> Descriptor {
        let mut capacity = Capacity::default();
        for (i, pool) in Capacity::POOLS.iter().enumerate() {
            capacity.set(*pool, w[8 + i]);
        }
        Descriptor {
            mcu: w[3],
            bootloader: w[4],
            app_address: w[5],
            bytecode_address: w[6],
            bytecode_len: w[7],
            capacity,
        }
    }

    /// The one descriptor in the engine binary `bin`, and its offset.
    pub fn find(bin: &[u8]) -> Result<(Descriptor, usize), DescriptorError> {
        let magic = |at: usize| -> bool {
            let mut bytes = [0u8; 8];
            bytes[..4].copy_from_slice(&DESCRIPTOR_MAGIC[0].to_le_bytes());
            bytes[4..].copy_from_slice(&DESCRIPTOR_MAGIC[1].to_le_bytes());
            bin.get(at..at.saturating_add(8)) == Some(&bytes[..])
        };
        let mut found = None;
        for at in (0..bin.len()).step_by(4) {
            if magic(at) {
                if found.is_some() {
                    return Err(DescriptorError::Twice);
                }
                found = Some(at);
            }
        }
        let at = found.ok_or(DescriptorError::Missing)?;
        let word = |i: usize| -> Result<u32, DescriptorError> {
            let from = at + 4 * i;
            let b = bin.get(from..from + 4).ok_or(DescriptorError::Truncated)?;
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        // The version first: another version's descriptor may be shorter.
        if word(2)? != DESCRIPTOR_VERSION {
            return Err(DescriptorError::Version);
        }
        let mut w = [0u32; DESCRIPTOR_WORDS];
        for (i, slot) in w.iter_mut().enumerate() {
            *slot = word(i)?;
        }
        Ok((Descriptor::from_words(&w), at))
    }
}
