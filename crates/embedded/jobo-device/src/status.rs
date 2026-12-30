//! What the engine reports over its diagnostics interface (plan 6b,
//! owner's decisions 1–3): whether a run started, and if not, why. The
//! text is built in pieces, without `format!`, so the engine can write
//! it as it goes.

use jobo_bytecode::target::{Bootloader, Mcu, NO_BOOTLOADER, PinNaming};
use jobo_bytecode::{Bytecode, BytecodeError};
use jobo_interp::Fault;

use crate::descriptor::Descriptor;
use crate::keyboard::Start;
use crate::wiring::{Wiring, wired};

/// The engine's state, as its diagnostics report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A run is going.
    Running,
    /// The bytecode region holds no bytecode this engine reads: erased
    /// flash, another format version, or damage.
    NoBytecode(BytecodeError),
    /// The bytecode was built for another MCU or bootloader (header
    /// words 4 and 5), against the engine's descriptor.
    Target {
        engine: (u32, u32),
        program: (u32, u32),
    },
    /// The program's wiring is one the engine, for `mcu`, cannot set up.
    Wiring { mcu: Mcu, problem: Wiring },
    /// The run could not start.
    Start(Start),
    /// The interpreter found the bytecode ill-formed while running.
    Fault(Fault),
    /// The last run panicked, on a bug of Jobo itself
    /// (<https://github.com/yudai-nkt/jobo/issues/114>), and nothing runs
    /// until a power cycle.
    Panicked,
}

/// The bytecode in the engine's flash `region`, if it is one built for
/// the engine `d` describes: its target is the engine's, and its wiring
/// one the engine can set up (`wiring.rs`).
pub fn open<'a>(region: &'a [u8], d: &Descriptor) -> Result<Bytecode<'a>, Status> {
    let code = Bytecode::in_region(region).map_err(Status::NoBytecode)?;
    let engine = (d.mcu, d.bootloader);
    let program = code.target();
    if program != engine {
        return Err(Status::Target { engine, program });
    }
    // An MCU this crate does not know has no pins it may use.
    let mcu = Mcu::from_word(d.mcu).unwrap_or_default();
    wired(&code, mcu).map_err(|problem| Status::Wiring { mcu, problem })?;
    Ok(code)
}

/// The run `start` makes, unless the last run panicked (`marked`, the
/// engine's panic marker): then nothing starts, and the status
/// says so until the keyboard starts again (owner's decision 3).
pub fn start_run<T>(marked: bool, start: impl FnOnce() -> Result<T, Status>) -> Result<T, Status> {
    if marked {
        return Err(Status::Panicked);
    }
    start()
}

/// The stack's high-water mark, `used` of `size` bytes, as one line of
/// text, without its line end. It measures the nesting levels the
/// engine's stack holds (`depth`, owner's decision 5).
pub fn describe_stack(used: u32, size: u32, out: &mut dyn FnMut(&str)) {
    let mut buf = [0u8; 20];
    out("stack: ");
    out(decimal(u64::from(used), &mut buf));
    out(" of ");
    out(decimal(u64::from(size), &mut buf));
    out(" bytes used at most");
}

/// `s` as one line of text, without its line end, given to `out` in
/// pieces.
pub fn describe(s: &Status, out: &mut dyn FnMut(&str)) {
    let mut buf = [0u8; 20];
    match s {
        Status::Running => out("running"),
        Status::NoBytecode(e) => {
            out("cannot start: no bytecode in flash (");
            out(bytecode_error(*e));
            out("); build the program with `jobo build` and copy it to the keyboard");
        }
        Status::Target { engine, program } => {
            out("cannot start: the engine is for ");
            target(*engine, out);
            out(", the program for ");
            target(*program, out);
        }
        Status::Wiring { mcu, problem } => {
            out("cannot start: ");
            match problem {
                Wiring::Unreadable => out("the program's wiring does not read"),
                Wiring::NotDirect => out(
                    "a key of the program is on no direct pin, the only scan method the engine has",
                ),
                Wiring::NoSuchPin(p) => {
                    pin(*mcu, *p, out);
                    out(", which the MCU does not have");
                }
                Wiring::Reserved(p) => {
                    pin(*mcu, *p, out);
                    out(", which the engine reserves");
                }
                Wiring::UsedTwice(p) => {
                    pin(*mcu, *p, out);
                    out(" twice");
                }
            }
        }
        Status::Start(Start::Short(short)) => {
            out("cannot start: the program needs ");
            out(decimal(u64::from(short.need), &mut buf));
            out(" ");
            out(short.pool.name());
            out(", the engine has ");
            out(decimal(u64::from(short.have), &mut buf));
        }
        Status::Start(Start::Bytecode) => {
            out("cannot start: the bytecode does not read");
        }
        Status::Start(Start::Fault(f)) => {
            out("cannot start: the interpreter refused the bytecode (");
            out(fault(*f));
            out(")");
        }
        Status::Fault(f) => {
            out("stopped: the interpreter found the bytecode ill-formed (");
            out(fault(*f));
            out(")");
        }
        Status::Panicked => out("the last run panicked; unplug the keyboard to start again"),
    }
}

/// "the program uses pin P…", with pin `n` named as `intrinsic.mcu`
/// names the pins of `mcu` (`Mcu::naming`).
fn pin(mcu: Mcu, n: u32, out: &mut dyn FnMut(&str)) {
    let mut buf = [0u8; 20];
    out("the program uses pin P");
    match mcu.naming() {
        PinNaming::Flat => out(decimal(u64::from(n), &mut buf)),
        PinNaming::Port { per_port } => {
            let per_port = per_port.max(1);
            out(decimal(u64::from(n / per_port), &mut buf));
            out("_");
            let low = n % per_port;
            if low < 10 {
                out("0");
            }
            out(decimal(u64::from(low), &mut buf));
        }
    }
}

/// A target's MCU and bootloader words as names, or as numbers this
/// engine does not know, as `jobo build` writes them.
fn target((mcu, bootloader): (u32, u32), out: &mut dyn FnMut(&str)) {
    let mut buf = [0u8; 20];
    match Mcu::from_word(mcu) {
        Some(m) => out(m.name()),
        None => {
            out("MCU ");
            out(decimal(u64::from(mcu), &mut buf));
        }
    }
    out(" with ");
    match (bootloader, Bootloader::from_word(bootloader)) {
        (NO_BOOTLOADER, _) => out("no bootloader"),
        (_, Some(b)) => {
            out("bootloader ");
            out(b.name());
        }
        (n, None) => {
            out("bootloader ");
            out(decimal(u64::from(n), &mut buf));
        }
    }
}

fn bytecode_error(e: BytecodeError) -> &'static str {
    match e {
        BytecodeError::TooShort => "too short",
        BytecodeError::Magic => "no bytecode magic",
        BytecodeError::Version => "another format version",
        BytecodeError::Length => "a length past the region",
        BytecodeError::Checksum => "a bad checksum",
        BytecodeError::Section => "a bad section table",
    }
}

fn fault(f: Fault) -> &'static str {
    match f {
        Fault::Operand => "operand",
        Fault::Slot => "slot",
        Fault::Callable => "callable",
        Fault::NotBehavior => "not a behavior",
        Fault::NotItem => "not an output item",
        Fault::NoReaction => "no reaction",
        Fault::NoState => "no state",
        Fault::Storage => "storage",
        Fault::Depth => "depth",
        Fault::Steps => "steps",
        Fault::Bytecode => "bytecode",
        Fault::TooLarge(_) => "too large",
    }
}

/// `n` in decimal, written into `buf`.
fn decimal(mut n: u64, buf: &mut [u8; 20]) -> &str {
    let mut at = buf.len();
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    core::str::from_utf8(&buf[at..]).unwrap_or("?")
}
