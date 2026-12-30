//! The numbers of the target MCU and bootloader, in header words 4 and 5
//! (`docs/implementation/bytecode-format.md`). The compiler writes them,
//! and the engine and `jobo build` compare them with the engine's own.
//!
//! The numbers are part of the format: an engine built by an earlier
//! compiler reads them. Each variant's number is written out, never left
//! to declaration order. A number is never changed or reused; a new MCU
//! or bootloader takes the next unused number and is appended to `ALL`.
//! The header holds the words, not these types, so a number this
//! compiler does not know is read as it is and only fails to match.

/// The word for no bootloader named. Every program has an MCU, since
/// every program that runs has a board (Rule 10.10).
pub const NO_BOOTLOADER: u32 = 0;

/// How an MCU's pins are named in `intrinsic.mcu` (Rule 10.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinNaming {
    /// `P0`, `P1`, …: pin *n* is `P{n}`, without leading zeros.
    Flat,
    /// `P0_00`, `P0_01`, …, `P1_00`, …: two digits after the port; pin
    /// `P{p}_{n}` is `per_port × p + n`, which is also how `embassy-nrf`
    /// numbers it.
    Port { per_port: u32 },
}

/// An MCU of `intrinsic.mcu` (Rule 10.10). `Virtual` is 0 and the
/// default: the MCU of no device, which programs without a board, such
/// as tests, run on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum Mcu {
    /// `Virtual`, which has no engine.
    #[default]
    Virtual = 0,
    /// `nRF52840`.
    Nrf52840 = 1,
}

impl Mcu {
    /// Every MCU, in the order of their numbers.
    pub const ALL: [Mcu; 2] = [Mcu::Virtual, Mcu::Nrf52840];

    /// Its number in the header.
    pub const fn word(self) -> u32 {
        self as u32
    }

    /// Its name in `intrinsic.mcu`.
    pub const fn name(self) -> &'static str {
        match self {
            Mcu::Virtual => "Virtual",
            Mcu::Nrf52840 => "nRF52840",
        }
    }

    /// Its GPIO pins: pin `n` is port `n / 32`, pin `n % 32`, as
    /// `intrinsic.mcu` numbers them. `Virtual` has none. At most 64, so
    /// an engine can mark the pins in use in one word.
    pub const fn pins(self) -> u32 {
        match self {
            Mcu::Virtual => 0,
            Mcu::Nrf52840 => 48,
        }
    }

    /// How `intrinsic.mcu` names its pins. The compiler reads the names
    /// with it, and the engine writes them, so the two name a pin alike.
    pub const fn naming(self) -> PinNaming {
        match self {
            Mcu::Virtual => PinNaming::Flat,
            Mcu::Nrf52840 => PinNaming::Port { per_port: 32 },
        }
    }

    /// Its pins that no program may use, one bit each (pin `n` is bit
    /// `n`): the reset and NFC pins of the nRF52840, whose use as GPIO
    /// would rewrite the UICR, which the bootloader owns; `Virtual`'s
    /// `P24` and `P25`, which stand for USB (Rule 10.10). The compiler
    /// refuses a program that uses one (Rule 4.3), and the engine
    /// refuses a bytecode that does and never hands one out, so the two
    /// agree because both ask here.
    pub const fn reserved(self) -> u64 {
        match self {
            Mcu::Virtual => 1 << 24 | 1 << 25,
            Mcu::Nrf52840 => 1 << 9 | 1 << 10 | 1 << 18,
        }
    }

    /// Whether pin `pin` is one of [`Mcu::reserved`].
    pub const fn is_reserved(self, pin: u32) -> bool {
        match 1u64.checked_shl(pin) {
            Some(bit) => self.reserved() & bit != 0,
            None => false,
        }
    }

    /// The MCU numbered `word`, if any.
    pub fn from_word(word: u32) -> Option<Mcu> {
        Self::ALL.into_iter().find(|m| m.word() == word)
    }

    /// The MCU named `name` in `intrinsic.mcu`, if any.
    pub fn from_name(name: &str) -> Option<Mcu> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// A bootloader of `intrinsic.boot` (Rule 10.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Bootloader {
    /// `adafruit_nrf52`: UF2, the SoftDevice S140 kept.
    AdafruitNrf52 = 1,
}

impl Bootloader {
    /// Every bootloader, in the order of their numbers.
    pub const ALL: [Bootloader; 1] = [Bootloader::AdafruitNrf52];

    /// Its number in the header.
    pub const fn word(self) -> u32 {
        self as u32
    }

    /// Its name in `intrinsic.boot`.
    pub const fn name(self) -> &'static str {
        match self {
            Bootloader::AdafruitNrf52 => "adafruit_nrf52",
        }
    }

    /// The bootloader numbered `word`, if any.
    pub fn from_word(word: u32) -> Option<Bootloader> {
        Self::ALL.into_iter().find(|b| b.word() == word)
    }

    /// The bootloader named `name` in `intrinsic.boot`, if any.
    pub fn from_name(name: &str) -> Option<Bootloader> {
        Self::ALL.into_iter().find(|b| b.name() == name)
    }
}

/// An MCU and the bootloader on it, if one is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Target {
    pub mcu: Mcu,
    pub bootloader: Option<Bootloader>,
}

impl Target {
    /// Header words 4 and 5.
    pub const fn words(self) -> (u32, u32) {
        let boot = match self.bootloader {
            Some(b) => b.word(),
            None => NO_BOOTLOADER,
        };
        (self.mcu.word(), boot)
    }

    /// The target of header words 4 and 5; `None` if either number is
    /// unknown.
    pub fn from_words(mcu: u32, bootloader: u32) -> Option<Target> {
        let bootloader = match bootloader {
            NO_BOOTLOADER => None,
            w => Some(Bootloader::from_word(w)?),
        };
        Some(Target {
            mcu: Mcu::from_word(mcu)?,
            bootloader,
        })
    }
}
