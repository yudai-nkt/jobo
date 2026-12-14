//! Becoming another behavior (Rules 5.10, 5.8, 6.7), for activations
//! that defer nothing.

mod double;

use double::{Double, On, Step, union};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, Event, Input, Item, Key, KeyboardReport, Output, Runtime,
    ScopedSlot, Source, State, Time,
};

const A: u8 = 4;
const B: u8 = 5;
const C: u8 = 6;

fn k(i: u16) -> Source {
    Source::Key(Key(i))
}

/// Script keys of successors; no input has these sources.
const S: Source = Source::Key(Key(9));
const T: Source = Source::Key(Key(8));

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

/// Runs `rows` over one variable that starts at 0; gives the outputs.
fn run(d: &mut Double, rows: &[(Time, Vec<Input>)]) -> Vec<(Time, Output)> {
    let initial = [0u8];
    let mut base = [0u8];
    let mut scoped = vec![ScopedSlot::default(); 8];
    let state = State::new(&initial, &mut base, &mut scoped, union);
    let mut acts = vec![ActivationSlot::default(); 8];
    let mut claims = [ClaimSlot::default(); 16];
    let mut deferred = vec![jobo_runtime::DeferredSlot::default(); 16];
    let mut rt = Runtime::new(0, &mut acts, &mut claims, &mut deferred, state);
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

/// Becomes `to` (or taps it) when another key is pressed.
fn become_on_other_press(tap: bool, to: Source) -> Step {
    Step::Wait(
        vec![(
            On::PressOther { take: false },
            vec![Step::Become { tap, to }],
        )],
        None,
    )
}

#[test]
fn become_ends_claims_then_starts_the_successor_at_the_original_press() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![
                Step::Claim(Item::HostKey(A)),
                become_on_other_press(false, S),
            ],
        ),
        (
            S,
            vec![
                Step::NoteTime,
                Step::Claim(Item::HostKey(B)),
                until_release(),
            ],
        ),
    ]);
    let got = run(&mut d, &[(0, vec![press(0)]), (50, vec![press(1)])]);
    assert_eq!(got, [(0, kb(&[A])), (50, kb(&[])), (50, kb(&[B]))]);
    assert_eq!(d.times, [0]);
}

#[test]
fn the_event_reacted_to_is_handed_on() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![
                Step::Claim(Item::HostKey(A)),
                become_on_other_press(false, S),
            ],
        ),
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
    let got = run(&mut d, &[(0, vec![press(0)]), (50, vec![press(1)])]);
    assert_eq!(got, [(0, kb(&[A])), (50, kb(&[])), (50, kb(&[C]))]);
    // The successor took K1's press: no activation started for it.
    assert_eq!(d.starts, [0, 0]);
}

#[test]
fn an_event_the_successor_lets_pass_continues_behind() {
    let mut d = Double::new(&[
        (k(0), vec![become_on_other_press(false, S)]),
        (S, hold(B)),
        (k(1), hold(C)),
    ]);
    let got = run(&mut d, &[(0, vec![press(0)]), (50, vec![press(1)])]);
    assert_eq!(got, [(50, kb(&[B])), (50, kb(&[B, C]))]);
    assert_eq!(d.starts, [0, 0, 1]);
}

#[test]
fn become_tap_gives_a_press_and_a_release_now() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Wait(
                vec![(On::ReleaseSelf, vec![Step::Become { tap: true, to: S }])],
                None,
            )],
        ),
        (
            S,
            vec![
                Step::NoteTime,
                Step::Claim(Item::HostKey(A)),
                until_release(),
            ],
        ),
    ]);
    let got = run(&mut d, &[(0, vec![press(0)]), (100, vec![release(0)])]);
    assert_eq!(got, [(100, kb(&[A])), (100, kb(&[]))]);
    assert_eq!(d.times, [100]);
    // The real release is not handed on: the made-up one stands for it.
    let p = Event::Press(k(0));
    let r = Event::Release(k(0));
    assert_eq!(d.seen, [(0, p), (0, r), (0, p), (0, r)]);
}

#[test]
fn an_overdue_successor_timer_fires_during_the_hand_over() {
    let mut d = Double::new(&[
        (k(0), vec![become_on_other_press(false, S)]),
        (
            S,
            vec![Step::Wait(
                vec![(
                    On::After,
                    vec![
                        Step::NoteTime,
                        Step::Claim(Item::HostKey(B)),
                        until_release(),
                    ],
                )],
                Some(200),
            )],
        ),
        (k(1), hold(C)),
    ]);
    let got = run(&mut d, &[(0, vec![press(0)]), (300, vec![press(1)])]);
    assert_eq!(got, [(300, kb(&[B])), (300, kb(&[B, C]))]);
    assert_eq!(d.times, [200]);
}

#[test]
fn a_successor_that_becomes_at_once_hands_over_again() {
    let mut d = Double::new(&[
        (k(0), vec![become_on_other_press(false, S)]),
        (S, vec![Step::Become { tap: false, to: T }]),
        (
            T,
            vec![
                Step::NoteTime,
                Step::Claim(Item::HostKey(B)),
                until_release(),
            ],
        ),
    ]);
    let got = run(&mut d, &[(0, vec![press(0)]), (50, vec![press(1)])]);
    assert_eq!(got, [(50, kb(&[B]))]);
    assert_eq!(d.times, [0]);
    // K1's press reaches K0's activation twice: as the event K0 reacted
    // to, and handed once to the last successor.
    let to_k0 = d
        .seen
        .iter()
        .filter(|&&(a, e)| a == 0 && e == Event::Press(k(1)))
        .count();
    assert_eq!(to_k0, 2);
}

#[test]
fn become_at_start_does_not_hand_the_press_again() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Become { tap: false, to: S }]),
        (
            S,
            vec![Step::Wait(
                vec![
                    (On::PressSelf, vec![Step::Claim(Item::HostKey(C))]),
                    (On::ReleaseSelf, vec![]),
                ],
                None,
            )],
        ),
    ]);
    let got = run(&mut d, &[(0, vec![press(0)]), (10, vec![release(0)])]);
    assert_eq!(got, []);
    let p = Event::Press(k(0));
    assert_eq!(d.seen, [(0, p), (0, p), (0, Event::Release(k(0)))]);
}

#[test]
fn become_ends_scoped_writes() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Scoped(0, 7), become_on_other_press(false, S)],
        ),
        (S, vec![Step::NoteState(0), until_release()]),
    ]);
    run(&mut d, &[(0, vec![press(0)]), (50, vec![press(1)])]);
    assert_eq!(d.state_notes, [0]);
}

#[test]
fn become_at_its_own_press_without_take_starts_from_that_press() {
    // Rule 5.10: the press it reacted to is its most recent press, and is
    // not handed again; no second activation starts for K0 (Rule 5.14).
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Wait(
                vec![(
                    On::ReleaseSelf,
                    vec![Step::Wait(
                        vec![(On::PressSelfKept, vec![Step::Become { tap: false, to: S }])],
                        None,
                    )],
                )],
                None,
            )],
        ),
        (
            S,
            vec![
                Step::NoteTime,
                Step::Claim(Item::HostKey(B)),
                until_release(),
            ],
        ),
    ]);
    let got = run(
        &mut d,
        &[
            (0, vec![press(0)]),
            (50, vec![release(0)]),
            (100, vec![press(0)]),
            (400, vec![release(0)]),
        ],
    );
    assert_eq!(got, [(100, kb(&[B])), (400, kb(&[]))]);
    assert_eq!(d.times, [100]);
    assert_eq!(d.starts, [0, 0]);
}

#[test]
fn become_tap_happens_at_the_event_time_of_the_reaction() {
    // S starts from K0's press at 0; its timer, due at 100, fires during
    // the hand-over at 300 and taps T then (Rules 5.8, 5.10), so T's own
    // timer is due at 150, before K1's handed press.
    let mut d = Double::new(&[
        (k(0), vec![become_on_other_press(false, S)]),
        (
            S,
            vec![Step::Wait(
                vec![(On::After, vec![Step::Become { tap: true, to: T }])],
                Some(100),
            )],
        ),
        (
            T,
            vec![
                Step::NoteTime,
                Step::Wait(
                    vec![(
                        On::ReleaseSelf,
                        vec![Step::Wait(
                            vec![(On::After, vec![Step::Tap(Item::HostKey(C))])],
                            Some(50),
                        )],
                    )],
                    None,
                ),
            ],
        ),
        (k(1), hold(B)),
    ]);
    let got = run(&mut d, &[(0, vec![press(0)]), (300, vec![press(1)])]);
    assert_eq!(got, [(300, kb(&[C])), (300, kb(&[])), (300, kb(&[B]))]);
    assert_eq!(d.times, [100]);
}
