//! USB: everything the engine says to the host goes through here, so
//! that another driver can replace the nRF one (#117).
//!
//! Three interfaces (milestone 4 design, §5.5): the keyboard, with boot
//! protocol support; consumer control, without; and the diagnostics
//! serial port (CDC-ACM, owner's decision 2). What the host does comes
//! to the main loop on [`EVENTS`], in order; reports go out on
//! [`REPORTS`].

use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_nrf::{Peri, bind_interrupts, peripherals, usb};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{self, CdcAcmClass};
use embassy_usb::class::hid::{
    self, HidBootProtocol, HidProtocolMode, HidReader, HidReaderWriter, HidSubclass, HidWriter,
    ReportId, RequestHandler,
};
use embassy_usb::control::OutResponse;
use embassy_usb::{Builder, Handler, UsbDevice};
use jobo_bytecode::HostSetting;
use jobo_delivery::{Protocol, Report};
use jobo_device::{Bus, UsbEvent};
use jobo_usb::{KeyboardFormat, MAX_KEYBOARD_DESCRIPTOR, MAX_KEYBOARD_REPORT};
use static_cell::{ConstStaticCell, StaticCell};

bind_interrupts!(struct Irqs {
    USBD => usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => usb::vbus_detect::InterruptHandler;
});

type UsbDriver = Driver<'static, HardwareVbusDetect>;

/// pid.codes' test pair, for the MVP; a real PID before release is #119.
const VID: u16 = 0x1209;
const PID: u16 = 0x0001;

/// What the host did, in order, for the main loop. The loop takes them
/// every scan, so a handful between two scans is the most there are.
pub static EVENTS: Channel<CriticalSectionRawMutex, UsbEvent, 16> = Channel::new();

/// Reports for the host, from the main loop.
pub static REPORTS: Channel<CriticalSectionRawMutex, Report, 4> = Channel::new();

/// Set by the main loop when delivery asks a suspended host to resume.
pub static WAKE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Whether a report taken from [`REPORTS`] is still being written.
static WRITING: AtomicBool = AtomicBool::new(false);

/// The bus as the callbacks see it: whether it sleeps, and the protocol
/// the host chose (`jobo_device::Bus`).
static BUS: Mutex<CriticalSectionRawMutex, RefCell<Bus>> = Mutex::new(RefCell::new(Bus::new()));

/// Whether the engine may write to the bus: never while it is suspended.
fn may_write() -> bool {
    BUS.lock(|b| b.borrow().may_write())
}

fn protocol() -> Protocol {
    BUS.lock(|b| b.borrow().current_protocol())
}

/// Where the bus sends its events.
type Sink<'a> = &'a mut dyn FnMut(UsbEvent);

/// `f` on the bus, sending its events to the main loop.
fn on_bus(f: &mut dyn FnMut(&mut Bus, Sink<'_>)) {
    BUS.lock(|b| f(&mut b.borrow_mut(), &mut send));
}

static CONFIG_DESCRIPTOR: ConstStaticCell<[u8; 256]> = ConstStaticCell::new([0; 256]);
static BOS_DESCRIPTOR: ConstStaticCell<[u8; 256]> = ConstStaticCell::new([0; 256]);
static MSOS_DESCRIPTOR: ConstStaticCell<[u8; 0]> = ConstStaticCell::new([0; 0]);
static CONTROL: ConstStaticCell<[u8; 64]> = ConstStaticCell::new([0; 64]);
static KEYBOARD_DESCRIPTOR: ConstStaticCell<[u8; MAX_KEYBOARD_DESCRIPTOR]> =
    ConstStaticCell::new([0; MAX_KEYBOARD_DESCRIPTOR]);
static KEYBOARD: StaticCell<hid::State<'static>> = StaticCell::new();
static CONSUMER: StaticCell<hid::State<'static>> = StaticCell::new();
static CDC: StaticCell<cdc_acm::State<'static>> = StaticCell::new();
static DEVICE_HANDLER: StaticCell<Host> = StaticCell::new();
static CONTROL_HANDLER: StaticCell<Host> = StaticCell::new();

/// Sends `e` to the main loop. A full channel means the loop has
/// stopped (no program runs), so nothing is waiting for it.
fn send(e: UsbEvent) {
    let _ = EVENTS.try_send(e);
}

/// The host's requests and the bus's state, as events.
struct Host;

impl Handler for Host {
    fn enabled(&mut self, enabled: bool) {
        on_bus(&mut |b, s| b.enabled(enabled, s));
    }

    fn reset(&mut self) {
        on_bus(&mut |b, s| b.reset(s));
    }

    fn configured(&mut self, configured: bool) {
        on_bus(&mut |b, s| b.configured(configured, s));
    }

    fn suspended(&mut self, suspended: bool) {
        on_bus(&mut |b, s| b.suspended(suspended, s));
    }
}

impl RequestHandler for Host {
    fn set_report(&mut self, id: ReportId, data: &[u8]) -> OutResponse {
        match (id, data.first()) {
            (ReportId::Out(0), Some(&leds)) => {
                send(UsbEvent::Leds(leds));
                OutResponse::Accepted
            }
            _ => OutResponse::Rejected,
        }
    }

    fn get_protocol(&self) -> HidProtocolMode {
        match protocol() {
            Protocol::Boot => HidProtocolMode::Boot,
            Protocol::Report => HidProtocolMode::Report,
        }
    }

    fn set_protocol(&mut self, mode: HidProtocolMode) -> OutResponse {
        let p = match mode {
            HidProtocolMode::Boot => Protocol::Boot,
            HidProtocolMode::Report => Protocol::Report,
        };
        on_bus(&mut |b, s| b.protocol(p, s));
        OutResponse::Accepted
    }
}

/// Starts USB on `usbd` for a program with the host setting `host`,
/// with its tasks on `spawner`.
pub fn start(spawner: Spawner, usbd: Peri<'static, peripherals::USBD>, host: HostSetting) {
    let driver = Driver::new(usbd, Irqs, HardwareVbusDetect::new(Irqs));
    let mut config = embassy_usb::Config::new(VID, PID);
    config.manufacturer = Some("Jobo");
    config.product = Some("Jobo keyboard");
    config.max_power = 100;
    config.supports_remote_wakeup = host.remote_wakeup;
    let mut builder = Builder::new(
        driver,
        config,
        CONFIG_DESCRIPTOR.take(),
        BOS_DESCRIPTOR.take(),
        MSOS_DESCRIPTOR.take(),
        CONTROL.take(),
    );
    builder.handler(DEVICE_HANDLER.init(Host));

    // The keyboard: its descriptor is the report protocol's format; in
    // the boot protocol the host reads the boot format whatever the
    // descriptor says.
    let descriptor = KEYBOARD_DESCRIPTOR.take();
    let format = KeyboardFormat::of(host.capacity, Protocol::Report);
    let len = jobo_usb::keyboard_descriptor(format, descriptor).unwrap_or(0);
    let keyboard = HidReaderWriter::<_, 1, MAX_KEYBOARD_REPORT>::new(
        &mut builder,
        KEYBOARD.init(hid::State::new()),
        hid::Config {
            report_descriptor: &descriptor[..len],
            request_handler: Some(CONTROL_HANDLER.init(Host)),
            poll_ms: 1,
            max_packet_size: 64,
            hid_subclass: HidSubclass::Boot,
            hid_boot_protocol: HidBootProtocol::Keyboard,
        },
    );
    let consumer = HidWriter::<_, 3>::new(
        &mut builder,
        CONSUMER.init(hid::State::new()),
        hid::Config {
            report_descriptor: jobo_usb::consumer_descriptor(),
            request_handler: None,
            poll_ms: 1,
            max_packet_size: 8,
            hid_subclass: HidSubclass::No,
            hid_boot_protocol: HidBootProtocol::None,
        },
    );
    let serial = CdcAcmClass::new(&mut builder, CDC.init(cdc_acm::State::new()), 64);
    let device = builder.build();
    let (leds, keyboard) = keyboard.split();
    spawner.spawn(run(device).expect("one USB task"));
    spawner.spawn(output_reports(leds).expect("one LED task"));
    spawner.spawn(input_reports(keyboard, consumer, host.capacity).expect("one report task"));
    spawner.spawn(diagnostics(serial).expect("one diagnostics task"));
}

/// Runs the device; while the bus is suspended, asks the host to resume
/// when the main loop says so (Rule 4.21).
#[embassy_executor::task]
async fn run(mut device: UsbDevice<'static, UsbDriver>) -> ! {
    loop {
        device.run_until_suspend().await;
        // A request from before the suspension is not one for it.
        WAKE.reset();
        if let Either::Second(()) = select(device.wait_resume(), WAKE.wait()).await {
            // Refused if the host has not enabled remote wakeup.
            let _ = device.remote_wakeup().await;
        }
    }
}

/// The host's LED output reports, from the keyboard's OUT endpoint.
#[embassy_executor::task]
async fn output_reports(reader: HidReader<'static, UsbDriver, 1>) -> ! {
    reader.run(false, &mut Host).await
}

/// Writes each report from the main loop, in the format of the protocol
/// the host chose.
#[embassy_executor::task]
async fn input_reports(
    mut keyboard: HidWriter<'static, UsbDriver, MAX_KEYBOARD_REPORT>,
    mut consumer: HidWriter<'static, UsbDriver, 3>,
    capacity: Option<u16>,
) -> ! {
    let mut buf = [0u8; MAX_KEYBOARD_REPORT];
    loop {
        let report = REPORTS.receive().await;
        // A suspended controller must not be written to. The report is
        // dropped: on resume, delivery sends the current reports again
        // (Rule 4.21).
        if !may_write() {
            continue;
        }
        WRITING.store(true, Ordering::Relaxed);
        match report {
            Report::Keyboard(r) => {
                let format = KeyboardFormat::of(capacity, protocol());
                if let Some(n) = jobo_usb::encode_keyboard(&r, format, &mut buf) {
                    // A report the bus could not take is lost with the
                    // connection; delivery sends the current ones again
                    // when the host comes back (Rule 4.21).
                    let _ = keyboard.write(&buf[..n]).await;
                }
            }
            Report::Consumer(r) => {
                if let Some(n) = jobo_usb::encode_consumer(&r, &mut buf) {
                    let _ = consumer.write(&buf[..n]).await;
                }
            }
        }
        WRITING.store(false, Ordering::Relaxed);
    }
}

/// Waits until every report handed to USB is on the bus, so that
/// `reset` or `bootloader` comes after them (Rule 6.9). A host that
/// stopped reading is waited for at most 100 ms: delivery gave the
/// action because the reports cannot go.
pub async fn flush() {
    for _ in 0..100 {
        if REPORTS.is_empty() && !WRITING.load(Ordering::Relaxed) {
            break;
        }
        Timer::after_millis(1).await;
    }
    // The last report sits in the endpoint until the host polls it,
    // within its polling interval of 1 ms.
    Timer::after_millis(2).await;
}

/// The diagnostics' text, cut short if it does not fit.
struct Line {
    bytes: [u8; 512],
    len: usize,
}

impl Line {
    fn new() -> Line {
        Line {
            bytes: [0; 512],
            len: 0,
        }
    }

    fn push(&mut self, s: &str) {
        for &b in s.as_bytes() {
            if self.len == self.bytes.len() {
                return;
            }
            self.bytes[self.len] = b;
            self.len += 1;
        }
    }
}

/// Writes the diagnostics every second while the host holds the port
/// open (DTR set).
#[embassy_executor::task]
async fn diagnostics(mut serial: CdcAcmClass<'static, UsbDriver>) -> ! {
    loop {
        serial.wait_connection().await;
        while serial.dtr() {
            // Nothing is written to a sleeping bus; the port stays open.
            if !may_write() {
                Timer::after_secs(1).await;
                continue;
            }
            let mut line = Line::new();
            crate::diag::report(&mut |s| line.push(s));
            if write(&mut serial, &line.bytes[..line.len]).await.is_err() {
                break;
            }
            Timer::after_secs(1).await;
        }
        Timer::after_millis(100).await;
    }
}

/// Writes `bytes` in packets, ending with a short one so the host takes
/// the transfer as finished.
async fn write(
    serial: &mut CdcAcmClass<'static, UsbDriver>,
    bytes: &[u8],
) -> Result<(), embassy_usb::driver::EndpointError> {
    let size = usize::from(serial.max_packet_size()).max(1);
    for chunk in bytes.chunks(size) {
        serial.write_packet(chunk).await?;
    }
    if bytes.len().is_multiple_of(size) {
        serial.write_packet(&[]).await?;
    }
    Ok(())
}
