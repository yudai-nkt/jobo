//! The program's keys, encoders and indicators on their pins (milestone
//! 4 design, §5.5). `jobo_device::open` has checked that every key is on
//! a direct pin and every pin is the MCU's and used once; a pin the
//! engine still cannot take makes the setup fail, never panic.

use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
use jobo_bytecode::{Bytecode, KeyWiring};
use jobo_device::Keyboard;
use jobo_runtime::Time;

use crate::pins::{PINS, Pins};
use crate::pools::CAPACITY;

const KEYS: usize = CAPACITY.keys as usize;
const ENCODERS: usize = CAPACITY.encoders as usize;

/// A key's input, and whether pressed reads high.
struct Key {
    input: Input<'static>,
    active_high: bool,
}

/// An indicator's output, and whether lit is high.
struct Indicator {
    output: Output<'static>,
    lit_high: bool,
}

/// Everything the program wired, set up.
pub struct Wiring {
    keys: [Option<Key>; KEYS],
    encoders: [Option<(Input<'static>, Input<'static>)>; ENCODERS],
    /// Every indicator has a pin of its own, so there are at most as
    /// many as pins.
    indicators: [Option<Indicator>; PINS],
}

impl Wiring {
    /// Sets up the pins `code` names; `None` if one cannot be.
    pub fn new(code: &Bytecode<'_>, pins: &mut Pins) -> Option<Wiring> {
        let info = code.info()?;
        let mut w = Wiring {
            keys: [const { None }; KEYS],
            encoders: [const { None }; ENCODERS],
            indicators: [const { None }; PINS],
        };
        for k in 0..info.keys {
            let KeyWiring::Direct { pin, active_high } = code.key_wiring(u32::from(k))? else {
                return None;
            };
            // The switch connects the pin to the active level; the pull
            // holds it at the other while the switch is open.
            let pull = if active_high { Pull::Down } else { Pull::Up };
            *w.keys.get_mut(usize::from(k))? = Some(Key {
                input: Input::new(pins.take(pin)?, pull),
                active_high,
            });
        }
        for e in 0..info.encoders {
            let p = code.encoder_pins(u32::from(e))?;
            // Phases switch to ground, as encoders are commonly wired.
            let a = Input::new(pins.take(p.a)?, Pull::Up);
            let b = Input::new(pins.take(p.b)?, Pull::Up);
            *w.encoders.get_mut(usize::from(e))? = Some((a, b));
        }
        for i in 0..info.indicators {
            let p = code.indicator_pin(u32::from(i))?;
            let unlit = Level::from(!p.lit_high);
            *w.indicators.get_mut(usize::from(i))? = Some(Indicator {
                output: Output::new(pins.take(p.pin)?, unlit, OutputDrive::Standard),
                lit_high: p.lit_high,
            });
        }
        Some(w)
    }

    /// Reads every key and encoder into `kb` at `now`.
    pub fn scan(&self, kb: &mut Keyboard<'_>, now: Time) {
        kb.scan(now, &mut |k| match self.keys.get(usize::from(k)) {
            Some(Some(key)) => key.input.is_high() == key.active_high,
            _ => false,
        });
        for (e, phases) in self.encoders.iter().enumerate() {
            if let Some((a, b)) = phases {
                kb.phases(now, e as u16, a.is_high(), b.is_high());
            }
        }
    }

    /// Lights indicator `i`, or puts it out.
    pub fn indicate(&mut self, i: u16, on: bool) {
        if let Some(Some(ind)) = self.indicators.get_mut(usize::from(i)) {
            ind.output.set_level(Level::from(on == ind.lit_high));
        }
    }
}
