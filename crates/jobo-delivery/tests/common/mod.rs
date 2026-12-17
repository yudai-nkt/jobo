//! Reports and a delivery to test with.
#![allow(dead_code)]

use jobo_delivery::{Delivery, Report, Settings};
use jobo_runtime::{ConsumerReport, KeyboardReport, Output, Time};

pub const MS: Time = 1000;
pub const A: u8 = 4;
pub const B: u8 = 5;
pub const C: u8 = 6;
pub const D: u8 = 7;
pub const LCTRL: u8 = 1 << 0;
pub const LSHIFT: u8 = 1 << 1;

pub fn kb_report(mods: u8, keys: &[u8]) -> KeyboardReport {
    let mut r = KeyboardReport {
        mods,
        ..KeyboardReport::default()
    };
    for &k in keys {
        r.keys[k as usize / 64] |= 1 << (k % 64);
    }
    r
}

/// A keyboard report as committed, and as delivered.
pub fn kb(mods: u8, keys: &[u8]) -> Output {
    Output::Keyboard(kb_report(mods, keys))
}

pub fn kb_out(mods: u8, keys: &[u8]) -> Report {
    Report::Keyboard(kb_report(mods, keys))
}

pub fn cc(controls: &[u16]) -> Output {
    Output::Consumer(ConsumerReport(controls.iter().fold(0, |r, &c| r | 1 << c)))
}

pub fn cc_out(controls: &[u16]) -> Report {
    Report::Consumer(ConsumerReport(controls.iter().fold(0, |r, &c| r | 1 << c)))
}

pub fn settings(capacity: Option<u16>) -> Settings {
    Settings {
        capacity,
        remote_wakeup: false,
        min_interval: 0,
    }
}

/// A delivery over `queue`, connected at 0 with its connection's reports
/// already taken.
pub fn connected<'s>(s: Settings, queue: &'s mut [(Time, Report)]) -> Delivery<'s> {
    let mut d = Delivery::new(s, queue);
    d.connect(0);
    d.settle(0);
    while d.poll(0).is_some() {}
    d
}

/// Everything `d` delivers by `now`.
pub fn drain(d: &mut Delivery<'_>, now: Time) -> Vec<Report> {
    let mut out = Vec::new();
    while let Some(r) = d.poll(now) {
        out.push(r);
    }
    out
}
