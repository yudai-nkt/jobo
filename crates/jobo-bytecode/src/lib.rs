//! Jobo's bytecode: a lowered program as little-endian 32-bit words, and
//! a reader over it that needs neither `std` nor an allocator, so the
//! device runs the program where it lies in flash. The format is
//! `docs/implementation/bytecode-format.md`; the writer is `jobo-ir`'s
//! `to_bytecode`.
#![no_std]

mod crc;
mod format;
mod words;

pub use crc::crc32;
pub use format::{
    Bytecode, BytecodeError, HEADER, Info, MAGIC, NONE, SECTIONS, Section, VERSION, seal,
};
pub use words::Words;
