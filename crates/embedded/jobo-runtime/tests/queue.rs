//! The activation queue and delivery along it (Rules 3.9, 5.1, 5.2,
//! 5.5, 5.12).

mod double;

use double::{Double, On, Step};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, ConsumerReport, Dir, Encoder, Input, Item, Key, KeyboardReport,
    Output, Runtime, Source, State, Time,
};

const A: u8 = 4;
const B: u8 = 5;
const C: u8 = 6;
const VOLUME_UP: u16 = 0;

fn k(i: u16) -> Source {
    Source::Key(Key(i))
}

fn kb(keys: &[u8]) -> Output {
    let mut r = KeyboardReport::default();
    for &x in keys {
        r.keys[x as usize / 64] |= 1 << (x % 64);
    }
    Output::Keyboard(r)
}

/// Runs `rows` (time, batch) with `double`, with `slots` activation
/// slots; gives the outputs.
fn run(double: &mut Double, slots: usize, rows: &[(Time, &[Input])]) -> Vec<(Time, Output)> {
    let mut acts = vec![ActivationSlot::default(); slots];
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
    for (t, batch) in rows {
        let mut batch = batch.to_vec();
        rt.process(*t, &mut batch, double, &mut |t, o| got.push((t, o)));
    }
    got
}

fn hold(item: Item) -> Vec<Step> {
    vec![
        Step::Claim(item),
        Step::Wait(vec![(On::ReleaseSelf, vec![])], None),
    ]
}

#[test]
fn a_claim_until_release() {
    let mut d = Double::new(&[(k(0), hold(Item::HostKey(A)))]);
    let got = run(
        &mut d,
        4,
        &[
            (0, &[Input::Press(Key(0))]),
            (10, &[Input::Release(Key(0))]),
        ],
    );
    assert_eq!(got, [(0, kb(&[A])), (10, kb(&[]))]);
}

#[test]
fn an_encoder_step_is_a_press_and_a_release() {
    // Review Focus 2.
    let cw = Source::Step(Encoder(0), Dir::Cw);
    let mut d = Double::new(&[(cw, hold(Item::Consumer(VOLUME_UP)))]);
    let got = run(&mut d, 4, &[(5, &[Input::Step(Encoder(0), Dir::Cw)])]);
    assert_eq!(
        got,
        [
            (5, Output::Consumer(ConsumerReport(1))),
            (5, Output::Consumer(ConsumerReport(0)))
        ]
    );
}

#[test]
fn a_press_taken_starts_nothing() {
    let waits = vec![Step::Wait(
        vec![(On::PressOther { take: true }, hold(Item::HostKey(B)))],
        None,
    )];
    let mut d = Double::new(&[(k(0), waits), (k(1), hold(Item::HostKey(C)))]);
    let got = run(
        &mut d,
        4,
        &[(0, &[Input::Press(Key(0))]), (10, &[Input::Press(Key(1))])],
    );
    assert_eq!(got, [(10, kb(&[B]))]);
    assert_eq!(d.keymap_calls, 1);
}

#[test]
fn a_press_not_taken_starts_an_activation_at_the_back() {
    let waits = vec![Step::Wait(
        vec![(On::PressOther { take: false }, hold(Item::HostKey(A)))],
        None,
    )];
    let mut d = Double::new(&[(k(0), waits), (k(1), hold(Item::HostKey(B)))]);
    let got = run(
        &mut d,
        4,
        &[(0, &[Input::Press(Key(0))]), (10, &[Input::Press(Key(1))])],
    );
    // K0's activation sees the press first, then K1's starts with it.
    assert_eq!(got, [(10, kb(&[A])), (10, kb(&[A, B]))]);
}

#[test]
fn a_release_after_its_activation_finished_passes_on() {
    // Review Focus 3.
    let watcher = vec![Step::Wait(
        vec![(On::ReleaseOther, hold(Item::HostKey(C)))],
        None,
    )];
    let mut d = Double::new(&[(k(1), watcher), (k(0), vec![Step::Tap(Item::HostKey(A))])]);
    let got = run(
        &mut d,
        4,
        &[
            (0, &[Input::Press(Key(1))]),
            (5, &[Input::Press(Key(0))]),
            (10, &[Input::Release(Key(0))]),
        ],
    );
    assert_eq!(got, [(5, kb(&[A])), (5, kb(&[])), (10, kb(&[C]))]);
}

#[test]
fn finishing_ends_the_claims_as_one_change() {
    let script = vec![
        Step::Claim(Item::HostKey(A)),
        Step::Claim(Item::HostKey(B)),
        Step::Wait(vec![(On::ReleaseSelf, vec![])], None),
    ];
    let mut d = Double::new(&[(k(0), script)]);
    let got = run(
        &mut d,
        4,
        &[(0, &[Input::Press(Key(0))]), (7, &[Input::Release(Key(0))])],
    );
    assert_eq!(got.iter().filter(|(t, _)| *t == 7).count(), 1);
    assert_eq!(got.last(), Some(&(7, kb(&[]))));
}

#[test]
fn ids_are_reused_after_finishing() {
    // Review Focus 4: the double panics if a finished activation is
    // offered anything.
    let wait = vec![Step::Wait(vec![(On::ReleaseSelf, vec![])], None)];
    let mut d = Double::new(&[(k(0), wait.clone()), (k(1), wait)]);
    run(
        &mut d,
        4,
        &[
            (0, &[Input::Press(Key(0))]),
            (1, &[Input::Release(Key(0))]),
            (2, &[Input::Press(Key(1))]),
            (3, &[Input::Release(Key(1))]),
        ],
    );
    assert_eq!(d.starts, [0, 0]);
}

#[test]
#[should_panic(expected = "activations")]
fn a_full_activation_slice_panics() {
    let wait = vec![Step::Wait(vec![(On::ReleaseSelf, vec![])], None)];
    let mut d = Double::new(&[(k(0), wait.clone()), (k(1), wait)]);
    run(
        &mut d,
        1,
        &[(0, &[Input::Press(Key(0)), Input::Press(Key(1))])],
    );
}

#[test]
fn a_slot_freed_in_the_same_delivery_is_reused() {
    // Final review, Critical 2: K0's activation lingers after its release
    // and finishes, without taking it, at K0's next press (Rule 5.14);
    // that press needs the slot it frees.
    let linger = vec![Step::Wait(
        vec![(
            On::ReleaseSelf,
            vec![Step::Wait(vec![(On::Press(k(0)), vec![])], None)],
        )],
        None,
    )];
    let wait = vec![Step::Wait(vec![(On::ReleaseSelf, vec![])], None)];
    let mut d = Double::new(&[(k(0), linger), (k(1), wait)]);
    run(
        &mut d,
        2,
        &[
            (0, &[Input::Press(Key(0))]),
            (1, &[Input::Release(Key(0))]),
            (2, &[Input::Press(Key(1))]),
            (3, &[Input::Press(Key(0))]),
        ],
    );
    assert_eq!(d.starts, [0, 1, 0]);
}
