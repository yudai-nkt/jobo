//! Opening the bytecode region, and the engine's status as text (plan
//! 6b, Task 3).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::nape;

use jobo_bytecode::target::Mcu;
use jobo_bytecode::{Bytecode, Section, seal};
use jobo_device::{
    Capacity, Descriptor, Pool, Shortfall, Start, Status, Wiring, describe, describe_stack, open,
    start_run,
};

/// The XIAO's engine: nRF52840 with adafruit_nrf52.
fn xiao() -> Descriptor {
    Descriptor {
        mcu: 1,
        bootloader: 1,
        app_address: 0x27000,
        bytecode_address: 0xDD000,
        bytecode_len: 0x10000,
        capacity: Capacity::default(),
    }
}

/// `bytes` in an erased region of 64 KiB.
fn region(bytes: &[u8]) -> Vec<u8> {
    let mut r = vec![0xFF; 0x10000];
    r[..bytes.len()].copy_from_slice(bytes);
    r
}

fn text(s: &Status) -> String {
    let mut out = String::new();
    describe(s, &mut |piece| out.push_str(piece));
    out
}

#[test]
fn an_erased_region_is_no_bytecode() {
    let erased = [0xFFu8; 4096];
    assert!(matches!(open(&erased, &xiao()), Err(Status::NoBytecode(_))));
}

#[test]
fn a_bad_checksum_is_no_bytecode() {
    let mut bytes = nape();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    let r = region(&bytes);
    assert!(matches!(open(&r, &xiao()), Err(Status::NoBytecode(_))));
}

#[test]
fn another_target_is_named() {
    let r = region(&nape());
    let mut d = xiao();
    d.mcu = 0;
    assert_eq!(
        open(&r, &d).err(),
        Some(Status::Target {
            engine: (0, 1),
            program: (1, 1)
        })
    );
}

#[test]
fn the_nape_bytecode_opens() {
    let bytes = nape();
    let r = region(&bytes);
    let code = open(&r, &xiao()).unwrap();
    assert_eq!(code.target(), (1, 1));
}

/// Where a bytecode's wiring lies in its words: the first key's wiring,
/// then the key and encoder counts.
#[derive(Clone, Copy)]
struct Wires {
    at: usize,
    keys: usize,
    encoders: usize,
}

/// `bytes` with `edit` applied to its words, sealed again.
fn rewired(bytes: &[u8], edit: &mut dyn FnMut(&mut [u32], Wires)) -> Vec<u8> {
    let (hw, _) = Bytecode::new(bytes).unwrap().section(Section::Hardware);
    let mut words: Vec<u32> = bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let hw = hw as usize;
    // The key count, each key's six setting words, the encoder count,
    // each encoder's two, then the host's two (hardware.rs).
    let keys = words[hw + 4] as usize;
    let encoders_at = hw + 5 + keys * 6;
    let encoders = words[encoders_at] as usize;
    let at = encoders_at + 1 + encoders * 2 + 2;
    edit(&mut words, Wires { at, keys, encoders });
    seal(&mut words);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// The status of a wiring `problem` on the nRF52840.
fn nrf(problem: Wiring) -> Status {
    Status::Wiring {
        mcu: Mcu::Nrf52840,
        problem,
    }
}

fn refused(bytes: &[u8]) -> Option<Status> {
    let r = region(bytes);
    open(&r, &xiao()).err()
}

#[test]
fn a_pin_the_mcu_lacks_is_refused() {
    // Key 0's wiring: the method word, the pin, the level.
    let bytes = rewired(&nape(), &mut |w, x| w[x.at + 1] = 48);
    assert_eq!(refused(&bytes), Some(nrf(Wiring::NoSuchPin(48))));
}

#[test]
fn a_reserved_pin_is_refused() {
    let bytes = rewired(&nape(), &mut |w, x| w[x.at + 1] = 9);
    let s = nrf(Wiring::Reserved(9));
    assert_eq!(refused(&bytes), Some(s));
    assert_eq!(
        text(&s),
        "cannot start: the program uses pin P0_09, which the engine reserves"
    );
}

#[test]
fn the_other_reserved_pins_are_refused() {
    for pin in [10, 18] {
        let bytes = rewired(&nape(), &mut |w, x| w[x.at + 1] = pin);
        assert_eq!(refused(&bytes), Some(nrf(Wiring::Reserved(pin))));
    }
}

#[test]
fn a_pin_two_keys_share_is_refused() {
    let mut shared = 0;
    let bytes = rewired(&nape(), &mut |w, x| {
        shared = w[x.at + 1];
        w[x.at + 4] = shared;
    });
    assert_eq!(refused(&bytes), Some(nrf(Wiring::UsedTwice(shared))));
}

#[test]
fn an_indicator_on_a_key_pin_is_refused() {
    let mut shared = 0;
    let bytes = rewired(&nape(), &mut |w, x| {
        shared = w[x.at + 1];
        w[x.at + x.keys * 3 + x.encoders * 2] = shared;
    });
    assert_eq!(refused(&bytes), Some(nrf(Wiring::UsedTwice(shared))));
}

#[test]
fn a_key_on_no_direct_pin_is_refused() {
    // Another scan method, which the engine does not scan.
    let bytes = rewired(&nape(), &mut |w, x| {
        w[x.at] = 1;
        w[x.at + 1] = 0;
        w[x.at + 2] = 0;
    });
    assert_eq!(refused(&bytes), Some(nrf(Wiring::NotDirect)));
}

/// A pin is named as `intrinsic.mcu` names it on the engine's MCU:
/// `Virtual`'s pins have no port.
#[test]
fn a_pin_is_named_as_its_mcu_names_it() {
    let s = Status::Wiring {
        mcu: Mcu::Virtual,
        problem: Wiring::Reserved(24),
    };
    assert_eq!(
        text(&s),
        "cannot start: the program uses pin P24, which the engine reserves"
    );
}

#[test]
fn the_wiring_problems_are_described() {
    let said = |w| text(&nrf(w));
    assert_eq!(
        said(Wiring::Unreadable),
        "cannot start: the program's wiring does not read"
    );
    assert_eq!(
        said(Wiring::NotDirect),
        "cannot start: a key of the program is on no direct pin, the only scan method the engine has"
    );
    assert_eq!(
        said(Wiring::NoSuchPin(48)),
        "cannot start: the program uses pin P1_16, which the MCU does not have"
    );
    assert_eq!(
        said(Wiring::UsedTwice(35)),
        "cannot start: the program uses pin P1_03 twice"
    );
    assert_eq!(
        said(Wiring::Reserved(18)),
        "cannot start: the program uses pin P0_18, which the engine reserves"
    );
}

#[test]
fn the_rewiring_helper_keeps_a_valid_program() {
    let bytes = rewired(&nape(), &mut |_, _| {});
    assert!(open(&region(&bytes), &xiao()).is_ok());
}

#[test]
fn every_mcu_has_its_pin_count() {
    assert_eq!(Mcu::Nrf52840.pins(), 48);
    assert_eq!(Mcu::Virtual.pins(), 0);
}

#[test]
fn a_short_pool_is_described() {
    let s = Status::Start(Start::Short(Shortfall {
        pool: Pool::Words,
        need: 24,
        have: 3,
    }));
    assert_eq!(
        text(&s),
        "cannot start: the program needs 24 words, the engine has 3"
    );
}

#[test]
fn a_wrong_target_is_described() {
    let s = Status::Target {
        engine: (1, 1),
        program: (0, 0),
    };
    assert_eq!(
        text(&s),
        "cannot start: the engine is for nRF52840 with bootloader adafruit_nrf52, the program for Virtual with no bootloader"
    );
}

#[test]
fn unknown_targets_are_numbers() {
    let s = Status::Target {
        engine: (1, 1),
        program: (4_000_000_000, 7),
    };
    assert_eq!(
        text(&s),
        "cannot start: the engine is for nRF52840 with bootloader adafruit_nrf52, the program for MCU 4000000000 with bootloader 7"
    );
}

#[test]
fn a_panic_is_described() {
    assert_eq!(
        text(&Status::Panicked),
        "the last run panicked; unplug the keyboard to start again"
    );
}

#[test]
fn running_is_described() {
    assert_eq!(text(&Status::Running), "running");
}

#[test]
fn every_pool_has_the_name_jobo_build_uses() {
    assert_eq!(Pool::Depth.name(), "nesting levels");
    assert_eq!(Pool::Words.name(), "words");
}

#[test]
fn a_marked_start_reports_the_panic_and_runs_nothing() {
    let mut ran = false;
    let r: Result<(), Status> = start_run(true, || {
        ran = true;
        Ok(())
    });
    assert_eq!(r, Err(Status::Panicked));
    assert!(!ran, "nothing runs after a panic");
}

#[test]
fn an_unmarked_start_runs() {
    assert_eq!(start_run(false, || Ok(7)), Ok(7));
    let bad = nrf(Wiring::Unreadable);
    assert_eq!(start_run::<()>(false, || Err(bad)), Err(bad));
}

#[test]
fn the_stack_is_described() {
    let mut out = String::new();
    describe_stack(4_096, 98_304, &mut |s| out.push_str(s));
    assert_eq!(out, "stack: 4096 of 98304 bytes used at most");
}
