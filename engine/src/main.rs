//! The engine: the prebuilt executable that runs a program's bytecode on
//! an nRF52840 with the Adafruit nRF52 bootloader
//! (`docs/implementation/engine.md`). Everything but the hardware is in
//! `jobo-device`; this crate reads pins, talks USB and waits.
#![no_std]
#![no_main]

mod flash;
mod pools;
mod usb;

use core::cell::Cell;

use embassy_executor::Spawner;
use embassy_nrf::config::{Config, Debug, HfclkSource, LfclkSource};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::Timer;
use jobo_bytecode::target::{Bootloader, Mcu};
use jobo_device::{DESCRIPTOR_WORDS, Descriptor, Keyboard, Status};

/// What this engine is, for `jobo build` and for the start-up check.
const ENGINE: Descriptor = Descriptor {
    mcu: Mcu::Nrf52840.word(),
    bootloader: Bootloader::AdafruitNrf52.word(),
    app_address: 0x27000,
    bytecode_address: flash::REGION_ADDRESS,
    bytecode_len: flash::REGION_LEN,
    capacity: pools::CAPACITY,
};

/// The descriptor `jobo build` finds in the engine binary by its magic.
#[used]
static DESCRIPTOR: [u32; DESCRIPTOR_WORDS] = ENGINE.to_words();

/// The engine's status, as the diagnostics report it.
static STATUS: Mutex<CriticalSectionRawMutex, Cell<Status>> =
    Mutex::new(Cell::new(Status::Running));

pub fn status() -> Status {
    STATUS.lock(|c| c.get())
}

fn set_status(s: Status) {
    STATUS.lock(|c| c.set(s));
}

/// The least time between two reports the USB code asks for: none, since
/// the HID endpoints are polled every millisecond.
const MIN_INTERVAL: u64 = 0;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut config = Config::default();
    // USB needs the crystal; the RC oscillator works on every board.
    config.hfclk_source = HfclkSource::ExternalXtal;
    config.lfclk_source = LfclkSource::InternalRC;
    // Leave the UICR alone: the bootloader's settings live there.
    config.debug = Debug::NotConfigured;
    let p = embassy_nrf::init(config);
    usb::start(spawner, p.USBD);
    let keyboard = match jobo_device::open(flash::region(), &ENGINE) {
        Ok(code) => match Keyboard::new(code, pools::take(), MIN_INTERVAL) {
            Ok(kb) => Some(kb),
            Err(e) => {
                set_status(Status::Start(e));
                None
            }
        },
        Err(s) => {
            set_status(s);
            None
        }
    };
    if keyboard.is_some() {
        set_status(Status::Running);
    }
    // Scanning comes with Task 5.
    loop {
        Timer::after_secs(3600).await;
    }
}

/// Stops. Task 7 replaces this with the panic marker and a reset.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        cortex_m::asm::wfi();
    }
}
