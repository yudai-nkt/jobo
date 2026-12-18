//! USB: everything the engine says to the host goes through here, so
//! that another driver can replace the nRF one (#117).
//!
//! For now the diagnostics interface alone: a CDC-ACM serial port that
//! writes the engine's status every second while the host holds it open
//! (plan 6b, owner's decision 2).

use embassy_executor::Spawner;
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_nrf::{Peri, bind_interrupts, peripherals, usb};
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::{self, CdcAcmClass};
use embassy_usb::{Builder, UsbDevice};
use static_cell::{ConstStaticCell, StaticCell};

bind_interrupts!(struct Irqs {
    USBD => usb::InterruptHandler<peripherals::USBD>;
    CLOCK_POWER => usb::vbus_detect::InterruptHandler;
});

type UsbDriver = Driver<'static, HardwareVbusDetect>;

/// pid.codes' test pair, for the MVP; a real PID before release is #119.
const VID: u16 = 0x1209;
const PID: u16 = 0x0001;

static CONFIG_DESCRIPTOR: ConstStaticCell<[u8; 256]> = ConstStaticCell::new([0; 256]);
static BOS_DESCRIPTOR: ConstStaticCell<[u8; 256]> = ConstStaticCell::new([0; 256]);
static MSOS_DESCRIPTOR: ConstStaticCell<[u8; 0]> = ConstStaticCell::new([0; 0]);
static CONTROL: ConstStaticCell<[u8; 64]> = ConstStaticCell::new([0; 64]);
static CDC: StaticCell<cdc_acm::State<'static>> = StaticCell::new();

/// Starts USB on `usbd`, with its tasks on `spawner`.
pub fn start(spawner: Spawner, usbd: Peri<'static, peripherals::USBD>) {
    let driver = Driver::new(usbd, Irqs, HardwareVbusDetect::new(Irqs));
    let mut config = embassy_usb::Config::new(VID, PID);
    config.manufacturer = Some("Jobo");
    config.product = Some("Jobo keyboard");
    config.max_power = 100;
    let mut builder = Builder::new(
        driver,
        config,
        CONFIG_DESCRIPTOR.take(),
        BOS_DESCRIPTOR.take(),
        MSOS_DESCRIPTOR.take(),
        CONTROL.take(),
    );
    let serial = CdcAcmClass::new(&mut builder, CDC.init(cdc_acm::State::new()), 64);
    let device = builder.build();
    spawner.spawn(run(device).expect("one USB task"));
    spawner.spawn(diagnostics(serial).expect("one diagnostics task"));
}

#[embassy_executor::task]
async fn run(mut device: UsbDevice<'static, UsbDriver>) -> ! {
    device.run().await
}

/// One line of text, cut short if it does not fit.
struct Line {
    bytes: [u8; 192],
    len: usize,
}

impl Line {
    fn new() -> Line {
        Line {
            bytes: [0; 192],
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

/// Writes the status every second while the host holds the port open
/// (DTR set).
#[embassy_executor::task]
async fn diagnostics(mut serial: CdcAcmClass<'static, UsbDriver>) -> ! {
    loop {
        serial.wait_connection().await;
        while serial.dtr() {
            let mut line = Line::new();
            jobo_device::describe(&crate::status(), &mut |s| line.push(s));
            line.push("\r\n");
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
