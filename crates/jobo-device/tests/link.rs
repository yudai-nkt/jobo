//! USB events into the engine's main loop, in the caller order (plan 6b,
//! Task 6). Each runs the owner's Nape, whose `CapsInd` is bound to
//! `host.caps_lock`.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::{Owned, nape, need_of};
use jobo_bytecode::Bytecode;
use jobo_delivery::{Protocol, Report};
use jobo_device::{Bus, Keyboard, UsbEvent, deliver};

/// Caps Lock in the LED output report.
const CAPS: u8 = 0b10;

fn lit(kb: &mut Keyboard<'_>, now: u64) -> Vec<(u16, bool)> {
    let mut lit = Vec::new();
    kb.step(now, &mut |i, on| lit.push((i, on)));
    lit
}

#[test]
fn leds_light_the_bound_indicator() {
    let bytes = nape();
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    let mut leds = 0;
    kb.scan(1_000, &mut |_| false);
    assert!(deliver(&mut kb, 1_000, UsbEvent::Configured, &mut leds));
    assert!(deliver(&mut kb, 1_000, UsbEvent::Leds(CAPS), &mut leds));
    assert_eq!(leds, CAPS);
    let mut all = lit(&mut kb, 1_000);
    kb.scan(2_000, &mut |_| false);
    all.extend(lit(&mut kb, 2_000));
    assert_eq!(all, [(0, true)]);
}

#[test]
fn leds_before_configured_are_host_events() {
    let bytes = nape();
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    let mut leds = 0;
    kb.scan(1_000, &mut |_| false);
    assert!(deliver(&mut kb, 1_000, UsbEvent::Leds(CAPS), &mut leds));
    let mut all = lit(&mut kb, 1_000);
    kb.scan(2_000, &mut |_| false);
    all.extend(lit(&mut kb, 2_000));
    assert_eq!(all, [(0, true)]);
}

#[test]
fn a_repeated_led_byte_is_no_event() {
    let bytes = nape();
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    let mut leds = 0;
    let mut all = Vec::new();
    for t in [1_000, 2_000, 3_000] {
        kb.scan(t, &mut |_| false);
        assert!(deliver(&mut kb, t, UsbEvent::Leds(CAPS), &mut leds));
        all.extend(lit(&mut kb, t));
    }
    assert_eq!(all, [(0, true)]);
}

#[test]
fn no_report_while_suspended() {
    let bytes = nape();
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    let mut leds = 0;
    kb.scan(0, &mut |_| false);
    assert!(deliver(&mut kb, 0, UsbEvent::Configured, &mut leds));
    kb.step(0, &mut |_, _| {});
    while kb.poll(0).is_some() {}
    kb.scan(1_000, &mut |_| false);
    assert!(deliver(&mut kb, 1_000, UsbEvent::Suspended, &mut leds));
    // K0 (`A`) is pressed while the host sleeps.
    let mut t = 2_000;
    while t <= 20_000 {
        kb.scan(t, &mut |k| k == 0);
        kb.step(t, &mut |_, _| {});
        t += 1_000;
    }
    assert_eq!(kb.poll(t), None);
    kb.scan(t, &mut |k| k == 0);
    assert!(deliver(&mut kb, t, UsbEvent::Resumed, &mut leds));
    kb.step(t, &mut |_, _| {});
    let mut got = Vec::new();
    while let Some(r) = kb.poll(t) {
        got.push(r);
    }
    assert!(
        got.iter()
            .any(|r| matches!(r, Report::Keyboard(k) if k.keys != [0; 4])),
        "{got:?}"
    );
}

#[test]
fn a_full_scan_hands_the_event_back() {
    let bytes = nape();
    let mut owned = Owned::new(&need_of(&bytes));
    let mut kb = Keyboard::new(Bytecode::new(&bytes).unwrap(), owned.pools(), 0).unwrap();
    let mut leds = 0;
    // Every LED at once: five host events, and a scan takes four.
    kb.scan(1_000, &mut |_| false);
    assert!(!deliver(
        &mut kb,
        1_000,
        UsbEvent::Leds(0b1_1111),
        &mut leds
    ));
    assert_eq!(leds, 0b0_1111, "the four taken are remembered");
    kb.scan(2_000, &mut |_| false);
    assert!(deliver(&mut kb, 2_000, UsbEvent::Leds(0b1_1111), &mut leds));
    assert_eq!(leds, 0b1_1111);
}

/// Where the bus sends its events.
type Sink<'a> = &'a mut dyn FnMut(UsbEvent);

/// The events `f` makes `bus` send.
fn sent(bus: &mut Bus, f: &mut dyn FnMut(&mut Bus, Sink<'_>)) -> Vec<UsbEvent> {
    let mut out = Vec::new();
    f(bus, &mut |e| out.push(e));
    out
}

#[test]
fn nothing_is_written_while_suspended() {
    let mut bus = Bus::new();
    assert!(bus.may_write());
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.suspended(true, s)),
        [UsbEvent::Suspended]
    );
    assert!(!bus.may_write());
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.suspended(false, s)),
        [UsbEvent::Resumed]
    );
    assert!(bus.may_write());
}

#[test]
fn a_reset_while_suspended_resumes_first() {
    let mut bus = Bus::new();
    sent(&mut bus, &mut |b, s| b.suspended(true, s));
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.reset(s)),
        [UsbEvent::Resumed, UsbEvent::Deconfigured]
    );
    assert!(bus.may_write());
}

#[test]
fn unplugging_while_suspended_resumes_first() {
    let mut bus = Bus::new();
    sent(&mut bus, &mut |b, s| b.suspended(true, s));
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.enabled(false, s)),
        [UsbEvent::Resumed, UsbEvent::Deconfigured]
    );
}

#[test]
fn a_reset_returns_to_the_report_protocol() {
    let mut bus = Bus::new();
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.protocol(Protocol::Boot, s)),
        [UsbEvent::Protocol(Protocol::Boot)]
    );
    assert_eq!(bus.current_protocol(), Protocol::Boot);
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.reset(s)),
        [UsbEvent::Deconfigured, UsbEvent::Protocol(Protocol::Report)]
    );
    assert_eq!(bus.current_protocol(), Protocol::Report);
}

#[test]
fn configuring_is_an_event() {
    let mut bus = Bus::new();
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.configured(true, s)),
        [UsbEvent::Configured]
    );
    assert_eq!(
        sent(&mut bus, &mut |b, s| b.configured(false, s)),
        [UsbEvent::Deconfigured]
    );
}
