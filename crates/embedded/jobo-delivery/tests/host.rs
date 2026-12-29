//! The host's state: connecting, suspending, the protocol, overflow,
//! remote wakeup, and `bootloader` and `reset` (Rules 4.21–4.23, 6.9;
//! plan 5b, Task 3).

#![allow(clippy::disallowed_macros)]

mod common;
use common::*;
use jobo_delivery::{Action, Delivery, Protocol, Report, Settings};
use jobo_runtime::{Output, Time};

fn queue(n: usize) -> Vec<(Time, Report)> {
    vec![(0, Report::default()); n]
}

const E: u8 = 8;
const F: u8 = 9;
const G: u8 = 10;

#[test]
fn connecting_delivers_the_current_reports_once() {
    let mut q = queue(16);
    let mut d = Delivery::new(settings(None), &mut q);
    d.commit(0, kb(0, &[A]));
    d.connect(10 * MS);
    d.commit(10 * MS, kb(0, &[A, B]));
    d.settle(10 * MS);
    assert_eq!(drain(&mut d, 10 * MS), [kb_out(0, &[A, B]), cc_out(&[])]);
    d.settle(11 * MS);
    assert_eq!(drain(&mut d, 11 * MS), []);
}

#[test]
fn suspension_delivers_nothing_and_resume_restarts() {
    // TV 4.41's shape.
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.commit(0, kb(LSHIFT, &[]));
    d.settle(0);
    assert_eq!(drain(&mut d, 0), [kb_out(LSHIFT, &[])]);
    d.suspend(10 * MS);
    d.settle(10 * MS);
    d.commit(20 * MS, kb(0, &[]));
    d.settle(20 * MS);
    assert_eq!(drain(&mut d, 20 * MS), []);
    d.resume(50 * MS);
    d.settle(50 * MS);
    assert_eq!(drain(&mut d, 50 * MS), [kb_out(0, &[]), cc_out(&[])]);
}

#[test]
fn reports_not_sent_when_the_host_suspends_are_never_sent() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.commit(5 * MS, kb(0, &[A]));
    d.settle(5 * MS);
    d.suspend(5 * MS);
    d.resume(6 * MS);
    d.settle(6 * MS);
    assert_eq!(drain(&mut d, 6 * MS), [kb_out(0, &[A]), cc_out(&[])]);
}

#[test]
fn commits_at_the_resume_are_delivered_once() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.suspend(10 * MS);
    d.resume(50 * MS);
    for r in [kb(0, &[A]), kb(0, &[]), kb(0, &[B])] {
        d.commit(50 * MS, r);
    }
    d.settle(50 * MS);
    assert_eq!(drain(&mut d, 50 * MS), [kb_out(0, &[B]), cc_out(&[])]);
}

#[test]
fn remote_wakeup_asks_and_delivers_nothing() {
    let wakes = |remote_wakeup: bool| {
        let mut q = queue(16);
        let s = Settings {
            remote_wakeup,
            ..settings(None)
        };
        let mut d = connected(s, &mut q);
        d.suspend(10 * MS);
        d.commit(20 * MS, kb(0, &[A]));
        d.settle(20 * MS);
        let first = d.wake();
        let again = d.wake();
        (first, again, drain(&mut d, 20 * MS))
    };
    assert_eq!(wakes(true), (true, false, vec![]));
    assert_eq!(wakes(false), (false, false, vec![]));
    // Not connected: nothing to wake.
    let mut q = queue(16);
    let s = Settings {
        remote_wakeup: true,
        ..settings(None)
    };
    let mut d = Delivery::new(s, &mut q);
    d.suspend(0);
    d.commit(MS, kb(0, &[A]));
    assert!(!d.wake());
}

/// Presses A…G at 10, 20, … 70 ms, each settled and drained.
fn seven(d: &mut Delivery<'_>) -> Vec<Report> {
    let mut held = Vec::new();
    let mut out = Vec::new();
    for (i, k) in [A, B, C, D, E, F, G].into_iter().enumerate() {
        let t = 10 * MS * (i as Time + 1);
        held.push(k);
        d.commit(t, kb(0, &held));
        d.settle(t);
        out.extend(drain(d, t));
    }
    out
}

#[test]
fn a_protocol_change_restarts_under_the_new_capacity() {
    // TV 4.43's shape.
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.protocol(0, Protocol::Boot);
    d.settle(0);
    assert_eq!(drain(&mut d, 0), [kb_out(0, &[]), cc_out(&[])]);
    let got = seven(&mut d);
    // `G` waits: six host keys.
    assert_eq!(got.len(), 6);
    assert_eq!(got[5], kb_out(0, &[A, B, C, D, E, F]));
    d.protocol(80 * MS, Protocol::Report);
    d.settle(80 * MS);
    assert_eq!(
        drain(&mut d, 80 * MS),
        [kb_out(0, &[A, B, C, D, E, F, G]), cc_out(&[])]
    );
}

#[test]
fn the_same_protocol_again_changes_nothing() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.protocol(0, Protocol::Report);
    d.settle(0);
    assert_eq!(drain(&mut d, 0), []);
}

#[test]
fn a_protocol_change_while_suspended_applies_on_resume() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    seven(&mut d);
    d.suspend(100 * MS);
    d.protocol(110 * MS, Protocol::Boot);
    d.settle(110 * MS);
    assert_eq!(drain(&mut d, 110 * MS), []);
    d.resume(120 * MS);
    d.settle(120 * MS);
    assert_eq!(
        drain(&mut d, 120 * MS),
        [kb_out(0, &[A, B, C, D, E, F]), cc_out(&[])]
    );
}

#[test]
fn connecting_starts_in_the_report_protocol() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.protocol(0, Protocol::Boot);
    d.settle(0);
    drain(&mut d, 0);
    d.disconnect(5 * MS);
    let held = [A, B, C, D, E, F, G];
    d.commit(6 * MS, kb(0, &held));
    d.connect(7 * MS);
    d.settle(7 * MS);
    assert_eq!(drain(&mut d, 7 * MS), [kb_out(0, &held), cc_out(&[])]);
}

#[test]
fn an_overflow_discards_the_queue_and_restarts() {
    let mut q = queue(2);
    let mut d = connected(settings(None), &mut q);
    for r in [kb(0, &[A]), kb(0, &[]), kb(0, &[B])] {
        d.commit(10 * MS, r);
    }
    d.settle(10 * MS);
    assert_eq!(drain(&mut d, 10 * MS), [kb_out(0, &[B]), cc_out(&[])]);
}

#[test]
fn an_overflow_delivers_the_end_of_its_timestamp() {
    let mut q = queue(2);
    let mut d = connected(settings(None), &mut q);
    for r in [kb(0, &[A]), kb(0, &[]), kb(0, &[B]), kb(0, &[B, C])] {
        d.commit(10 * MS, r);
    }
    d.settle(10 * MS);
    assert_eq!(drain(&mut d, 10 * MS), [kb_out(0, &[B, C]), cc_out(&[])]);
}

#[test]
fn an_action_waits_for_the_reports_before_it() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.commit(10 * MS, kb(0, &[A]));
    d.commit(10 * MS, kb(0, &[]));
    d.commit(10 * MS, Output::Bootloader);
    d.settle(10 * MS);
    assert_eq!(d.action(), None);
    assert_eq!(d.poll(10 * MS), Some(kb_out(0, &[A])));
    assert_eq!(d.action(), None);
    assert_eq!(d.poll(10 * MS), Some(kb_out(0, &[])));
    assert_eq!(d.action(), Some(Action::Bootloader));
}

#[test]
fn an_action_after_a_restart_waits_for_its_reports() {
    let mut q = queue(16);
    let mut d = Delivery::new(settings(None), &mut q);
    d.connect(0);
    d.commit(0, kb(0, &[A]));
    d.commit(0, Output::Reset);
    d.settle(0);
    assert_eq!(d.action(), None);
    assert_eq!(drain(&mut d, 0), [kb_out(0, &[A]), cc_out(&[])]);
    assert_eq!(d.action(), Some(Action::Reset));
}

#[test]
fn an_action_takes_effect_when_nothing_can_be_delivered() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.commit(10 * MS, kb(0, &[A]));
    d.commit(10 * MS, Output::Reset);
    d.settle(10 * MS);
    assert_eq!(d.action(), None);
    d.disconnect(20 * MS);
    assert_eq!(d.action(), Some(Action::Reset));
    // Never connected.
    let mut q = queue(16);
    let mut d = Delivery::new(settings(None), &mut q);
    d.commit(0, kb(0, &[A]));
    d.commit(0, Output::Bootloader);
    assert_eq!(d.action(), Some(Action::Bootloader));
}

#[test]
fn indicators_are_ignored() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.commit(MS, Output::Indicator { index: 0, on: true });
    d.settle(MS);
    assert_eq!(drain(&mut d, MS), []);
}

// ---- Final review's fixes ----

#[test]
fn nothing_is_polled_between_a_protocol_change_and_settle() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.commit(25 * MS, kb(0, &[A, B, C, D, E, F, G]));
    d.settle(25 * MS);
    d.protocol(26 * MS, Protocol::Boot);
    assert_eq!(d.poll(30 * MS), None);
    d.settle(26 * MS);
    assert_eq!(
        drain(&mut d, 30 * MS),
        [kb_out(0, &[A, B, C, D, E, F]), cc_out(&[])]
    );
}

#[test]
fn nothing_is_polled_between_connecting_again_and_settle() {
    let mut q = queue(16);
    let mut d = connected(settings(None), &mut q);
    d.commit(5 * MS, kb(0, &[A]));
    d.settle(5 * MS);
    d.connect(6 * MS);
    assert_eq!(d.poll(6 * MS), None);
}

#[test]
fn a_burst_after_a_restart_fits() {
    // A burst of 10 right after connecting, the restart's `cc{}` still
    // queued.
    let mut q = vec![(0, Report::default()); jobo_delivery::backlog_len(10)];
    let mut d = Delivery::new(settings(None), &mut q);
    d.connect(0);
    d.settle(0);
    assert_eq!(d.poll(0), Some(kb_out(0, &[])));
    for i in 0..5 {
        d.commit(MS, kb(0, &[A + i]));
        d.commit(MS, kb(0, &[]));
    }
    d.settle(MS);
    let got = drain(&mut d, MS);
    assert_eq!(got.len(), 11, "{got:?}");
    assert_eq!(got[0], cc_out(&[]));
}

#[test]
fn a_wakeup_request_ends_when_the_host_resumes() {
    let mut q = queue(16);
    let s = Settings {
        remote_wakeup: true,
        ..settings(None)
    };
    let mut d = connected(s, &mut q);
    d.suspend(10 * MS);
    d.commit(20 * MS, kb(0, &[A]));
    d.resume(30 * MS);
    d.settle(30 * MS);
    assert!(!d.wake());
}

#[test]
fn the_protocol_chosen_at_the_connection_holds() {
    // The caller's order: `connect` before the protocol events of its
    // timestamp, as USB sets the protocol after enumerating.
    let mut q = queue(16);
    let mut d = Delivery::new(settings(None), &mut q);
    d.connect(0);
    d.protocol(0, Protocol::Boot);
    d.commit(0, kb(0, &[A, B, C, D, E, F, G]));
    d.settle(0);
    assert_eq!(
        drain(&mut d, 0),
        [kb_out(0, &[A, B, C, D, E, F]), cc_out(&[])]
    );
}
