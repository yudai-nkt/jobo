//! The MCU's GPIO pins by their number in `intrinsic.mcu` (port × 32 +
//! pin), so the engine sets up the pins a bytecode names. Each pin is
//! taken from the HAL's peripherals by name: no pin is conjured.

use embassy_nrf::Peri;
use embassy_nrf::gpio::AnyPin;
use embassy_nrf::peripherals::USBD;
use jobo_bytecode::target::Mcu;

/// The nRF52840's pins.
pub const PINS: usize = Mcu::Nrf52840.pins() as usize;

/// Every pin, until the engine takes it, except those `Mcu::Nrf52840`
/// reserves (`P0_09` and `P0_10`, NFC, and `P0_18`, reset: using them as
/// GPIO changes the UICR, which the bootloader owns), which are `None`.
/// `jobo_device::open` refuses a bytecode that names one.
pub struct Pins([Option<Peri<'static, AnyPin>>; PINS]);

impl Pins {
    /// Pin `n`, once; `None` if the MCU lacks it or it was taken.
    pub fn take(&mut self, n: u32) -> Option<Peri<'static, AnyPin>> {
        self.0.get_mut(usize::try_from(n).ok()?)?.take()
    }
}

/// The pins the HAL does not hand out, since using them as GPIO needs
/// features that change the UICR; the MCU must reserve each.
const NOT_IN_HAL: [u32; 3] = [9, 10, 18];

const _: () = {
    let mut i = 0;
    while i < NOT_IN_HAL.len() {
        assert!(Mcu::Nrf52840.is_reserved(NOT_IN_HAL[i]));
        i += 1;
    }
};

/// The pins, and the USB peripheral, which the engine also uses.
pub fn split(p: embassy_nrf::Peripherals) -> (Pins, Peri<'static, USBD>) {
    let mut pins = [
        Some(p.P0_00.into()),
        Some(p.P0_01.into()),
        Some(p.P0_02.into()),
        Some(p.P0_03.into()),
        Some(p.P0_04.into()),
        Some(p.P0_05.into()),
        Some(p.P0_06.into()),
        Some(p.P0_07.into()),
        Some(p.P0_08.into()),
        None, // P0_09: the HAL has no such pin
        None, // P0_10: the HAL has no such pin
        Some(p.P0_11.into()),
        Some(p.P0_12.into()),
        Some(p.P0_13.into()),
        Some(p.P0_14.into()),
        Some(p.P0_15.into()),
        Some(p.P0_16.into()),
        Some(p.P0_17.into()),
        None, // P0_18: the HAL has no such pin
        Some(p.P0_19.into()),
        Some(p.P0_20.into()),
        Some(p.P0_21.into()),
        Some(p.P0_22.into()),
        Some(p.P0_23.into()),
        Some(p.P0_24.into()),
        Some(p.P0_25.into()),
        Some(p.P0_26.into()),
        Some(p.P0_27.into()),
        Some(p.P0_28.into()),
        Some(p.P0_29.into()),
        Some(p.P0_30.into()),
        Some(p.P0_31.into()),
        Some(p.P1_00.into()),
        Some(p.P1_01.into()),
        Some(p.P1_02.into()),
        Some(p.P1_03.into()),
        Some(p.P1_04.into()),
        Some(p.P1_05.into()),
        Some(p.P1_06.into()),
        Some(p.P1_07.into()),
        Some(p.P1_08.into()),
        Some(p.P1_09.into()),
        Some(p.P1_10.into()),
        Some(p.P1_11.into()),
        Some(p.P1_12.into()),
        Some(p.P1_13.into()),
        Some(p.P1_14.into()),
        Some(p.P1_15.into()),
    ];
    // Whatever the HAL has, the pins the MCU reserves are not handed
    // out (`Mcu::reserved`).
    for (n, pin) in (0u32..).zip(pins.iter_mut()) {
        if Mcu::Nrf52840.is_reserved(n) {
            *pin = None;
        }
    }
    (Pins(pins), p.USBD)
}
