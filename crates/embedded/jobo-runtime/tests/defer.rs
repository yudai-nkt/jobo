//! Deferring, replay and `full` (Rules 5.5–5.8, 5.13, 5.10 step 3).

mod double;

use double::{Double, On, Step, Vars};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, DeferredSlot, Event, Input, Item, Key, KeyboardReport, Output,
    Runtime, Source, Time,
};

const A: u8 = 4;
const B: u8 = 5;
const C: u8 = 6;
const D: u8 = 7;
const L: u8 = 8;

fn k(i: u16) -> Source {
    Source::Key(Key(i))
}

/// Script keys of successors; no input has this source.
const S: Source = Source::Key(Key(9));

fn kb(keys: &[u8]) -> Output {
    let mut r = KeyboardReport::default();
    for &x in keys {
        r.keys[x as usize / 64] |= 1 << (x % 64);
    }
    Output::Keyboard(r)
}

fn press(i: u16) -> Input {
    Input::Press(Key(i))
}

fn release(i: u16) -> Input {
    Input::Release(Key(i))
}

/// Runs `rows` with deferral capacity `capacity`, over one variable that
/// starts at 0; gives the outputs.
fn run(d: &mut Double, capacity: usize, rows: &[(Time, Vec<Input>)]) -> Vec<(Time, Output)> {
    run_with(d, capacity, 8, rows)
}

/// The same, with `activations` activation slots.
fn run_with(
    d: &mut Double,
    capacity: usize,
    activations: usize,
    rows: &[(Time, Vec<Input>)],
) -> Vec<(Time, Output)> {
    run_slots(d, capacity, 2 * capacity, activations, rows)
}

/// The same, with `slots` deferred slots.
fn run_slots(
    d: &mut Double,
    capacity: usize,
    slots: usize,
    activations: usize,
    rows: &[(Time, Vec<Input>)],
) -> Vec<(Time, Output)> {
    let mut vars = Vars::new(1, 8);
    let state = vars.state();
    let mut acts = vec![ActivationSlot::default(); activations];
    let mut claims = [ClaimSlot::default(); 16];
    let mut deferred = vec![DeferredSlot::default(); slots];
    let mut rt = Runtime::new(
        0,
        &mut acts,
        &mut claims,
        &mut deferred,
        capacity as u32,
        state,
    );
    let mut got = Vec::new();
    for (t, batch) in rows {
        rt.process(*t, &mut batch.clone(), d, &mut |t, o| got.push((t, o)));
    }
    got
}

fn until_release() -> Step {
    Step::Wait(vec![(On::ReleaseSelf, vec![])], None)
}

fn hold(x: u8) -> Vec<Step> {
    vec![Step::Claim(Item::HostKey(x)), until_release()]
}

/// A tap-hold: taps `x` at its release, becomes S at its term or `full`.
fn tap_hold(x: u8) -> Vec<Step> {
    vec![Step::Defer(
        vec![
            (On::ReleaseSelf, vec![Step::Tap(Item::HostKey(x))]),
            (On::After, vec![Step::Become { tap: false, to: S }]),
            (On::Full, vec![Step::Become { tap: false, to: S }]),
        ],
        Some(200),
    )]
}

#[test]
fn a_deferring_wait_keeps_events_until_it_stops() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Defer(
                vec![
                    (On::ReleaseSelf, vec![Step::Claim(Item::HostKey(A))]),
                    (On::Full, vec![]),
                ],
                None,
            )],
        ),
        (k(1), hold(C)),
    ]);
    let got = run(
        &mut d,
        4,
        &[
            (0, vec![press(0)]),
            (50, vec![press(1)]),
            (100, vec![release(0)]),
        ],
    );
    // K0 claims A and finishes: its claims end, then K1's press goes on.
    assert_eq!(got, [(100, kb(&[A])), (100, kb(&[])), (100, kb(&[C]))]);
}

#[test]
fn replayed_events_keep_their_timestamps() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Defer(
                vec![(On::ReleaseSelf, vec![]), (On::Full, vec![])],
                None,
            )],
        ),
        (
            k(1),
            vec![
                Step::NoteTime,
                Step::Claim(Item::HostKey(C)),
                until_release(),
            ],
        ),
    ]);
    run(
        &mut d,
        4,
        &[
            (0, vec![press(0)]),
            (50, vec![press(1)]),
            (100, vec![release(0)]),
        ],
    );
    assert_eq!(d.times, [50]);
}

#[test]
fn stopping_by_becoming_hands_the_deferred_events_to_the_successor() {
    let mut d = Double::new(&[
        (k(0), tap_hold(A)),
        (
            S,
            vec![Step::Wait(
                vec![(
                    On::PressOther { take: true },
                    vec![Step::Claim(Item::HostKey(C)), until_release()],
                )],
                None,
            )],
        ),
        (k(1), hold(B)),
    ]);
    let got = run(
        &mut d,
        4,
        &[
            (0, vec![press(0)]),
            (50, vec![press(1)]),
            (300, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(200, kb(&[C])), (300, kb(&[]))]);
    // S took K1's press: no activation started for K1.
    assert_eq!(d.starts, [0, 0]);
}

#[test]
fn full_when_the_capacity_is_reached() {
    // TV 5.15's shape.
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Defer(
                vec![
                    (On::ReleaseSelf, vec![Step::Tap(Item::HostKey(A))]),
                    (
                        On::Full,
                        vec![Step::NoteTime, Step::Become { tap: false, to: S }],
                    ),
                ],
                Some(200),
            )],
        ),
        (S, hold(L)),
        (k(1), hold(B)),
        (k(2), hold(C)),
        (k(3), hold(D)),
    ]);
    let got = run(
        &mut d,
        2,
        &[
            (0, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![press(2)]),
            (30, vec![press(3)]),
        ],
    );
    assert_eq!(
        got,
        [
            (30, kb(&[L])),
            (30, kb(&[L, B])),
            (30, kb(&[L, B, C])),
            (30, kb(&[L, B, C, D])),
        ]
    );
    assert_eq!(d.times, [30]);
}

#[test]
fn full_after_reacting_does_not_hand_the_event_again() {
    // K0 reacts to K1's press and defers it; it reacts to K2's press too,
    // then receives `full` and becomes S. K2's press goes on behind, not
    // to S (Rule 5.13).
    let level3 = Step::Defer(
        vec![
            (On::Full, vec![Step::Become { tap: false, to: S }]),
            (On::ReleaseSelf, vec![]),
        ],
        None,
    );
    let level2 = Step::Defer(
        vec![
            (On::PressOther { take: false }, vec![level3]),
            (On::Full, vec![Step::Become { tap: false, to: S }]),
        ],
        None,
    );
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Defer(
                vec![
                    (On::PressOther { take: false }, vec![level2]),
                    (On::Full, vec![]),
                ],
                None,
            )],
        ),
        (S, hold(L)),
        (k(1), hold(B)),
        (k(2), hold(C)),
    ]);
    let got = run(
        &mut d,
        1,
        &[
            (0, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![press(2)]),
        ],
    );
    assert_eq!(
        got,
        [(20, kb(&[L])), (20, kb(&[L, B])), (20, kb(&[L, B, C]))]
    );
    let k2_to_k0 = d
        .seen
        .iter()
        .filter(|&&(a, e)| a == 0 && e == Event::Press(k(2)))
        .count();
    assert_eq!(k2_to_k0, 1);
    assert_eq!(d.starts, [0, 0, 1, 2]);
}

/// K0 starts deferring 1 after its press; K1, pressed with K0 and so
/// started behind it, waits 30 and then claims B.
fn timer_behind() -> Double {
    Double::new(&[
        (
            k(0),
            vec![Step::Wait(
                vec![(
                    On::After,
                    vec![Step::Defer(
                        vec![(On::ReleaseSelf, vec![]), (On::Full, vec![])],
                        None,
                    )],
                )],
                Some(1),
            )],
        ),
        (
            k(1),
            vec![Step::Wait(
                vec![(
                    On::After,
                    vec![
                        Step::NoteTime,
                        Step::Claim(Item::HostKey(B)),
                        until_release(),
                    ],
                )],
                Some(30),
            )],
        ),
        (k(2), hold(C)),
    ])
}

#[test]
fn a_timer_behind_a_deferring_activation_waits() {
    // K0 defers K2's press at 20, at or before K1's deadline 30: K1's
    // timer is not due until the replay at 100, where it fires after the
    // replayed press, which is not later than the deadline (Rule 5.8).
    let mut d = timer_behind();
    let got = run(
        &mut d,
        4,
        &[
            (0, vec![press(0), press(1)]),
            (20, vec![press(2)]),
            (100, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(100, kb(&[C])), (100, kb(&[B, C]))]);
    assert_eq!(d.times, [30]);
}

#[test]
fn a_timer_behind_an_activation_deferring_nothing_fires() {
    let mut d = timer_behind();
    let got = run(
        &mut d,
        4,
        &[(0, vec![press(0), press(1)]), (100, vec![release(0)])],
    );
    assert_eq!(got, [(30, kb(&[B]))]);
}

#[test]
fn a_replayed_event_deferred_again_stays_there() {
    let mut d = Double::new(&[
        (k(0), tap_hold(A)),
        (k(1), tap_hold(B)),
        (S, hold(L)),
        (k(2), hold(C)),
    ]);
    let got = run(
        &mut d,
        2,
        &[
            (0, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![press(2)]),
            (50, vec![release(0)]),
            (60, vec![release(1)]),
        ],
    );
    assert_eq!(
        got,
        [
            (50, kb(&[A])),
            (50, kb(&[])),
            (60, kb(&[B])),
            (60, kb(&[])),
            (60, kb(&[C])),
        ]
    );
}

#[test]
fn release_deferred_matches_only_deferred_presses() {
    let mut d = Double::new(&[
        (k(2), hold(C)),
        (
            k(0),
            vec![Step::Defer(
                vec![
                    (
                        On::ReleaseDeferred,
                        vec![Step::Claim(Item::HostKey(A)), until_release()],
                    ),
                    (On::ReleaseSelf, vec![]),
                    (On::Full, vec![]),
                ],
                None,
            )],
        ),
    ]);
    let got = run(
        &mut d,
        4,
        &[
            (0, vec![press(2)]),
            (5, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![release(2)]),
            (30, vec![release(1)]),
        ],
    );
    assert_eq!(got, [(0, kb(&[C])), (20, kb(&[])), (30, kb(&[A]))]);
}

#[test]
fn finishing_ends_scoped_writes_before_the_replay() {
    let mut d = Double::new(&[(
        k(0),
        vec![
            Step::Scoped(0, 7),
            Step::Defer(vec![(On::ReleaseSelf, vec![]), (On::Full, vec![])], None),
        ],
    )]);
    d.keymap_reads = Some(0);
    run(
        &mut d,
        4,
        &[
            (0, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![release(0)]),
        ],
    );
    // The keymap runs for K0 at 0, and for K1's press when it is
    // replayed, after K0's scoped write ended.
    assert_eq!(d.keymap_notes, [0, 0]);
}

#[test]
fn a_made_up_release_deferred_while_events_wait_for_their_replay() {
    // Capacity 1. K0 defers K1's press; K2's press gives it `full`, and
    // it taps S. S defers the made-up release while K1's press, let
    // through, still waits for its replay; then K1's press gives S
    // `full`, and S finishes.
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Defer(
                vec![
                    (On::ReleaseSelf, vec![]),
                    (On::Full, vec![Step::Become { tap: true, to: S }]),
                ],
                None,
            )],
        ),
        (
            S,
            vec![
                Step::Claim(Item::HostKey(L)),
                Step::Defer(vec![(On::Full, vec![])], None),
            ],
        ),
    ]);
    let got = run(
        &mut d,
        1,
        &[
            (0, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![press(2)]),
        ],
    );
    assert_eq!(got, [(20, kb(&[L])), (20, kb(&[]))]);
}

#[test]
fn positions_hold_while_finished_activations_are_compacted() {
    // Three activation slots. K1 starts behind K0, then K0 defers. Its
    // replay starts and finishes K2's activations, which fills the slice
    // and compacts it mid-replay; K1's release must still reach K1.
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Wait(
                vec![(
                    On::After,
                    vec![Step::Defer(
                        vec![(On::ReleaseSelf, vec![]), (On::Full, vec![])],
                        None,
                    )],
                )],
                Some(1),
            )],
        ),
        (k(1), hold(B)),
    ]);
    let got = run_with(
        &mut d,
        8,
        3,
        &[
            (0, vec![press(0), press(1)]),
            (10, vec![press(2)]),
            (11, vec![release(2)]),
            (12, vec![press(2)]),
            (13, vec![release(2)]),
            (20, vec![release(1)]),
            (30, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(0, kb(&[B])), (30, kb(&[]))]);
}

#[test]
fn a_nested_replay_leaves_later_timers_to_the_outer_one() {
    // K0 defers K1's press (10), K2's (20), K1's release (25) and K3's
    // press (40). On K0's replay, K1 defers K2's press; K1's release taps
    // B and replays K2's press, whose timer is due at 50. K3's press at
    // 40 comes before it (Rule 5.8).
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Defer(
                vec![(On::ReleaseSelf, vec![]), (On::Full, vec![])],
                None,
            )],
        ),
        (
            k(1),
            vec![Step::Defer(
                vec![
                    (On::ReleaseSelf, vec![Step::Tap(Item::HostKey(B))]),
                    (On::Full, vec![]),
                ],
                None,
            )],
        ),
        (
            k(2),
            vec![Step::Wait(
                vec![(
                    On::After,
                    vec![Step::Claim(Item::HostKey(C)), until_release()],
                )],
                Some(30),
            )],
        ),
        (k(3), hold(D)),
    ]);
    let got = run(
        &mut d,
        8,
        &[
            (0, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![press(2)]),
            (25, vec![release(1)]),
            (40, vec![press(3)]),
            (100, vec![release(0)]),
        ],
    );
    assert_eq!(
        got,
        [
            (100, kb(&[B])),
            (100, kb(&[])),
            (100, kb(&[D])),
            (100, kb(&[C, D])),
        ]
    );
}

#[test]
fn deferred_slots_follow_the_formula() {
    // N + 1 + C · (S + N + 1).
    assert_eq!(jobo_runtime::deferred_slots(2, 0, 6), Some(3));
    assert_eq!(
        jobo_runtime::deferred_slots(16, 2, 6),
        Some(16 + 1 + 2 * 23)
    );
    assert_eq!(jobo_runtime::deferred_slots(u32::MAX, 1, 6), None);
}

#[test]
fn capacity_is_not_half_the_slots() {
    // TV 5.15's shape with seven slots: the capacity is 2 all the same,
    // so K3's press makes K0 receive `full`.
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Defer(
                vec![
                    (On::ReleaseSelf, vec![Step::Tap(Item::HostKey(A))]),
                    (
                        On::Full,
                        vec![Step::NoteTime, Step::Become { tap: false, to: S }],
                    ),
                ],
                Some(200),
            )],
        ),
        (S, hold(L)),
        (k(1), hold(B)),
        (k(2), hold(C)),
        (k(3), hold(D)),
    ]);
    run_slots(
        &mut d,
        2,
        7,
        8,
        &[
            (0, vec![press(0)]),
            (10, vec![press(1)]),
            (20, vec![press(2)]),
            (30, vec![press(3)]),
        ],
    );
    assert_eq!(d.times, [30]);
}
