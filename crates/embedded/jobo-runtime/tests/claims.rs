//! Claims and the reports derived from them (Rules 3.13–3.16).

use jobo_runtime::{ActId, ClaimSlot, Claims, ConsumerReport, Item, KeyboardReport, Output, Time};

const A: u8 = 4;
const B: u8 = 5;
const LSHIFT: u8 = 1; // Rule 7.3's order: LCtrl, LShift, …
const MUTE: u16 = 2;

fn kb(mods: u8, keys: &[u8]) -> Output {
    let mut r = KeyboardReport {
        mods,
        ..KeyboardReport::default()
    };
    for &k in keys {
        r.keys[k as usize / 64] |= 1 << (k % 64);
    }
    Output::Keyboard(r)
}

fn cc(controls: &[u16]) -> Output {
    let mut r = ConsumerReport::default();
    for &c in controls {
        r.0 |= 1 << c;
    }
    Output::Consumer(r)
}

type Out<'a> = &'a mut dyn FnMut(Time, Output);

/// Runs `f` on fresh claims; gives what was output.
fn run(f: &mut dyn FnMut(&mut Claims, Out)) -> Vec<(Time, Output)> {
    let mut slots = [ClaimSlot::default(); 8];
    let mut claims = Claims::new(&mut slots);
    let mut got = Vec::new();
    f(&mut claims, &mut |t, o| got.push((t, o)));
    got
}

const X: ActId = ActId(0);
const Y: ActId = ActId(1);

#[test]
fn a_claim_and_its_end() {
    let got = run(&mut |c, out| {
        c.begin(X, Item::HostKey(A), 10, out);
        c.end(X, Item::HostKey(A), 20, out);
    });
    assert_eq!(got, [(10, kb(0, &[A])), (20, kb(0, &[]))]);
}

#[test]
fn claims_are_separate() {
    let got = run(&mut |c, out| {
        c.begin(X, Item::HostKey(A), 0, out);
        c.begin(Y, Item::HostKey(B), 0, out);
        c.begin(Y, Item::HostKey(A), 1, out);
        c.end(X, Item::HostKey(A), 2, out);
    });
    // Ending X's `A` leaves Y's: nothing changes at 2. Y's `A` while
    // `A` is reported goes through Rule 3.16 at 1.
    assert_eq!(
        got,
        [
            (0, kb(0, &[A])),
            (0, kb(0, &[A, B])),
            (1, kb(0, &[B])),
            (1, kb(0, &[A, B])),
        ]
    );
}

#[test]
fn modifiers_follow_the_most_recent_mention() {
    let shift_less_a = Item::Intent {
        key: Some(A),
        add: 0,
        suppress: 1 << LSHIFT,
    };
    let got = run(&mut |c, out| {
        c.begin(X, Item::Modifier(LSHIFT), 0, out);
        c.begin(Y, shift_less_a, 1, out);
        c.end(Y, shift_less_a, 2, out);
    });
    assert_eq!(
        got,
        [
            (0, kb(1 << LSHIFT, &[])),
            (1, kb(0, &[A])),
            (2, kb(1 << LSHIFT, &[]))
        ]
    );
}

#[test]
fn a_modifier_already_reported_is_not_removed_first() {
    let got = run(&mut |c, out| {
        c.begin(X, Item::Modifier(LSHIFT), 0, out);
        c.begin(Y, Item::Modifier(LSHIFT), 1, out);
    });
    assert_eq!(got, [(0, kb(1 << LSHIFT, &[]))]);
}

#[test]
fn a_tap() {
    let got = run(&mut |c, out| c.tap(X, Item::HostKey(A), 5, out));
    assert_eq!(got, [(5, kb(0, &[A])), (5, kb(0, &[]))]);
    // Held by another claim, a tap of it outputs only Rule 3.16's pair.
    let got = run(&mut |c, out| {
        c.begin(Y, Item::HostKey(A), 0, out);
        c.tap(X, Item::HostKey(A), 5, out);
    });
    assert_eq!(got, [(0, kb(0, &[A])), (5, kb(0, &[])), (5, kb(0, &[A]))]);
}

#[test]
fn the_keyboard_report_comes_first() {
    let both = Item::Intent {
        key: Some(A),
        add: 0,
        suppress: 0,
    };
    let got = run(&mut |c, out| {
        c.begin(X, both, 0, out);
        c.begin(X, Item::Consumer(MUTE), 0, out);
        c.end_all(X, 3, out);
    });
    assert_eq!(
        got,
        [
            (0, kb(0, &[A])),
            (0, cc(&[MUTE])),
            (3, kb(0, &[])),
            (3, cc(&[]))
        ]
    );
}

#[test]
fn ending_all_is_one_claim_change() {
    let got = run(&mut |c, out| {
        c.begin(X, Item::HostKey(A), 0, out);
        c.begin(X, Item::HostKey(B), 0, out);
        c.end_all(X, 9, out);
    });
    assert_eq!(got.last(), Some(&(9, kb(0, &[]))));
    assert_eq!(got.iter().filter(|(t, _)| *t == 9).count(), 1);
}

#[test]
fn ending_what_is_not_claimed_does_nothing() {
    let got = run(&mut |c, out| c.end(X, Item::HostKey(A), 1, out));
    assert_eq!(got, []);
}

#[test]
#[should_panic(expected = "claims")]
fn a_full_slice_panics() {
    let mut slots = [ClaimSlot::default(); 1];
    let mut claims = Claims::new(&mut slots);
    let out = &mut |_: Time, _: Output| {};
    claims.begin(X, Item::HostKey(A), 0, out);
    claims.begin(X, Item::HostKey(B), 0, out);
}
