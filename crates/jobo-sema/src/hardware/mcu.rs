//! The MCU descriptions of `intrinsic.mcu` (Rule 10.10), as data.

/// One MCU description: its pins are `P0` to `P{pins - 1}`.
#[derive(Debug)]
pub(crate) struct McuDesc {
    pub name: &'static str,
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
    name: "Virtual",
    pins: 30,
    reserved: &[24, 25],
    scan_period: 1_000,
};

/// The MCU descriptions of `intrinsic.mcu`, by index (`Entity::Mcu`).
pub(crate) const MCUS: [&McuDesc; 1] = [&VIRTUAL];

/// The index of the pin of `mcu` named `name` (`P7` is 7).
pub(crate) fn mcu_pin(mcu: &McuDesc, name: &str) -> Option<u32> {
    let digits = name.strip_prefix('P')?;
    let mut n: u32 = 0;
    for (i, c) in digits.chars().enumerate() {
        let d = c.to_digit(10)?;
        if i > 0 && n == 0 {
            return None; // a leading zero
        }
        n = n.checked_mul(10)?.checked_add(d)?;
    }
    (!digits.is_empty() && n < mcu.pins).then_some(n)
}
