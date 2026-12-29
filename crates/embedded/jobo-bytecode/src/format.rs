//! The header, the section table and the checks made when the bytecode
//! is opened (`docs/implementation/bytecode-format.md`).

use crate::crc::{crc32, crc32_words};
use crate::words::Words;

/// The bytes `J O B O`, read as a little-endian word.
pub const MAGIC: u32 = 0x4F42_4F4A;
/// The format's version. It stays 0 until Jobo's first release: until
/// then the format changes without a new version, and a firmware reads
/// only bytecode written by the same build of Jobo.
pub const VERSION: u32 = 0;
/// How many entries the section table has.
pub const SECTIONS: u32 = 12;
/// An absent reference.
pub const NONE: u32 = u32::MAX;
/// The words before the section table.
pub const HEADER: u32 = 8;
/// The deepest nesting of expressions, patterns and constants a program
/// may have, counting every node on the way down. A reader that walks
/// the trees stops there, so its stack is bounded.
pub const MAX_DEPTH: u32 = 256;
/// The most nodes a type may have, written out as a tree. A larger type
/// (one that names a type twice at every level, say) could not be
/// walked in reasonable time.
pub const MAX_TYPE_NODES: u32 = 4096;
/// The most behavior structures a program may have. A program with more
/// is checked in full but cannot be written as bytecode.
pub const MAX_STRUCTURES: u32 = 4096;

/// The deepest nesting the interpreter's evaluation may reach: calls,
/// expressions and patterns. The interpreter recurses once per level, so
/// this bounds its native stack; a bytecode whose `depth` (Info) passes
/// it is refused, however it was made.
pub const MAX_NESTING: u32 = 1024;

/// A limit of the format that a program passes: it cannot be written as
/// bytecode. The commands that write it report which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// More than `MAX_STRUCTURES` behavior structures.
    Structures,
    /// Nesting deeper than `MAX_DEPTH`.
    Depth,
    /// A type of more than `MAX_TYPE_NODES` nodes.
    TypeNodes,
    /// Evaluation nested deeper than `MAX_NESTING`.
    Nesting,
}

/// How many values each built-in enumerable type has (Rule 7.3), for
/// the layout of its sets. `jobo-ir`'s tables of names have as many
/// entries.
pub const HOST_KEYS: u32 = 207;
pub const MODIFIERS: u32 = 8;
pub const CONSUMER_CONTROLS: u32 = 23;
pub const HOST_LEDS: u32 = 5;

/// The sections, in the table's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Info,
    Types,
    Constants,
    Exprs,
    Patterns,
    Functions,
    Bindings,
    Behaviors,
    States,
    /// Every shape a behavior value can have.
    Structures,
    /// For the storage sizes of a later version.
    Reserved,
    /// What the input boundary needs of the hardware: its timing, each
    /// key's debounce settings and each encoder's (`hardware.rs`).
    Hardware,
}

/// Why bytes are not a bytecode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BytecodeError {
    /// Fewer bytes than the header.
    TooShort,
    Magic,
    Version,
    /// The bytes are not as long as the length word says.
    Length,
    Checksum,
    /// The section table is not the format's, or a section lies outside
    /// the bytecode.
    Section,
}

/// The program's sizes (the Info section).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    pub keys: u16,
    pub encoders: u16,
    pub indicators: u16,
    pub halves: u16,
    pub deferral_capacity: u32,
    pub behavior_data: u32,
    /// The keymap, by function index.
    pub keymap: u32,
    /// The most `become tap` hand-overs on one chain within a reaction
    /// (Rule 5.17).
    pub handovers: u32,
    /// The claims one activation holds at once, at most.
    pub claims: u32,
    /// The words of the interpreter's value stack.
    pub stack: u32,
    /// The deepest nesting the interpreter reaches.
    pub depth: u32,
    /// The most hand-overs, by `become` or `become tap`, on one chain
    /// within a reaction (Rule 5.17).
    pub chain: u32,
    /// The most report changes one timestamp can commit (Rule 7.23),
    /// which sizes the output backlog (Rule 4.23).
    pub burst: u32,
}

/// Fills in the length and checksum words of `words`, a whole bytecode.
pub fn seal(words: &mut [u32]) {
    if words.len() < HEADER as usize {
        return;
    }
    words[2] = words.len() as u32;
    words[3] = crc32_words(&words[4..]);
}

/// A bytecode, read where it lies. Every read is checked against the
/// bounds: a read outside gives `None`, never a panic.
#[derive(Debug, Clone, Copy)]
pub struct Bytecode<'a> {
    bytes: &'a [u8],
}

impl<'a> Bytecode<'a> {
    /// Opens `bytes` as a bytecode: checks the magic, the version, the
    /// length, the checksum and the section table.
    pub fn new(bytes: &'a [u8]) -> Result<Bytecode<'a>, BytecodeError> {
        let code = Bytecode { bytes };
        if bytes.len() < 4 * HEADER as usize {
            return Err(BytecodeError::TooShort);
        }
        let at = |i| code.word(i).unwrap_or(0);
        if at(0) != MAGIC {
            return Err(BytecodeError::Magic);
        }
        if at(1) != VERSION {
            return Err(BytecodeError::Version);
        }
        if bytes.len() as u64 != 4 * at(2) as u64 {
            return Err(BytecodeError::Length);
        }
        if crc32(&bytes[16..]) != at(3) {
            return Err(BytecodeError::Checksum);
        }
        let length = at(2);
        if at(6) != SECTIONS || HEADER + 2 * SECTIONS > length {
            return Err(BytecodeError::Section);
        }
        for s in 0..SECTIONS {
            let (r, n) = (at(HEADER + 2 * s), at(HEADER + 2 * s + 1));
            if r.checked_add(n).is_none_or(|end| end > length) {
                return Err(BytecodeError::Section);
            }
        }
        Ok(code)
    }

    /// Opens the bytecode at the start of a flash region: the length word
    /// says how much of the region it is, and the rest (erased flash, or
    /// what a longer bytecode left) is ignored. A region too short for
    /// the length word, or for the length it gives, is
    /// `BytecodeError::Length`.
    pub fn in_region(region: &'a [u8]) -> Result<Bytecode<'a>, BytecodeError> {
        let words = region
            .get(8..12)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or(BytecodeError::Length)?;
        let len = usize::try_from(words)
            .ok()
            .and_then(|w| w.checked_mul(4))
            .ok_or(BytecodeError::Length)?;
        Bytecode::new(region.get(..len).ok_or(BytecodeError::Length)?)
    }

    /// The target the bytecode was built for: its MCU and its bootloader
    /// (header words 4 and 5; `crate::target`).
    pub fn target(&self) -> (u32, u32) {
        (self.word(4).unwrap_or(0), self.word(5).unwrap_or(0))
    }

    /// The word at `at`.
    pub fn word(&self, at: u32) -> Option<u32> {
        let i = (at as usize).checked_mul(4)?;
        let b = self.bytes.get(i..i.checked_add(4)?)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A section's place: its first word and its length in words.
    pub fn section(&self, s: Section) -> (u32, u32) {
        let i = HEADER + 2 * s as u32;
        (self.word(i).unwrap_or(0), self.word(i + 1).unwrap_or(0))
    }

    /// The `n` words at `at` in section `s`, if they lie inside it. A
    /// reference inside a section is relative to the section's start.
    pub fn words(&self, s: Section, at: u32, n: u32) -> Option<Words<'a>> {
        let (base, len) = self.section(s);
        if at.checked_add(n)? > len {
            return None;
        }
        Some(Words::new(self.bytes, base + at, n))
    }

    /// The word at `at` in section `s`.
    pub fn at(&self, s: Section, at: u32) -> Option<u32> {
        self.words(s, at, 1)?.get(0)
    }

    pub fn info(&self) -> Option<Info> {
        let w = self.words(Section::Info, 0, 13)?;
        let half = |i| -> Option<u16> { u16::try_from(w.get(i)?).ok() };
        Some(Info {
            keys: half(0)?,
            encoders: half(1)?,
            indicators: half(2)?,
            halves: half(3)?,
            deferral_capacity: w.get(4)?,
            behavior_data: w.get(5)?,
            keymap: w.get(6)?,
            handovers: w.get(7)?,
            claims: w.get(8)?,
            stack: w.get(9)?,
            depth: w.get(10)?,
            chain: w.get(11)?,
            burst: w.get(12)?,
        })
    }
}
