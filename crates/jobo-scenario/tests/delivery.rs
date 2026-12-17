//! Chapter 4's delivery vectors: the runtime, then delivery sized by the
//! program's burst, then a host that reads one report per millisecond
//! (plan 5b, Task 4). Where the host is connected from the start, it
//! connects at 0 and the vector's time 0 is `T0`, so that the
//! connection's own reports are delivered first.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::compile;
use common::host::{Event, MS, delivered};
use jobo_delivery::{Protocol, Report};
use jobo_runtime::{ConsumerReport, Dir, Encoder, Input, Key, KeyboardReport, Time};

const T0: Time = 20 * MS;

fn at(ms: u64) -> Time {
    T0 + ms * MS
}

/// Host keys by Rule 7.3's index: `A` is 0.
const A: u8 = 0;
const LSHIFT: u8 = 1 << 1;
const VOLUME_UP: u16 = 0;

fn kb(mods: u8, keys: &[u8]) -> Report {
    let mut r = KeyboardReport {
        mods,
        ..KeyboardReport::default()
    };
    for &k in keys {
        r.keys[k as usize / 64] |= 1 << (k % 64);
    }
    Report::Keyboard(r)
}

fn cc(controls: &[u16]) -> Report {
    Report::Consumer(ConsumerReport(controls.iter().fold(0, |r, &c| r | 1 << c)))
}

/// A keyboard of keys `K0`… in `keys`, encoder `E0`, `host`, then `rest`.
fn source(keys: usize, host: &str, rest: &str) -> String {
    let pins: String = (0..keys + 2).map(|i| format!("D{i} = P{i}; ")).collect();
    let wired: String = (0..keys)
        .map(|i| format!("K{i} = direct(D{i}, active: Low); "))
        .collect();
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ {pins}}}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ {wired}}};\n\
           encoder E0 = encoder(a: D{keys}, b: D{}, resolution: 1);\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
           host: {host};\n\
         }}\n\
         behavior nothing() {{ }}\n\
         {rest}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n",
        keys + 1
    )
}

fn press(k: u16) -> Event {
    Event::Input(Input::Press(Key(k)))
}

fn release(k: u16) -> Event {
    Event::Input(Input::Release(Key(k)))
}

/// What the host gets from `T0` on.
fn from_t0(got: Vec<(Time, Report)>) -> Vec<(Time, Report)> {
    got.into_iter().filter(|(t, _)| *t >= T0).collect()
}

#[test]
fn tv_4_27_a_tap_with_a_minimum_interval() {
    let src = source(
        1,
        "usb()",
        "keymap keys { E0.cw => VolumeUp; _ => nothing(); }",
    );
    let got = delivered(
        &compile(&src),
        &[(at(0), Event::Input(Input::Step(Encoder(0), Dir::Cw)))],
        true,
        10 * MS,
        at(50),
    );
    assert_eq!(from_t0(got), [(at(0), cc(&[VOLUME_UP])), (at(10), cc(&[]))]);
}

#[test]
fn tv_4_28_unplugged_then_plugged_in() {
    let src = source(
        2,
        "usb()",
        "keymap keys { K0 => A; K1 => LShift; _ => nothing(); }",
    );
    let got = delivered(
        &compile(&src),
        &[
            (at(0), press(0)),
            (at(50), release(0)),
            (at(60), press(1)),
            (at(100), Event::Connect),
            (at(150), release(1)),
        ],
        false,
        0,
        at(200),
    );
    assert_eq!(
        got,
        [
            (at(100), kb(LSHIFT, &[])),
            (at(101), cc(&[])),
            (at(150), kb(0, &[])),
        ]
    );
}

/// `K0`…`K6` output `A`…`G`.
fn seven() -> String {
    source(
        7,
        "usb()",
        "keymap keys { K0 => A; K1 => B; K2 => C; K3 => D; K4 => E; K5 => F; K6 => G; _ => nothing(); }",
    )
}

fn keys(ks: &[u8]) -> Vec<u8> {
    ks.iter().map(|k| A + k).collect()
}

#[test]
fn tv_4_29_report_capacity() {
    let mut events = vec![(0, Event::Protocol(Protocol::Boot))];
    for k in 0..6 {
        events.push((at(10 * k as u64), press(k)));
    }
    events.extend([
        (at(60), press(6)),
        (at(70), release(6)),
        (at(80), press(6)),
        (at(90), release(2)),
    ]);
    let got = from_t0(delivered(&compile(&seven()), &events, true, 0, at(150)));
    let mut want: Vec<(Time, Report)> = (0..6)
        .map(|k| {
            (
                at(10 * k as u64),
                kb(0, &keys(&(0..=k).collect::<Vec<u8>>())),
            )
        })
        .collect();
    // The tap of G at 60–70 never reaches the host; the G held from 80
    // joins at 90.
    want.push((at(90), kb(0, &keys(&[0, 1, 3, 4, 5, 6]))));
    assert_eq!(got, want);
}

#[test]
fn tv_4_30_overflow_leaves_no_key_held() {
    let src = source(
        1,
        "usb()",
        "behavior spam() { loop { tap A; match await { release(self) => return; after(500us) => (); }; }; }\n\
         keymap keys { K0 => spam(); _ => nothing(); }",
    );
    let got = from_t0(delivered(
        &compile(&src),
        &[(at(0), press(0)), (at(400) + 200, release(0))],
        true,
        0,
        // Long enough for the queue to drain after the release.
        at(3000),
    ));
    let keyboard: Vec<&Report> = got
        .iter()
        .map(|(_, r)| r)
        .filter(|r| matches!(r, Report::Keyboard(_)))
        .collect();
    // Held 400 ms, longer than the vector's 40 so that the backlog the
    // burst sizes fills: 1600 changes committed, fewer delivered.
    assert!(keyboard.len() < 1600, "{}", keyboard.len());
    assert!(got.iter().any(|(_, r)| *r == cc(&[])), "a restart");
    assert_eq!(keyboard.last(), Some(&&kb(0, &[])));
}

#[test]
fn tv_4_41_resuming_delivers_the_current_reports() {
    let src = source(1, "usb()", "keymap keys { K0 => LShift; _ => nothing(); }");
    let got = delivered(
        &compile(&src),
        &[
            (at(0), press(0)),
            (at(10), Event::Suspend),
            (at(20), release(0)),
            (at(50), Event::Resume),
        ],
        true,
        0,
        at(100),
    );
    assert_eq!(
        from_t0(got),
        [
            (at(0), kb(LSHIFT, &[])),
            (at(50), kb(0, &[])),
            (at(51), cc(&[])),
        ]
    );
}

#[test]
fn tv_4_43_the_host_switches_protocol() {
    let mut events = vec![(at(0), Event::Protocol(Protocol::Boot))];
    for k in 0..7 {
        events.push((at(10 * (k as u64 + 1)), press(k)));
    }
    events.push((at(80), Event::Protocol(Protocol::Report)));
    let got = from_t0(delivered(&compile(&seven()), &events, true, 0, at(150)));
    let mut want = vec![(at(0), kb(0, &[])), (at(1), cc(&[]))];
    for k in 0..6u8 {
        want.push((
            at(10 * (k as u64 + 1)),
            kb(0, &keys(&(0..=k).collect::<Vec<u8>>())),
        ));
    }
    want.extend([
        (at(80), kb(0, &keys(&[0, 1, 2, 3, 4, 5, 6]))),
        (at(81), cc(&[])),
    ]);
    assert_eq!(got, want);
}

#[test]
fn tv_4_44_a_burst_is_delivered_whole() {
    let src = source(
        1,
        "usb()",
        "behavior word() { tap H; tap E; tap L; tap L; tap O; }\n\
         keymap keys { K0 => word(); _ => nothing(); }",
    );
    let got = from_t0(delivered(
        &compile(&src),
        &[(at(0), press(0)), (at(20), release(0))],
        true,
        0,
        at(50),
    ));
    // H, E, L, L, O.
    let word = [7u8, 4, 11, 11, 14];
    let want: Vec<(Time, Report)> = word
        .iter()
        .flat_map(|&k| [kb(0, &[k]), kb(0, &[])])
        .enumerate()
        .map(|(i, r)| (at(i as u64), r))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn a_protocol_chosen_at_the_connection_holds() {
    // A host that sets the boot protocol at the moment it connects.
    let mut events = vec![
        (at(0), Event::Connect),
        (at(0), Event::Protocol(Protocol::Boot)),
    ];
    for k in 0..7 {
        events.push((at(10 * (k as u64 + 1)), press(k)));
    }
    let got = delivered(&compile(&seven()), &events, false, 0, at(100));
    assert_eq!(
        got.last(),
        Some(&(at(60), kb(0, &keys(&[0, 1, 2, 3, 4, 5]))))
    );
}
