//! USB HID for the engine: the HID usage of each output item, the
//! report descriptors, and reports as bytes (milestone 4 design, §5.5).
//! It is linked into every firmware, so it uses no `std` and no
//! allocator, and never panics.
//!
//! Sources: the USB-IF's Device Class Definition for HID 1.11 (the
//! report descriptor's items; Appendix B, the boot keyboard; Appendix C,
//! error roll-over) and HID Usage Tables 1.7 (the Keyboard/Keypad,
//! LED and Consumer pages), as Rule 7.3 names them.
#![no_std]

use jobo_delivery::Protocol;
use jobo_runtime::{ConsumerReport, HostEvent, HostLed, KeyboardReport};

/// The usage of each host key, in Rule 7.3's order, which is usage
/// order: `0x04`–`0xA4`, then `0xB0`–`0xDD` (the Keyboard/Keypad page
/// without the error usages and the modifiers).
pub const HOST_KEY_USAGES: [u8; 207] = host_key_usages();

const fn host_key_usages() -> [u8; 207] {
    let mut t = [0u8; 207];
    let mut i = 0;
    while i < 207 {
        t[i] = if i < 161 {
            0x04 + i as u8
        } else {
            0xB0 + (i - 161) as u8
        };
        i += 1;
    }
    t
}

/// The usage of each consumer control on the Consumer page, in the order
/// of Rule 7.3's table.
pub const CONSUMER_USAGES: [u16; 23] = [
    0xE9, 0xEA, 0xE2, 0xCD, 0xB5, 0xB6, 0xB7, 0xB8, 0xB3, 0xB4, 0x6F, 0x70, 0x192, 0x18A, 0x194,
    0x183, 0x221, 0x223, 0x224, 0x225, 0x226, 0x227, 0x22A,
];

/// The keyboard report's format on the wire (owner's choice in plan
/// 6a): the boot format in the boot protocol; in the report protocol,
/// a bitmap of every host key for an unlimited capacity, else an array
/// of as many key codes as the capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardFormat {
    /// HID 1.11, Appendix B: modifiers, a reserved byte, six key codes.
    Boot,
    /// Modifiers, a reserved byte, then `n` key codes.
    Array(u8),
    /// Modifiers, then one bit per usage `0x00`–`0xDF`.
    Bitmap,
}

impl KeyboardFormat {
    /// The format for a declared capacity (`None`: unlimited) in
    /// `protocol`. A capacity over 255 cannot be an array and is as
    /// good as unlimited: there are 207 host keys.
    pub fn of(capacity: Option<u16>, protocol: Protocol) -> KeyboardFormat {
        match (protocol, capacity) {
            (Protocol::Boot, _) => KeyboardFormat::Boot,
            (Protocol::Report, Some(n)) if n <= 255 => KeyboardFormat::Array(n as u8),
            (Protocol::Report, _) => KeyboardFormat::Bitmap,
        }
    }

    /// The bytes of one input report.
    pub fn report_len(self) -> usize {
        match self {
            KeyboardFormat::Boot => 8,
            KeyboardFormat::Array(n) => 2 + n as usize,
            KeyboardFormat::Bitmap => 1 + BITMAP_BYTES,
        }
    }
}

/// The bitmap's bytes: usages `0x00`–`0xDF`.
const BITMAP_BYTES: usize = 0xE0 / 8;

/// The modifier byte and the LED output report, shared by every
/// keyboard descriptor: Generic Desktop, Keyboard, an application
/// collection, eight modifier bits, then (for the array formats) a
/// reserved byte.
const HEAD: [u8; 22] = [
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x06, // Usage (Keyboard)
    0xA1, 0x01, // Collection (Application)
    0x05, 0x07, // Usage Page (Keyboard/Keypad)
    0x19, 0xE0, // Usage Minimum (LeftControl)
    0x29, 0xE7, // Usage Maximum (Right GUI)
    0x15, 0x00, // Logical Minimum (0)
    0x25, 0x01, // Logical Maximum (1)
    0x75, 0x01, // Report Size (1)
    0x95, 0x08, // Report Count (8)
    0x81, 0x02, // Input (Data, Variable, Absolute): the modifiers
];

const RESERVED: [u8; 6] = [
    0x95, 0x01, // Report Count (1)
    0x75, 0x08, // Report Size (8)
    0x81, 0x01, // Input (Constant): the reserved byte
];

/// The five host LEDs, and three bits of padding.
const LEDS: [u8; 18] = [
    0x95, 0x05, // Report Count (5)
    0x75, 0x01, // Report Size (1)
    0x05, 0x08, // Usage Page (LEDs)
    0x19, 0x01, // Usage Minimum (Num Lock)
    0x29, 0x05, // Usage Maximum (Kana)
    0x91, 0x02, // Output (Data, Variable, Absolute)
    0x95, 0x01, // Report Count (1)
    0x75, 0x03, // Report Size (3)
    0x91, 0x01, // Output (Constant)
];

/// The longest keyboard report descriptor, of any format: the engine
/// sizes its buffer by it.
pub const MAX_KEYBOARD_DESCRIPTOR: usize = 64;

/// The longest keyboard input report, of any format: an array of 255.
pub const MAX_KEYBOARD_REPORT: usize = 2 + 255;

/// The report descriptor of the keyboard interface in `format`, written
/// to `out`; its length, or `None` if `out` is too short.
pub fn keyboard_descriptor(format: KeyboardFormat, out: &mut [u8]) -> Option<usize> {
    let mut w = Writer { out, at: 0 };
    w.put(&HEAD)?;
    match format {
        KeyboardFormat::Boot => {
            w.put(&RESERVED)?;
            w.put(&LEDS)?;
            w.put(&[
                0x95, 0x06, // Report Count (6)
                0x75, 0x08, // Report Size (8)
                0x15, 0x00, // Logical Minimum (0)
                0x25, 0x65, // Logical Maximum (101)
                0x05, 0x07, // Usage Page (Keyboard/Keypad)
                0x19, 0x00, // Usage Minimum (0)
                0x29, 0x65, // Usage Maximum (101)
                0x81, 0x00, // Input (Data, Array)
            ])?;
        }
        KeyboardFormat::Array(n) => {
            w.put(&RESERVED)?;
            w.put(&LEDS)?;
            w.put(&[
                0x95, n, // Report Count (n)
                0x75, 0x08, // Report Size (8)
                0x15, 0x00, // Logical Minimum (0)
                0x26, 0xDD, 0x00, // Logical Maximum (221), two bytes: one would be negative
                0x05, 0x07, // Usage Page (Keyboard/Keypad)
                0x19, 0x00, // Usage Minimum (0)
                0x29, 0xDD, // Usage Maximum (Keypad Hexadecimal)
                0x81, 0x00, // Input (Data, Array)
            ])?;
        }
        KeyboardFormat::Bitmap => {
            w.put(&LEDS)?;
            w.put(&[
                0x05, 0x07, // Usage Page (Keyboard/Keypad)
                0x19, 0x00, // Usage Minimum (0)
                0x29, 0xDF, // Usage Maximum (0xDF)
                0x15, 0x00, // Logical Minimum (0)
                0x25, 0x01, // Logical Maximum (1)
                0x75, 0x01, // Report Size (1)
                0x95, 0xE0, // Report Count (224)
                0x81, 0x02, // Input (Data, Variable, Absolute)
            ])?;
        }
    }
    w.put(&[0xC0])?; // End Collection
    Some(w.at)
}

/// The report descriptor of the consumer interface: one bit per
/// consumer control, in the order of Rule 7.3's table, and one bit of
/// padding.
pub fn consumer_descriptor() -> &'static [u8] {
    &CONSUMER_DESCRIPTOR
}

const CONSUMER_DESCRIPTOR: [u8; 78] = consumer_descriptor_bytes();

const fn consumer_descriptor_bytes() -> [u8; 78] {
    let head: [u8; 14] = [
        0x05, 0x0C, // Usage Page (Consumer)
        0x09, 0x01, // Usage (Consumer Control)
        0xA1, 0x01, // Collection (Application)
        0x15, 0x00, // Logical Minimum (0)
        0x25, 0x01, // Logical Maximum (1)
        0x75, 0x01, // Report Size (1)
        0x95, 0x17, // Report Count (23)
    ];
    let tail: [u8; 7] = [
        0x81, 0x02, // Input (Data, Variable, Absolute)
        0x95, 0x01, // Report Count (1)
        0x81, 0x01, // Input (Constant): padding to 24 bits
        0xC0, // End Collection
    ];
    let mut d = [0u8; 78];
    let mut at = 0;
    let mut i = 0;
    while i < head.len() {
        d[at] = head[i];
        at += 1;
        i += 1;
    }
    let mut c = 0;
    while c < CONSUMER_USAGES.len() {
        let u = CONSUMER_USAGES[c];
        if u <= 0xFF {
            d[at] = 0x09; // Usage, one byte
            d[at + 1] = u as u8;
            at += 2;
        } else {
            d[at] = 0x0A; // Usage, two bytes
            d[at + 1] = (u & 0xFF) as u8;
            d[at + 2] = (u >> 8) as u8;
            at += 3;
        }
        c += 1;
    }
    let mut i = 0;
    while i < tail.len() {
        d[at] = tail[i];
        at += 1;
        i += 1;
    }
    // Every byte is used: 14 + 2 × 12 + 3 × 11 + 7 = 78.
    if at != 78 {
        panic!("the consumer descriptor's length is wrong");
    }
    d
}

/// Writes into a buffer, failing when it is full.
struct Writer<'a> {
    out: &'a mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn put(&mut self, bytes: &[u8]) -> Option<()> {
        let end = self.at.checked_add(bytes.len())?;
        self.out.get_mut(self.at..end)?.copy_from_slice(bytes);
        self.at = end;
        Some(())
    }
}

/// The host keys of `r`, as usages, in usage order.
fn usages(r: &KeyboardReport) -> impl Iterator<Item = u8> + '_ {
    HOST_KEY_USAGES
        .iter()
        .enumerate()
        .filter(|(i, _)| r.keys.get(i / 64).is_some_and(|w| w >> (i % 64) & 1 == 1))
        .map(|(_, u)| *u)
}

/// The error roll-over usage (HID 1.11, Appendix C): more keys than the
/// report holds.
const ERROR_ROLL_OVER: u8 = 0x01;

/// `r` as an input report in `format`, written to `out`; its length, or
/// `None` if `out` is too short.
pub fn encode_keyboard(
    r: &KeyboardReport,
    format: KeyboardFormat,
    out: &mut [u8],
) -> Option<usize> {
    let n = format.report_len();
    let out = out.get_mut(..n)?;
    out.fill(0);
    out[0] = r.mods;
    match format {
        KeyboardFormat::Boot | KeyboardFormat::Array(_) => {
            let slots = &mut out[2..];
            if usages(r).count() > slots.len() {
                slots.fill(ERROR_ROLL_OVER);
            } else {
                for (slot, u) in slots.iter_mut().zip(usages(r)) {
                    *slot = u;
                }
            }
        }
        KeyboardFormat::Bitmap => {
            for u in usages(r) {
                let byte = out.get_mut(1 + u as usize / 8)?;
                *byte |= 1 << (u % 8);
            }
        }
    }
    Some(n)
}

/// `r` as the consumer interface's input report: bit *i* is Rule 7.3's
/// consumer control *i*. Its length, 3, or `None` if `out` is shorter.
pub fn encode_consumer(r: &ConsumerReport, out: &mut [u8]) -> Option<usize> {
    let out = out.get_mut(..3)?;
    let bits = r.0 & ((1 << CONSUMER_USAGES.len()) - 1);
    out.copy_from_slice(&bits.to_le_bytes()[..3]);
    Some(3)
}

/// The host LEDs in the LED output report's bit order (Num Lock is bit
/// 0).
const LED_BITS: [HostLed; 5] = [
    HostLed::Num,
    HostLed::Caps,
    HostLed::Scroll,
    HostLed::Compose,
    HostLed::Kana,
];

/// Gives `sink` one host event per LED whose bit differs between the
/// host's output report `byte` and the one before it, `previous`
/// (Rule 3.4), in bit order.
pub fn decode_leds(byte: u8, previous: u8, sink: &mut dyn FnMut(HostEvent)) {
    for (bit, led) in LED_BITS.iter().enumerate() {
        let now = byte >> bit & 1 == 1;
        if now != (previous >> bit & 1 == 1) {
            sink(HostEvent::Led(*led, now));
        }
    }
}
