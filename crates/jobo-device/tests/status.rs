//! Opening the bytecode region, and the engine's status as text (plan
//! 6b, Task 3).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_device::{Capacity, Descriptor, Pool, Shortfall, Start, Status, describe, open};

const STD: &[(&str, &str)] = &[
    ("std.behaviors", include_str!("../../../std/behaviors.jobo")),
    ("std.tap_hold", include_str!("../../../std/tap_hold.jobo")),
    (
        "std.boards.xiao_nrf52840",
        include_str!("../../../std/boards/xiao_nrf52840.jobo"),
    ),
];

/// The owner's Nape, as `jobo build` compiles it.
fn nape() -> Vec<u8> {
    let src = include_str!("../../jobo-cli/tests/programs/nape.jobo");
    let a = jobo_sema::check(src, &jobo_sema::Modules(STD));
    let ir = a.ir.clone().unwrap_or_else(|| panic!("{:?}", a.lines(src)));
    jobo_ir::to_bytecode(&ir).unwrap()
}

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
