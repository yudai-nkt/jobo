//! The MCU descriptions of `intrinsic.mcu` (Rule 10.10), as data. The
//! MCUs themselves, their names and their numbers in the bytecode, are
//! `jobo_bytecode::target::Mcu`; so are the bootloaders of
//! `intrinsic.boot` (`Bootloader`).

use jobo_bytecode::target::Mcu;

/// How an MCU's pins are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinNaming {
    /// `P0`, `P1`, …: pin *n* is `P{n}`, without leading zeros.
    Flat,
    /// `P0_00`, `P0_01`, …, `P1_00`, …: two digits after the port; pin
    /// `P{p}_{n}` is `per_port × p + n`, which is also how `embassy-nrf`
    /// numbers it.
    Port { per_port: u32 },
}

/// One MCU description.
#[derive(Debug)]
pub(crate) struct McuDesc {
    pub naming: PinNaming,
    /// The number of pins: their indices are `0..pins`.
    pub pins: u32,
    /// Pins reserved for fixed purposes, such as USB.
    pub reserved: &'static [u32],
    /// The scan period of every scan method, in µs. The specification
    /// fixes no value (ch. 4); `Virtual`'s is the one ch. 4's vectors
    /// assume, with a clock that has no error.
    pub scan_period: u64,
}

/// The MCU every implementation provides: pins `P0`–`P29`, of which
/// `P24` and `P25` are reserved for USB (Rule 10.10; design §5.4).
pub(crate) const VIRTUAL: McuDesc = McuDesc {
    naming: PinNaming::Flat,
    pins: 30,
    reserved: &[24, 25],
    scan_period: 1_000,
};

/// Nordic's nRF52840 (aQFN73): pins `P0_00`–`P0_31` and `P1_00`–`P1_15`.
/// Reserved: `P0_18`, the reset pin the bootloader enables, and `P0_09`
/// and `P0_10`, the NFC pins, which are not general-purpose unless UICR
/// is rewritten, which the engine does not do. USB has pins of its own.
/// The scan period is 1 ms (milestone 4 design, §5.5).
pub(crate) const NRF52840: McuDesc = McuDesc {
    naming: PinNaming::Port { per_port: 32 },
    pins: 48,
    reserved: &[9, 10, 18],
    scan_period: 1_000,
};

/// The description of `mcu`.
pub(crate) const fn desc(mcu: Mcu) -> &'static McuDesc {
    match mcu {
        Mcu::Virtual => &VIRTUAL,
        Mcu::Nrf52840 => &NRF52840,
    }
}

/// A number written in decimal digits only, without a leading zero
/// unless it is 0 itself.
fn decimal(digits: &str) -> Option<u32> {
    if digits.is_empty() || (digits.len() > 1 && digits.starts_with('0')) {
        return None;
    }
    let mut n: u32 = 0;
    for c in digits.chars() {
        n = n.checked_mul(10)?.checked_add(c.to_digit(10)?)?;
    }
    Some(n)
}

/// The index of the pin of `mcu` named `name` (`P7` is 7 on `Virtual`,
/// `P1_03` is 35 on `nRF52840`).
pub(crate) fn mcu_pin(mcu: &McuDesc, name: &str) -> Option<u32> {
    let rest = name.strip_prefix('P')?;
    let n = match mcu.naming {
        PinNaming::Flat => decimal(rest)?,
        PinNaming::Port { per_port } => {
            let (port, pin) = rest.split_once('_')?;
            let port = decimal(port)?;
            if pin.len() != 2 || !pin.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let pin: u32 = pin.bytes().fold(0, |n, b| n * 10 + u32::from(b - b'0'));
            if pin >= per_port {
                return None;
            }
            port.checked_mul(per_port)?.checked_add(pin)?
        }
    };
    (n < mcu.pins).then_some(n)
}
