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

/// The bus as the USB stack's callbacks see it, turned into
/// [`UsbEvent`]s for the main loop and into whether the engine may
/// write to the bus.
///
/// A suspended USB controller must not be written to (on the nRF52840 a
/// write then waits on hardware that sleeps), so `may_write` is false
/// from `suspended(true)` until the bus wakes. A bus reset or an unplug
/// ends a suspension without a resume from the USB stack; the program
/// is then told `Resumed` first, so it never believes a host that came
/// back is still asleep (Rule 4.21).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bus {
    suspended: bool,
    boot: bool,
}

impl Bus {
    pub const fn new() -> Bus {
        Bus {
            suspended: false,
            boot: false,
        }
    }

    /// Whether the engine may write to the bus.
    pub fn may_write(&self) -> bool {
        !self.suspended
    }

    /// The protocol the host chose (Rule 4.22).
    pub fn current_protocol(&self) -> Protocol {
        if self.boot {
            Protocol::Boot
        } else {
            Protocol::Report
        }
    }

    /// Ends a suspension that ends without a resume.
    fn wake(&mut self, send: &mut dyn FnMut(UsbEvent)) {
        if core::mem::take(&mut self.suspended) {
            send(UsbEvent::Resumed);
        }
    }

    /// The controller was enabled, or disabled: the cable was pulled.
    pub fn enabled(&mut self, enabled: bool, send: &mut dyn FnMut(UsbEvent)) {
        if !enabled {
            self.wake(send);
            send(UsbEvent::Deconfigured);
        }
    }

    /// A bus reset: the device is unconfigured, and the keyboard returns
    /// to the report protocol (HID 1.11, 7.2.6).
    pub fn reset(&mut self, send: &mut dyn FnMut(UsbEvent)) {
        self.wake(send);
        send(UsbEvent::Deconfigured);
        if core::mem::take(&mut self.boot) {
            send(UsbEvent::Protocol(Protocol::Report));
        }
    }

    pub fn configured(&mut self, configured: bool, send: &mut dyn FnMut(UsbEvent)) {
        send(if configured {
            UsbEvent::Configured
        } else {
            UsbEvent::Deconfigured
        });
    }

    pub fn suspended(&mut self, suspended: bool, send: &mut dyn FnMut(UsbEvent)) {
        self.suspended = suspended;
        send(if suspended {
            UsbEvent::Suspended
        } else {
            UsbEvent::Resumed
        });
    }

    /// The host chose `protocol`.
    pub fn protocol(&mut self, protocol: Protocol, send: &mut dyn FnMut(UsbEvent)) {
        self.boot = protocol == Protocol::Boot;
        send(UsbEvent::Protocol(protocol));
    }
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
