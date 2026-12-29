//! Jobo's bytecode: a lowered program as little-endian 32-bit words, and
//! a reader over it that needs neither `std` nor an allocator, so the
//! device runs the program where it lies in flash. The format is
//! `docs/implementation/bytecode-format.md`; the writer is `jobo-ir`'s
//! `to_bytecode`.
//!
//! Every read is checked against the bounds and gives `None` on anything
//! outside or ill-formed: no input makes the reader panic.
#![no_std]

pub mod arith;
mod behavior;
mod callable;
mod crc;
mod expr;
mod format;
mod hardware;
mod layout;
mod pattern;
mod structure;
pub mod target;
mod types;
mod words;

pub use behavior::{BehaviorView, BlockView, Outcome, Subject, Term, WaitArms};
pub use callable::{BehaviorConst, Callable, ConstArgs};
pub use crc::crc32;
pub use expr::{Arms, Expr, Stmt, Stmts};
pub use format::{
    Bytecode, BytecodeError, CONSUMER_CONTROLS, HEADER, HOST_KEYS, HOST_LEDS, Info, Limit, MAGIC,
    MAX_DEPTH, MAX_NESTING, MAX_STRUCTURES, MAX_TYPE_NODES, MODIFIERS, NONE, SECTIONS, Section,
    VERSION, seal,
};
pub use hardware::{
    Debounce, EncoderPins, EncoderSetting, HostSetting, IndicatorPin, KeySetting, KeyWiring, Mode,
    Timing,
};
pub use layout::Layout;
pub use pattern::Pattern;
pub use structure::{StructureKind, StructureView};
pub use types::{Ty, Variants};
pub use words::Words;
