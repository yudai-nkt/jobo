//! USB events into the main loop (milestone 4 design, §5.5). The USB
//! code turns what the host does into [`UsbEvent`]s; the loop gives them
//! to [`deliver`] in the order they arrived, after the scan and before
//! the step (`jobo-delivery`'s caller order).

use jobo_delivery::Protocol;
use jobo_runtime::{HostEvent, HostLed, Time};

use crate::keyboard::Keyboard;

/// What the host did, as the USB code reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbEvent {
    /// The host configured the device: reports may go.
    Configured,
    /// The host deconfigured it, or the cable was pulled.
    Deconfigured,
    Suspended,
    Resumed,
    /// The host chose a protocol (Rule 4.22).
    Protocol(Protocol),
    /// The host's LED output report.
    Leds(u8),
}

/// The bit of `led` in the LED output report.
fn bit(led: HostLed) -> u8 {
    match led {
        HostLed::Num => 1 << 0,
        HostLed::Caps => 1 << 1,
        HostLed::Scroll => 1 << 2,
        HostLed::Compose => 1 << 3,
        HostLed::Kana => 1 << 4,
    }
}

/// Gives `e`, which arrived at `now`, to `kb`. `leds` is the LED report
/// the program has seen: each LED's change goes in as the boundary takes
/// it. `false` if this scan takes no more: the caller gives `e` again at
/// the next, and only what was not taken goes in then.
pub fn deliver(kb: &mut Keyboard<'_>, now: Time, e: UsbEvent, leds: &mut u8) -> bool {
    match e {
        UsbEvent::Configured => {
            kb.connect(now);
            true
        }
        UsbEvent::Deconfigured => {
            kb.disconnect(now);
            true
        }
        UsbEvent::Suspended => kb.suspend(now),
        UsbEvent::Resumed => kb.resume(now),
        UsbEvent::Protocol(p) => {
            kb.protocol(now, p);
            true
        }
        UsbEvent::Leds(byte) => {
            let mut taken = true;
            jobo_usb::decode_leds(byte, *leds, &mut |event| {
                let HostEvent::Led(led, on) = event else {
                    return;
                };
                // After one is refused, the rest wait too: the LEDs go in
                // in bit order.
                if taken && kb.host(now, event) {
                    *leds = if on {
                        *leds | bit(led)
                    } else {
                        *leds & !bit(led)
                    };
                } else {
                    taken = false;
                }
            });
            taken
        }
    }
}
