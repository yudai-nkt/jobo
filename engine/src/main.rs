//! The engine: the prebuilt executable that runs a program's bytecode on
//! an nRF52840 with the Adafruit nRF52 bootloader
//! (`docs/implementation/engine.md`). Everything but the hardware is in
//! `jobo-device`; this crate reads pins, talks USB and waits.
#![no_std]
#![no_main]

mod diag;
mod fault;
mod flash;
mod pins;
mod pools;
mod scan;
mod stack;
mod usb;

use core::cell::Cell;

use embassy_executor::Spawner;
use embassy_nrf::config::{Config, Debug, HfclkSource, LfclkSource};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Instant, Ticker, Timer};
use jobo_bytecode::HostSetting;
use jobo_bytecode::target::{Bootloader, Mcu};
use jobo_delivery::Action;
use jobo_device::{DESCRIPTOR_WORDS, Descriptor, Keyboard, Start, Status, UsbEvent, deliver};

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
    // After a panic nothing runs until the keyboard starts again.
    let run = jobo_device::start_run(fault::take_mark(), || start(&mut pins));
    // Without a program, USB still starts, for the diagnostics.
    let host = run.as_ref().map(|r| r.host).unwrap_or_default();
    usb::start(spawner, usbd, host);
    match run {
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

/// A run: the keyboard, its wiring, the scan ticker, and the host
/// connection's settings.
struct Run {
    kb: Keyboard<'static>,
    wiring: scan::Wiring,
    ticker: Ticker,
    host: HostSetting,
}

/// The run of the program in flash, or why there is none.
fn start(pins: &mut pins::Pins) -> Result<Run, Status> {
    let code = jobo_device::open(flash::region(), &ENGINE)?;
    let bad = Status::Start(Start::Bytecode);
    let period = Duration::from_micros(code.timing().ok_or(bad)?.scan_period);
    // A period so long that the next tick overflows the clock is damage.
    let ticker = Ticker::try_every(period).ok_or(bad)?;
    let host = code.host().ok_or(bad)?;
    let wiring = scan::Wiring::new(&code, pins).ok_or(bad)?;
    let kb = Keyboard::new(code, pools::take(), MIN_INTERVAL).map_err(Status::Start)?;
    Ok(Run {
        kb,
        wiring,
        ticker,
        host,
    })
}

impl Run {
    /// Every scan period: reads the pins, gives the USB events that
    /// arrived since the last scan, processes what the boundary lets
    /// through, and hands reports to USB (`jobo-delivery`'s caller
    /// order).
    async fn go(mut self) -> ! {
        // The LED report the program has seen, and a USB event the last
        // scan could not take.
        let mut leds = 0u8;
        let mut waiting: Option<UsbEvent> = None;
        loop {
            let now = Instant::now().as_micros();
            self.wiring.scan(&mut self.kb, now);
            // An event arrived at this scan, as far as the program can
            // tell: the boundary's time never goes back (Rule 4.12).
            while let Some(e) = waiting.take().or_else(|| usb::EVENTS.try_receive().ok()) {
                if !deliver(&mut self.kb, now, e, &mut leds) {
                    waiting = Some(e);
                    break;
                }
            }
            let wiring = &mut self.wiring;
            let action = self.kb.step(now, &mut |i, on| wiring.indicate(i, on));
            // Delivery gives nothing while the host is away or asleep.
            while !usb::REPORTS.is_full() {
                let Some(r) = self.kb.poll(now) else { break };
                let _ = usb::REPORTS.try_send(r);
            }
            if self.kb.wake() {
                usb::WAKE.signal(());
            }
            if let Some(f) = self.kb.fault() {
                set_status(Status::Fault(f));
            }
            if let Some(action) = action {
                usb::flush().await;
                match action {
                    Action::Reset => fault::reset(),
                    Action::Bootloader => fault::enter_bootloader(),
                }
            }
            self.ticker.next().await;
            // A ticker that is behind does not wait, and USB runs on the
            // same executor: let it run every scan.
            embassy_futures::yield_now().await;
        }
    }
}
