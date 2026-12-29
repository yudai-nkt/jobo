//! The engine's storage, descriptor and main loop, on the development
//! machine (plan 6a, Task 6).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::{Owned, STD, nape, need_of};

use jobo_bytecode::Bytecode;
use jobo_delivery::{Action, Report};
use jobo_device::{
    Capacity, DESCRIPTOR_MAGIC, DESCRIPTOR_VERSION, DESCRIPTOR_WORDS, Descriptor, DescriptorError,
    Keyboard, Pool, Shortfall, Start,
};
use jobo_runtime::{HostEvent, HostLed, KeyboardReport, Time};

/// A keyboard of `keys` direct keys `K0`, … on `Virtual`, eager
/// debounce of 5 ms, and an indicator bound to Caps Lock, then `rest`.
fn program(keys: usize, rest: &str) -> Vec<u8> {
    let mut pins = String::new();
    let mut wired = String::new();
    for i in 0..keys {
        pins.push_str(&format!("D{i} = P{i}; "));
        wired.push_str(&format!("K{i} = direct(D{i}, active: Low); "));
    }
    let src = format!(
        "import intrinsic.mcu;\n\
         import std.tap_hold.{{tap_or_hold, by_term}};\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ {pins}D20 = P20; }}; }}\n\
         hardware Pad {{ board: Bd; keys {{ {wired}}}; indicator CapsInd = led(D20, lit: High); debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }}\n\
         {rest}\n\
         bind CapsInd = host.caps_lock;\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    );
    let a = jobo_sema::check(&src, &jobo_sema::Modules(STD));
    let ir =
        a.ir.clone()
            .unwrap_or_else(|| panic!("{:?}", a.lines(&src)));
    jobo_ir::to_bytecode(&ir).unwrap()
}

const POOLS: [Pool; 12] = [
    Pool::Words,
    Pool::Activations,
    Pool::Claims,
    Pool::Deferred,
    Pool::Scoped,
    Pool::Slots,
    Pool::Layouts,
    Pool::Keys,
    Pool::Encoders,
    Pool::Held,
    Pool::Backlog,
    Pool::Depth,
];

#[test]
fn need_is_what_new_takes() {
    let bytes = program(
        6,
        "keymap keys { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: by_term); _ => B; }",
    );
    let need = need_of(&bytes);
    let mut exact = Owned::new(&need);
    assert!(Keyboard::new(Bytecode::new(&bytes).unwrap(), exact.pools(), 0).is_ok());
    for pool in POOLS {
        let have = need.get(pool);
        if have == 0 {
            continue;
        }
        let mut short = need;
        short.set(pool, have - 1);
        let mut owned = Owned::new(&short);
        match Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0) {
            Err(Start::Short(s)) => assert_eq!(
                s,
                Shortfall {
                    pool,
                    need: have,
                    have: have - 1
                }
            ),
            other => panic!("{pool:?}: {:?}", other.err()),
        }
    }
}

/// Runs `kb` from 0 to `until` µs, scanning every millisecond with
/// `closed(t, key)`, polling after each step; gives the keyboard reports
/// delivered, with when.
fn drive(
    kb: &mut Keyboard<'_>,
    until: Time,
    closed: &dyn Fn(Time, u16) -> bool,
    lit: &mut Vec<(Time, u16, bool)>,
) -> Vec<(Time, KeyboardReport)> {
    let mut got = Vec::new();
    let mut t = 0;
    while t <= until {
        kb.scan(t, &mut |k| closed(t, k));
        kb.step(t, &mut |i, on| lit.push((t, i, on)));
        while let Some(r) = kb.poll(t) {
            if let Report::Keyboard(r) = r {
                got.push((t, r));
            }
        }
        t += 1000;
    }
    got
}

fn a() -> KeyboardReport {
    KeyboardReport {
        mods: 0,
        keys: [1, 0, 0, 0],
    }
}

#[test]
fn a_key_becomes_a_report() {
    let bytes = program(1, "keymap keys { K0 => A; }");
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    kb.connect(0);
    let got = drive(
        &mut kb,
        40_000,
        &|t, k| k == 0 && (5_000..30_000).contains(&t),
        &mut Vec::new(),
    );
    let reports: Vec<KeyboardReport> = got.iter().map(|(_, r)| *r).collect();
    assert_eq!(
        reports,
        [KeyboardReport::default(), a(), KeyboardReport::default()]
    );
    // Within L (1 ms) and a scan of the press.
    assert!((5_000..=7_000).contains(&got[1].0), "{got:?}");
    assert!((30_000..=32_000).contains(&got[2].0), "{got:?}");
}

#[test]
fn an_indicator_follows_caps() {
    let bytes = program(1, "keymap keys { K0 => A; }");
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    let mut lit = Vec::new();
    drive(&mut kb, 3_000, &|_, _| false, &mut lit);
    assert_eq!(lit, []);
    assert!(kb.host(4_000, HostEvent::Led(HostLed::Caps, true)));
    kb.step(4_000, &mut |i, on| lit.push((4_000, i, on)));
    kb.step(5_000, &mut |i, on| lit.push((5_000, i, on)));
    assert_eq!(
        lit.iter().map(|&(_, i, on)| (i, on)).collect::<Vec<_>>(),
        [(0, true)]
    );
}

#[test]
fn bootloader_waits_for_delivery() {
    let bytes = program(2, "keymap keys { K0 => bootloader(); K1 => A; }");
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    kb.connect(0);
    let mut t = 0;
    // `K1` (`A`) is pressed first and its report left queued; then
    // `K0` enters the bootloader.
    let mut action = None;
    while t <= 9_000 {
        kb.scan(t, &mut |k| (k == 1 && t >= 5_000) || (k == 0 && t >= 7_000));
        action = kb.step(t, &mut |_, _| {});
        if t < 5_000 {
            while kb.poll(t).is_some() {}
        }
        t += 1000;
    }
    assert_eq!(action, None, "a report is still queued before it");
    let mut polled = Vec::new();
    while let Some(r) = kb.poll(t) {
        polled.push(r);
    }
    assert_eq!(polled, [Report::Keyboard(a())]);
    assert_eq!(kb.step(t, &mut |_, _| {}), Some(Action::Bootloader));
}

#[test]
fn descriptor_round_trip() {
    let d = Descriptor {
        mcu: 1,
        bootloader: 1,
        app_address: 0x27000,
        bytecode_address: 0xDD000,
        bytecode_len: 0x10000,
        capacity: Capacity {
            words: 4096,
            activations: 64,
            claims: 256,
            deferred: 64,
            scoped: 64,
            slots: 64,
            layouts: 256,
            keys: 64,
            encoders: 8,
            held: 512,
            backlog: 512,
            depth: 128,
        },
    };
    let words = d.to_words();
    assert_eq!(DESCRIPTOR_WORDS, 20);
    assert_eq!(words[19], 128);
    assert_eq!(words.len(), DESCRIPTOR_WORDS);
    let mut bin = vec![0xAAu8; 0x400];
    bin.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    bin.extend([0x55; 64]);
    assert_eq!(Descriptor::find(&bin), Ok((d, 0x400)));
    assert_eq!(
        Descriptor::find(&bin[..0x400]),
        Err(DescriptorError::Missing)
    );
    assert_eq!(
        Descriptor::find(&bin[..0x410]),
        Err(DescriptorError::Truncated)
    );
    let mut twice = bin.clone();
    twice.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    assert_eq!(Descriptor::find(&twice), Err(DescriptorError::Twice));
}

/// The descriptor of version 1, before `depth` was added: 19 words.
fn version_1(at_end: bool) -> Vec<u8> {
    let mut words = vec![DESCRIPTOR_MAGIC[0], DESCRIPTOR_MAGIC[1], 1];
    words.extend([1, 1, 0x27000, 0xDD000, 0x10000]);
    words.extend([64; 11]);
    let mut bin = vec![0xAAu8; 0x400];
    bin.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    if !at_end {
        bin.extend([0x55; 64]);
    }
    bin
}

#[test]
fn the_descriptor_version_is_0_until_the_first_release() {
    assert_eq!(DESCRIPTOR_VERSION, 0);
    let d = Descriptor {
        mcu: 1,
        bootloader: 1,
        app_address: 0x27000,
        bytecode_address: 0xDD000,
        bytecode_len: 0x10000,
        capacity: Capacity::default(),
    };
    assert_eq!(d.to_words()[2], 0);
}

#[test]
fn a_version_1_descriptor_is_refused_by_its_version() {
    // Followed by more of the binary: its next word is not taken as `depth`.
    assert_eq!(
        Descriptor::find(&version_1(false)),
        Err(DescriptorError::Version)
    );
    // At the binary's end: the version is named, not a truncation.
    assert_eq!(
        Descriptor::find(&version_1(true)),
        Err(DescriptorError::Version)
    );
}

#[test]
fn a_suspend_the_scan_cannot_take_is_given_again() {
    let bytes = program(1, "keymap keys { K0 => A; }");
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    kb.connect(0);
    kb.scan(1_000, &mut |_| false);
    // This scan takes four host events (`HOST_PER_SCAN`).
    for on in [true, false, true, false] {
        assert!(kb.host(1_000, HostEvent::Led(HostLed::Num, on)));
    }
    assert!(
        !kb.suspend(1_000),
        "the scan is full: the caller must retry"
    );
    kb.scan(2_000, &mut |_| false);
    assert!(kb.suspend(2_000));
    assert!(kb.resume(3_000));
}

#[test]
fn the_need_includes_depth() {
    assert_eq!(need_of(&nape()).depth, 6);
}

#[test]
fn a_shallow_stack_is_short() {
    let bytes = nape();
    let mut cap = need_of(&bytes);
    cap.depth = 5;
    let mut owned = Owned::new(&cap);
    match Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0) {
        Err(Start::Short(s)) => assert_eq!(
            s,
            Shortfall {
                pool: Pool::Depth,
                need: 6,
                have: 5
            }
        ),
        other => panic!("{:?}", other.err()),
    }
}
