//! Steps and timers (Rules 5.3, 5.4, 5.9).

mod double;

use double::{Double, On, Step};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, Input, Item, Key, KeyboardReport, Output, Runtime, Source, State,
    Time,
};

const A: u8 = 4;
const B: u8 = 5;
const C: u8 = 6;
const LSHIFT: u8 = 1;
const MS: Time = 1_000;

fn k(i: u16) -> Source {
    Source::Key(Key(i))
}

fn kb(mods: u8, keys: &[u8]) -> Output {
    let mut r = KeyboardReport {
        mods,
        ..KeyboardReport::default()
    };
    for &x in keys {
        r.keys[x as usize / 64] |= 1 << (x % 64);
    }
    Output::Keyboard(r)
}

/// A row: inputs at a time, or `advance` to a time.
enum Row<'a> {
    At(Time, &'a [Input]),
    Advance(Time),
}

fn run(double: &mut Double, rows: &[Row]) -> Vec<(Time, Output)> {
    let mut acts = vec![ActivationSlot::default(); 8];
    let mut claims = [ClaimSlot::default(); 16];
    let mut deferred = vec![jobo_runtime::DeferredSlot::default(); 16];
    let mut rt = Runtime::new(
        0,
        &mut acts,
        &mut claims,
        &mut deferred,
        8,
        State::new(&[0], &[], &mut [], &mut [], &mut []),
    );
    let mut got = Vec::new();
    for row in rows {
        let out = &mut |t, o| got.push((t, o));
        match row {
            Row::At(t, batch) => rt.process(*t, &mut batch.to_vec(), double, out),
            Row::Advance(t) => rt.advance(*t, double, out),
        }
    }
    got
}

fn hold(item: Item) -> Vec<Step> {
    vec![
        Step::Claim(item),
        Step::Wait(vec![(On::ReleaseSelf, vec![])], None),
    ]
}

/// Tapped `A` on release, or `LShift` held after 200 ms.
fn tap_or_hold() -> Vec<Step> {
    vec![Step::Wait(
        vec![
            (On::ReleaseSelf, vec![Step::Tap(Item::HostKey(A))]),
            (On::After, hold(Item::Modifier(LSHIFT))),
        ],
        Some(200 * MS),
    )]
}

#[test]
fn a_tap_or_a_hold() {
    let mut d = Double::new(&[(k(0), tap_or_hold())]);
    let got = run(
        &mut d,
        &[
            Row::At(0, &[Input::Press(Key(0))]),
            Row::At(100 * MS, &[Input::Release(Key(0))]),
        ],
    );
    assert_eq!(got, [(100 * MS, kb(0, &[A])), (100 * MS, kb(0, &[]))]);
    let mut d = Double::new(&[(k(0), tap_or_hold())]);
    let got = run(
        &mut d,
        &[Row::At(0, &[Input::Press(Key(0))]), Row::Advance(250 * MS)],
    );
    assert_eq!(got, [(200 * MS, kb(1 << LSHIFT, &[]))]);
}

#[test]
fn inputs_before_timers_at_one_timestamp() {
    let late = vec![Step::Wait(
        vec![(On::After, hold(Item::HostKey(B)))],
        Some(100 * MS),
    )];
    let mut d = Double::new(&[(k(0), late), (k(1), hold(Item::HostKey(C)))]);
    let got = run(
        &mut d,
        &[
            Row::At(0, &[Input::Press(Key(0))]),
            Row::At(100 * MS, &[Input::Press(Key(1))]),
        ],
    );
    assert_eq!(got, [(100 * MS, kb(0, &[C])), (100 * MS, kb(0, &[B, C]))]);
}

#[test]
fn timers_in_queue_order() {
    let after = |x| {
        vec![Step::Wait(
            vec![(On::After, hold(Item::HostKey(x)))],
            Some(50 * MS),
        )]
    };
    let mut d = Double::new(&[(k(1), after(B)), (k(0), after(A))]);
    let got = run(
        &mut d,
        &[
            Row::At(0, &[Input::Press(Key(1)), Input::Press(Key(0))]),
            Row::Advance(60 * MS),
        ],
    );
    // K0's press is ordered first (Rule 4.14), so its activation is
    // ahead in the queue, and its timer expires first.
    assert_eq!(got, [(50 * MS, kb(0, &[A])), (50 * MS, kb(0, &[A, B]))]);
}

#[test]
fn a_timer_set_during_a_timestamp_expires_in_it() {
    // Review Focus 1.
    let now = vec![Step::Wait(
        vec![(On::After, hold(Item::HostKey(A)))],
        Some(0),
    )];
    let mut d = Double::new(&[(k(0), now)]);
    let got = run(&mut d, &[Row::At(10 * MS, &[Input::Press(Key(0))])]);
    assert_eq!(got, [(10 * MS, kb(0, &[A]))]);
}

#[test]
fn a_timeout_counts_from_the_event_time() {
    // The second wait is reached in a reaction to a timer, whose event
    // time is its deadline, 20 ms (Rule 5.9).
    let chain = vec![Step::Wait(
        vec![(
            On::After,
            vec![Step::Wait(
                vec![(On::After, hold(Item::HostKey(A)))],
                Some(30 * MS),
            )],
        )],
        Some(20 * MS),
    )];
    let mut d = Double::new(&[(k(0), chain)]);
    let got = run(
        &mut d,
        &[Row::At(0, &[Input::Press(Key(0))]), Row::Advance(100 * MS)],
    );
    assert_eq!(got, [(50 * MS, kb(0, &[A]))]);
}

#[test]
#[should_panic(expected = "time")]
fn time_does_not_go_back() {
    let mut d = Double::new(&[]);
    run(&mut d, &[Row::At(10, &[]), Row::At(5, &[])]);
}
