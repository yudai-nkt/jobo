//! Whether a program's wiring is one an engine can set up: every key on
//! a direct pin (the only scan method an engine has, milestone 4 design
//! §5.5), and every pin of the keys, the encoders and the indicators one
//! the MCU has, used once. Sema checks the same of a program; this is
//! for bytecode that was damaged or not built by `jobo build`, which the
//! engine then refuses instead of configuring a pin twice.

use jobo_bytecode::target::Mcu;
use jobo_bytecode::{Bytecode, KeyWiring};

/// The pins marked so far, one bit each.
struct Used {
    bits: u64,
    pins: u32,
}

impl Used {
    /// Marks `pin`; `false` if the MCU lacks it or it is marked already.
    fn mark(&mut self, pin: u32) -> bool {
        if pin >= self.pins {
            return false;
        }
        let Some(bit) = 1u64.checked_shl(pin) else {
            return false;
        };
        let fresh = self.bits & bit == 0;
        self.bits |= bit;
        fresh
    }
}

/// Whether every key of `code` is on a direct pin, and every pin it
/// names is one of `mcu`'s, used once.
pub(crate) fn wired(code: &Bytecode<'_>, mcu: Mcu) -> bool {
    wired_or_none(code, mcu).unwrap_or(false)
}

fn wired_or_none(code: &Bytecode<'_>, mcu: Mcu) -> Option<bool> {
    let mut used = Used {
        bits: 0,
        pins: mcu.pins(),
    };
    let info = code.info()?;
    for k in 0..info.keys {
        match code.key_wiring(u32::from(k))? {
            KeyWiring::Direct { pin, .. } if used.mark(pin) => {}
            _ => return Some(false),
        }
    }
    for e in 0..info.encoders {
        let p = code.encoder_pins(u32::from(e))?;
        if !used.mark(p.a) || !used.mark(p.b) {
            return Some(false);
        }
    }
    for i in 0..info.indicators {
        if !used.mark(code.indicator_pin(u32::from(i))?.pin) {
            return Some(false);
        }
    }
    Some(true)
}
