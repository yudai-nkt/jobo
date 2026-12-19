//! The engine: the prebuilt executable that runs a program's bytecode on
//! an nRF52840 with the Adafruit nRF52 bootloader
//! (`docs/implementation/engine.md`). Everything but the hardware is in
//! `jobo-device`; this crate reads pins, talks USB and waits.
#![no_std]
#![no_main]

mod flash;
mod pins;
mod pools;
mod scan;
mod usb;

use core::cell::Cell;

use embassy_executor::Spawner;
use embassy_nrf::config::{Config, Debug, HfclkSource, LfclkSource};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Instant, Ticker, Timer};
use jobo_bytecode::target::{Bootloader, Mcu};
use jobo_device::{DESCRIPTOR_WORDS, Descriptor, Keyboard, Start, Status};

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
    let (mut pins, usbd) = pins::split(p);
    usb::start(spawner, usbd);
    match start(&mut pins) {
        Ok(run) => {
            set_status(Status::Running);
            run.go().await
        }
        Err(s) => {
            set_status(s);
            // Nothing runs; the diagnostics say why.
            loop {
                Timer::after_secs(3600).await;
            }
        }
    }
}

/// A run: the keyboard, its wiring, and how often to scan.
struct Run {
    kb: Keyboard<'static>,
    wiring: scan::Wiring,
    period: Duration,
}

/// The run of the program in flash, or why there is none.
fn start(pins: &mut pins::Pins) -> Result<Run, Status> {
    let code = jobo_device::open(flash::region(), &ENGINE)?;
    let bad = Status::Start(Start::Bytecode);
    let period = Duration::from_micros(code.timing().ok_or(bad)?.scan_period);
    let wiring = scan::Wiring::new(&code, pins).ok_or(bad)?;
    let kb = Keyboard::new(code, pools::take(), MIN_INTERVAL).map_err(Status::Start)?;
    Ok(Run { kb, wiring, period })
}

impl Run {
    /// Scans every period, and processes what the scan let through.
    async fn go(mut self) -> ! {
        let mut ticker = Ticker::every(self.period);
        loop {
            let now = Instant::now().as_micros();
            self.wiring.scan(&mut self.kb, now);
            let wiring = &mut self.wiring;
            // Task 7 acts on `reset` and `bootloader`.
            let _action = self.kb.step(now, &mut |i, on| wiring.indicate(i, on));
            ticker.next().await;
        }
    }
}

/// Stops. Task 7 replaces this with the panic marker and a reset.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        cortex_m::asm::wfi();
    }
}
