//! HID usages, report formats and descriptors (plan 6a, Task 6).

#![allow(clippy::disallowed_macros)]

use jobo_delivery::Protocol;
use jobo_runtime::{ConsumerReport, HostEvent, HostLed, KeyboardReport};
use jobo_usb::{
    CONSUMER_USAGES, HOST_KEY_USAGES, KeyboardFormat, consumer_descriptor, decode_leds,
    encode_consumer, encode_keyboard, keyboard_descriptor,
};

fn index(table: &[&str], name: &str) -> usize {
    jobo_ir::builtin_constants::index(table, name).unwrap()
}

fn host_key(name: &str) -> usize {
    index(jobo_ir::builtin_constants::HOST_KEYS, name)
}

/// A keyboard report with `mods` and the host keys named.
fn kb(mods: u8, keys: &[&str]) -> KeyboardReport {
    let mut r = KeyboardReport { mods, keys: [0; 4] };
    for k in keys {
        let i = host_key(k);
        r.keys[i / 64] |= 1 << (i % 64);
    }
    r
}

#[test]
fn usages_follow_rule_7_3() {
    assert_eq!(
        HOST_KEY_USAGES.len(),
        jobo_ir::builtin_constants::HOST_KEYS.len()
    );
    assert_eq!(
        CONSUMER_USAGES.len(),
        jobo_ir::builtin_constants::CONSUMER_CONTROLS.len()
    );
    assert_eq!(HOST_KEY_USAGES[host_key("A")], 0x04);
    assert_eq!(HOST_KEY_USAGES[host_key("KeypadEnter")], 0x58);
    let cc = |n| CONSUMER_USAGES[index(jobo_ir::builtin_constants::CONSUMER_CONTROLS, n)];
    assert_eq!(cc("Mute"), 0xE2);
    assert_eq!(cc("WwwFavorites"), 0x22A);
    // Strictly increasing: the table is in usage order.
    assert!(HOST_KEY_USAGES.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn the_format_follows_the_capacity() {
    assert_eq!(
        KeyboardFormat::of(None, Protocol::Report),
        KeyboardFormat::Bitmap
    );
    assert_eq!(
        KeyboardFormat::of(Some(10), Protocol::Report),
        KeyboardFormat::Array(10)
    );
    assert_eq!(
        KeyboardFormat::of(None, Protocol::Boot),
        KeyboardFormat::Boot
    );
    assert_eq!(
        KeyboardFormat::of(Some(10), Protocol::Boot),
        KeyboardFormat::Boot
    );
}

#[test]
fn the_boot_report() {
    let mut out = [0xAA; 16];
    let n = encode_keyboard(&kb(0x02, &["A"]), KeyboardFormat::Boot, &mut out).unwrap();
    assert_eq!(&out[..n], &[0x02, 0, 0x04, 0, 0, 0, 0, 0]);
    // Seven keys: the error roll-over usage in every slot (HID 1.11,
    // Appendix C), the modifiers kept.
    let seven = kb(0x01, &["A", "B", "C", "D", "E", "F", "G"]);
    let n = encode_keyboard(&seven, KeyboardFormat::Boot, &mut out).unwrap();
    assert_eq!(&out[..n], &[0x01, 0, 1, 1, 1, 1, 1, 1]);
    // Too small a buffer gives nothing.
    assert_eq!(
        encode_keyboard(&seven, KeyboardFormat::Boot, &mut out[..7]),
        None
    );
}

#[test]
fn the_bitmap_report() {
    let mut out = [0xAA; 40];
    let n = encode_keyboard(
        &kb(0x80, &["A", "KeypadEnter"]),
        KeyboardFormat::Bitmap,
        &mut out,
    )
    .unwrap();
    assert_eq!(n, 29);
    assert_eq!(out[0], 0x80);
    // Usage u is bit u % 8 of byte 1 + u / 8.
    assert_eq!(out[1], 1 << 4);
    assert_eq!(out[1 + 0x58 / 8], 1 << (0x58 % 8));
    assert_eq!(out[1..29].iter().map(|b| b.count_ones()).sum::<u32>(), 2);
}

#[test]
fn an_array_of_n() {
    let mut out = [0xAA; 40];
    let n = encode_keyboard(&kb(0, &["B", "A"]), KeyboardFormat::Array(10), &mut out).unwrap();
    assert_eq!(n, 12);
    assert_eq!(&out[..n], &[0, 0, 0x04, 0x05, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn the_consumer_report() {
    let mut out = [0xAA; 8];
    let mute = index(jobo_ir::builtin_constants::CONSUMER_CONTROLS, "Mute");
    let n = encode_consumer(&ConsumerReport(1 << mute), &mut out).unwrap();
    assert_eq!(n, 3);
    assert_eq!(out[mute / 8], 1 << (mute % 8));
    assert_eq!(out[..3].iter().map(|b| b.count_ones()).sum::<u32>(), 1);
}

/// HID 1.11, Appendix B.1: the boot keyboard's report descriptor, typed
/// from the specification.
const APPENDIX_B1: [u8; 63] = [
    0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01,
    0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x95, 0x01, 0x75, 0x08, 0x81, 0x01, 0x95, 0x05, 0x75, 0x01,
    0x05, 0x08, 0x19, 0x01, 0x29, 0x05, 0x91, 0x02, 0x95, 0x01, 0x75, 0x03, 0x91, 0x01, 0x95, 0x06,
    0x75, 0x08, 0x15, 0x00, 0x25, 0x65, 0x05, 0x07, 0x19, 0x00, 0x29, 0x65, 0x81, 0x00, 0xC0,
];

#[test]
fn the_boot_descriptor_is_hid_appendix_b() {
    let mut out = [0; 128];
    let n = keyboard_descriptor(KeyboardFormat::Boot, &mut out).unwrap();
    assert_eq!(&out[..n], &APPENDIX_B1);
}

/// The size in bits of the input report a descriptor declares: the sum
/// of Report Size × Report Count at each Input item.
fn input_bits(d: &[u8]) -> u32 {
    let (mut size, mut count, mut bits) = (0, 0, 0);
    let mut i = 0;
    while i < d.len() {
        let len = match d[i] & 0x03 {
            3 => 4,
            n => n as usize,
        };
        let data = d[i + 1..i + 1 + len]
            .iter()
            .rev()
            .fold(0u32, |v, b| v << 8 | *b as u32);
        match d[i] & 0xFC {
            0x74 => size = data,
            0x94 => count = data,
            0x80 => bits += size * count,
            _ => {}
        }
        i += 1 + len;
    }
    bits
}

#[test]
fn descriptors_declare_the_reports_encoded() {
    let mut out = [0; 256];
    for (format, bytes) in [
        (KeyboardFormat::Boot, 8),
        (KeyboardFormat::Array(10), 12),
        (KeyboardFormat::Bitmap, 29),
    ] {
        let n = keyboard_descriptor(format, &mut out).unwrap();
        assert_eq!(input_bits(&out[..n]), bytes * 8, "{format:?}");
    }
    assert_eq!(input_bits(consumer_descriptor()), 24);
}

#[test]
fn led_changes() {
    let mut got = Vec::new();
    decode_leds(0b00010, 0b00000, &mut |e| got.push(e));
    assert_eq!(got, [HostEvent::Led(HostLed::Caps, true)]);
    got.clear();
    decode_leds(0b10001, 0b00011, &mut |e| got.push(e));
    assert_eq!(
        got,
        [
            HostEvent::Led(HostLed::Caps, false),
            HostEvent::Led(HostLed::Kana, true)
        ]
    );
}

#[test]
fn every_keyboard_format_fits_the_maxima() {
    use jobo_usb::{MAX_KEYBOARD_DESCRIPTOR, MAX_KEYBOARD_REPORT};
    let mut formats = vec![KeyboardFormat::Boot, KeyboardFormat::Bitmap];
    formats.extend((0..=255).map(KeyboardFormat::Array));
    let mut longest = (0, 0);
    for f in formats {
        let mut out = [0u8; MAX_KEYBOARD_DESCRIPTOR];
        let n = keyboard_descriptor(f, &mut out).unwrap_or_else(|| panic!("{f:?}"));
        longest = (longest.0.max(n), longest.1.max(f.report_len()));
    }
    assert_eq!(longest, (MAX_KEYBOARD_DESCRIPTOR, MAX_KEYBOARD_REPORT));
}
