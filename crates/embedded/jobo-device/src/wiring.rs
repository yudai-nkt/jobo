//! Whether a program's wiring is one an engine can set up: every key on
//! a direct pin (the only scan method an engine has, milestone 4 design
//! §5.5), and every pin of the keys, the encoders and the indicators one
//! the MCU has, not reserved by it, used once. Sema checks the same of a
//! program; this is for bytecode that was damaged or not built by
//! `jobo build`, which the engine then refuses instead of configuring a
//! pin twice.

use jobo_bytecode::target::Mcu;
use jobo_bytecode::{Bytecode, KeyWiring};

/// The first problem found in a program's wiring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wiring {
    /// The wiring, or the counts that locate it, do not read.
    Unreadable,
    /// A key is on another scan method than a direct pin.
    NotDirect,
    /// The program names this pin, which the MCU does not have.
    NoSuchPin(u32),
    /// The program names this pin, which the MCU reserves
    /// (`Mcu::reserved`).
    Reserved(u32),
    /// The program uses this pin more than once.
    UsedTwice(u32),
}

/// The pins marked so far, one bit each.
struct Used {
    bits: u64,
    mcu: Mcu,
}

impl Used {
    /// Marks `pin`, or says why it cannot be.
    fn mark(&mut self, pin: u32) -> Result<(), Wiring> {
        if pin >= self.mcu.pins() {
            return Err(Wiring::NoSuchPin(pin));
        }
        if self.mcu.is_reserved(pin) {
            return Err(Wiring::Reserved(pin));
        }
        let Some(bit) = 1u64.checked_shl(pin) else {
            return Err(Wiring::NoSuchPin(pin));
        };
        if self.bits & bit != 0 {
            return Err(Wiring::UsedTwice(pin));
        }
        self.bits |= bit;
        Ok(())
    }
}

/// `Ok` if every key of `code` is on a direct pin, and every pin it
/// names is one of `mcu`'s, not reserved, used once; else the first
/// problem found.
pub(crate) fn wired(code: &Bytecode<'_>, mcu: Mcu) -> Result<(), Wiring> {
    let mut used = Used { bits: 0, mcu };
    let info = code.info().ok_or(Wiring::Unreadable)?;
    for k in 0..info.keys {
        match code.key_wiring(u32::from(k)).ok_or(Wiring::Unreadable)? {
            KeyWiring::Direct { pin, .. } => used.mark(pin)?,
            _ => return Err(Wiring::NotDirect),
        }
    }
    for e in 0..info.encoders {
        let p = code.encoder_pins(u32::from(e)).ok_or(Wiring::Unreadable)?;
        used.mark(p.a)?;
        used.mark(p.b)?;
    }
    for i in 0..info.indicators {
        let ind = code.indicator_pin(u32::from(i)).ok_or(Wiring::Unreadable)?;
        used.mark(ind.pin)?;
    }
    Ok(())
}
