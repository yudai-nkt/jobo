//! The numbers of the target MCU and bootloader (header words 4 and 5).

use jobo_bytecode::target::{Bootloader, Mcu, NO_BOOTLOADER, PinNaming, Target};

/// The numbers are part of the format: an engine built earlier reads
/// them, so they never change.
#[test]
fn the_numbers_are_fixed() {
    assert_eq!(NO_BOOTLOADER, 0);
    assert_eq!(Mcu::Virtual.word(), 0);
    assert_eq!(Mcu::Nrf52840.word(), 1);
    assert_eq!(Bootloader::AdafruitNrf52.word(), 1);
}

#[test]
fn every_mcu_is_found_by_its_word_and_its_name() {
    for m in Mcu::ALL {
        assert_eq!(Mcu::from_word(m.word()), Some(m));
        assert_eq!(Mcu::from_name(m.name()), Some(m));
    }
    assert_eq!(Mcu::from_name("nRF52840"), Some(Mcu::Nrf52840));
    assert_eq!(Mcu::from_word(99), None);
    assert_eq!(Mcu::from_name("Absent"), None);
}

#[test]
fn every_bootloader_is_found_by_its_word_and_its_name() {
    for b in Bootloader::ALL {
        assert_eq!(Bootloader::from_word(b.word()), Some(b));
        assert_eq!(Bootloader::from_name(b.name()), Some(b));
    }
    assert_eq!(
        Bootloader::from_name("adafruit_nrf52"),
        Some(Bootloader::AdafruitNrf52)
    );
    assert_eq!(Bootloader::from_word(NO_BOOTLOADER), None);
    assert_eq!(Bootloader::from_word(99), None);
}

#[test]
fn a_target_is_two_words() {
    let t = Target {
        mcu: Mcu::Nrf52840,
        bootloader: Some(Bootloader::AdafruitNrf52),
    };
    assert_eq!(t.words(), (1, 1));
    assert_eq!(Target::from_words(1, 1), Some(t));
    let bare = Target {
        mcu: Mcu::Virtual,
        bootloader: None,
    };
    assert_eq!(bare.words(), (0, 0));
    assert_eq!(Target::from_words(0, 0), Some(bare));
    assert_eq!(Target::default(), bare);
    assert_eq!(Target::from_words(99, 0), None);
    assert_eq!(Target::from_words(1, 99), None);
}

/// The pins an MCU reserves, as the compiler and the engine both read
/// them.
#[test]
fn the_reserved_pins_are_each_mcus() {
    let reserved = |m: Mcu| (0..64).filter(|&p| m.is_reserved(p)).collect::<Vec<u32>>();
    assert_eq!(reserved(Mcu::Virtual), [24, 25]);
    assert_eq!(reserved(Mcu::Nrf52840), [9, 10, 18]);
    assert_eq!(Mcu::Nrf52840.reserved(), 1 << 9 | 1 << 10 | 1 << 18);
    // A pin past the mask is no reserved pin.
    assert!(!Mcu::Nrf52840.is_reserved(64));
    assert!(!Mcu::Nrf52840.is_reserved(u32::MAX));
}

/// Every reserved pin is one the MCU has, except `Virtual`'s, which has
/// no engine and so no pins to set up.
#[test]
fn the_nrf52840_reserves_only_its_own_pins() {
    for p in 0..64 {
        if Mcu::Nrf52840.is_reserved(p) {
            assert!(p < Mcu::Nrf52840.pins());
        }
    }
}

/// How `intrinsic.mcu` names each MCU's pins (Rule 10.10).
#[test]
fn each_mcu_names_its_pins() {
    assert_eq!(Mcu::Virtual.naming(), PinNaming::Flat);
    assert_eq!(Mcu::Nrf52840.naming(), PinNaming::Port { per_port: 32 });
}
