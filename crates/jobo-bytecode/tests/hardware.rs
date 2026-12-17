//! The Hardware section: what the input boundary reads (plan 4, Task 1).

use jobo_bytecode::{
    Bytecode, Debounce, EncoderSetting, HEADER, HostSetting, KeySetting, MAGIC, Mode, SECTIONS,
    Section, Timing, VERSION, seal,
};

/// The Hardware section of two keys and one encoder.
fn hardware() -> Vec<u32> {
    vec![
        1000, 0, // scan period
        6000, 0, // latency
        2, // keys
        0, 5000, 0, 0, 5000, 0, // K0: eager 5 ms, eager 5 ms
        1, 5000, 0, 0, 3000, 0, // K1: deferred 5 ms, eager 3 ms
        1, // encoders
        2, 1, // E0: resolution 2, reversed
        1, 6, // the host: remote wakeup, capacity 6
        0, 2, 0, // K0: direct on pin 2, active low
        1, 0, 0, // K1: another scan method
        3, 4, // E0: pins 3 and 4
    ]
}

/// A bytecode with Info (two keys, one encoder) and `hw`; the other
/// sections empty.
fn words(hw: &[u32]) -> Vec<u32> {
    let table = HEADER + 2 * SECTIONS;
    let info = [2, 1, 0, 0, 16, 4, 0, 0, 1, 8, 4, 0, 0];
    let mut w = vec![MAGIC, VERSION, 0, 0, 0, 0, SECTIONS, 0];
    let after_info = table + info.len() as u32;
    for s in 0..SECTIONS {
        if s == Section::Info as u32 {
            w.extend([table, info.len() as u32]);
        } else if s == Section::Hardware as u32 {
            w.extend([after_info, hw.len() as u32]);
        } else {
            w.extend([after_info + hw.len() as u32, 0]);
        }
    }
    w.extend(info);
    w.extend(hw);
    seal(&mut w);
    w
}

fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn eager(duration: u64) -> Debounce {
    Debounce {
        mode: Mode::Eager,
        duration,
    }
}

#[test]
fn the_hardware_section_is_read() {
    let b = bytes(&words(&hardware()));
    let code = Bytecode::new(&b).unwrap();
    assert_eq!(
        code.timing(),
        Some(Timing {
            scan_period: 1000,
            latency: 6000
        })
    );
    assert_eq!(
        code.key_setting(0),
        Some(KeySetting {
            press: eager(5000),
            release: eager(5000)
        })
    );
    assert_eq!(
        code.key_setting(1),
        Some(KeySetting {
            press: Debounce {
                mode: Mode::Deferred,
                duration: 5000
            },
            release: eager(3000)
        })
    );
    assert_eq!(code.key_setting(2), None);
    assert_eq!(
        code.encoder_setting(0),
        Some(EncoderSetting {
            resolution: 2,
            reversed: true
        })
    );
    assert_eq!(code.encoder_setting(1), None);
}

#[test]
fn a_long_duration_takes_two_words() {
    let mut hw = hardware();
    hw[2] = 5;
    hw[3] = 1; // latency (1 << 32) + 5
    let b = bytes(&words(&hw));
    let code = Bytecode::new(&b).unwrap();
    assert_eq!(code.timing().unwrap().latency, (1 << 32) + 5);
}

#[test]
fn a_bad_hardware_section_is_refused() {
    let read = |hw: &[u32]| {
        let b = bytes(&words(hw));
        let code = Bytecode::new(&b).unwrap();
        (
            code.timing(),
            code.key_setting(0),
            code.key_setting(1),
            code.encoder_setting(0),
        )
    };
    // A press mode of 2.
    let mut hw = hardware();
    hw[5] = 2;
    assert_eq!(read(&hw).1, None);
    // A resolution of 3.
    let mut hw = hardware();
    hw[18] = 3;
    assert_eq!(read(&hw).3, None);
    // A reversal word of 2.
    let mut hw = hardware();
    hw[19] = 2;
    assert_eq!(read(&hw).3, None);
    // One key more than Info has: nothing is read.
    let mut hw = hardware();
    hw[4] = 3;
    let r = read(&hw);
    assert_eq!((r.0, r.1, r.2, r.3), (None, None, None, None));
    // A scan period of 0.
    let mut hw = hardware();
    hw[0] = 0;
    assert_eq!(read(&hw).0, None);
    // A section cut short.
    let hw = hardware();
    let r = read(&hw[..hw.len() - 1]);
    assert_eq!((r.0, r.3), (None, None));
}

#[test]
fn the_host_connection_is_read() {
    let read = |remote: u32, capacity: u32| {
        let mut hw = hardware();
        // The host's two words come before the wiring's eight.
        let n = hw.len() - 8;
        hw[n - 2] = remote;
        hw[n - 1] = capacity;
        let b = bytes(&words(&hw));
        Bytecode::new(&b).unwrap().host()
    };
    assert_eq!(
        read(1, 6),
        Some(HostSetting {
            remote_wakeup: true,
            capacity: Some(6)
        })
    );
    assert_eq!(read(0, 0), Some(HostSetting::default()));
    assert_eq!(read(2, 0), None);
    assert_eq!(read(0, 1 << 16), None);
    // Without the host's words, nothing reads.
    let hw = hardware();
    let b = bytes(&words(&hw[..hw.len() - 10]));
    let code = Bytecode::new(&b).unwrap();
    assert_eq!((code.host(), code.timing()), (None, None));
}

#[test]
fn the_wiring_is_read() {
    use jobo_bytecode::{EncoderPins, KeyWiring};
    let b = bytes(&words(&hardware()));
    let code = Bytecode::new(&b).unwrap();
    assert_eq!(
        code.key_wiring(0),
        Some(KeyWiring::Direct {
            pin: 2,
            active_high: false
        })
    );
    assert_eq!(code.key_wiring(1), Some(KeyWiring::Other));
    assert_eq!(code.encoder_pins(0), Some(EncoderPins { a: 3, b: 4 }));
    assert_eq!(code.indicator_pin(0), None);
    // A kind or a level out of range reads as nothing.
    let mut hw = hardware();
    let at = hw.len() - 8;
    hw[at] = 2;
    let b = bytes(&words(&hw));
    assert_eq!(Bytecode::new(&b).unwrap().key_wiring(0), None);
    let mut hw = hardware();
    let at = hw.len() - 6;
    hw[at] = 2;
    let b = bytes(&words(&hw));
    assert_eq!(Bytecode::new(&b).unwrap().key_wiring(0), None);
}
