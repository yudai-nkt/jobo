//! Shared state, scoped writes and scoped adds (Rules 3.6, 6.7, 6.9,
//! 8.8).

mod double;

use double::{Double, On, Step, Vars};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, Input, Item, Key, KeyboardReport, Output, Runtime, Source, State,
    Time,
};

fn k(n: u16) -> Source {
    Source::Key(Key(n))
}

fn press(n: u16) -> Input {
    Input::Press(Key(n))
}

fn release(n: u16) -> Input {
    Input::Release(Key(n))
}

/// Waits for the activation's own release, then finishes.
fn until_release() -> Step {
    Step::Wait(vec![(On::ReleaseSelf, vec![])], None)
}

/// A row: inputs at a time, or a restart of the run.
enum Row {
    At(Time, Vec<Input>),
    Restart,
}

/// Runs `rows` over two variables that start at 0, with `indicators`
/// indicators; gives the outputs.
fn run(d: &mut Double, indicators: u16, rows: &[Row]) -> Vec<(Time, Output)> {
    let mut vars = Vars::new(2, 16);
    let state = vars.state();
    let mut acts = vec![ActivationSlot::default(); 8];
    let mut claims = [ClaimSlot::default(); 16];
    let mut deferred = vec![jobo_runtime::DeferredSlot::default(); 16];
    let mut rt = Runtime::new(indicators, &mut acts, &mut claims, &mut deferred, 8, state);
    let mut got = Vec::new();
    for row in rows {
        match row {
            Row::At(t, batch) => {
                rt.process(*t, &mut batch.clone(), d, &mut |t, o| got.push((t, o)))
            }
            Row::Restart => rt.restart(),
        }
    }
    got
}

fn at(t: Time, i: Input) -> Row {
    Row::At(t, vec![i])
}

#[test]
fn out_of_order_release_reads_the_latest_live() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Scoped(0, 1), until_release()]),
        (k(1), vec![Step::Scoped(0, 2), until_release()]),
        (k(2), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            at(10, press(1)),
            at(20, release(0)),
            at(30, press(2)),
            at(40, release(1)),
            at(50, press(2)),
        ],
    );
    assert_eq!(d.state_notes, [2, 0]);
}

#[test]
fn a_plain_write_under_a_scoped_one_shows_later() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Scoped(0, 1), until_release()]),
        (k(1), vec![Step::Write(0, 2)]),
        (k(2), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            at(10, press(1)),
            at(20, press(2)),
            at(30, release(0)),
            at(40, press(2)),
        ],
    );
    assert_eq!(d.state_notes, [1, 2]);
}

#[test]
fn a_second_scoped_write_replaces_and_is_latest() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![
                Step::Scoped(0, 1),
                Step::Wait(
                    vec![(
                        On::PressOther { take: false },
                        vec![Step::Scoped(0, 3), until_release()],
                    )],
                    None,
                ),
            ],
        ),
        (k(1), vec![Step::Scoped(0, 2), until_release()]),
        (k(2), vec![Step::NoteState(0)]),
        (k(3), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            // K1's press reaches K0 first, which writes 3; then K1 starts
            // and writes 2.
            at(10, press(1)),
            at(20, press(2)),
            at(30, release(1)),
            at(40, press(3)),
            at(50, release(0)),
            at(60, press(3)),
        ],
    );
    // At 10, K0 rewrites (3), then K1 writes (2), the latest; at 20 K2
    // reads 2. At 30 K1's write ends: K0's 3 is live alone. At 50 K0's
    // ends: the base value.
    assert_eq!(d.state_notes, [2, 3, 0]);
}

#[test]
fn a_rewrite_is_latest_ahead_of_writes_made_before_it() {
    // K0 rewrites when K2 is pressed, after K1's write: K0's new write is
    // the latest (Rule 6.7, second sentence).
    let mut d = Double::new(&[
        (
            k(0),
            vec![
                Step::Scoped(0, 1),
                Step::Wait(
                    vec![(On::Press(k(2)), vec![Step::Scoped(0, 3), until_release()])],
                    None,
                ),
            ],
        ),
        (k(1), vec![Step::Scoped(0, 2), until_release()]),
        (k(2), vec![Step::NoteState(0)]),
        (k(3), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            at(10, press(1)),
            at(20, press(2)),
            at(30, release(1)),
            at(40, press(3)),
            at(50, release(0)),
            at(60, press(3)),
        ],
    );
    assert_eq!(d.state_notes, [3, 3, 0]);
}

fn state_on(s: &State<'_>) -> bool {
    double::read(s, 0) == 1
}

#[test]
fn finishing_ends_scoped_writes_after_claims() {
    let mut d = Double::new(&[(
        k(0),
        vec![
            Step::Claim(Item::HostKey(4)),
            Step::Scoped(0, 1),
            until_release(),
        ],
    )]);
    d.state_bindings = vec![state_on];
    let got = run(&mut d, 1, &[at(0, press(0)), at(10, release(0))]);
    let mut a = KeyboardReport::default();
    a.keys[0] |= 1 << 4;
    assert_eq!(
        got,
        [
            (0, Output::Keyboard(a)),
            (0, Output::Indicator { index: 0, on: true }),
            (10, Output::Keyboard(KeyboardReport::default())),
            (
                10,
                Output::Indicator {
                    index: 0,
                    on: false
                }
            ),
        ]
    );
}

#[test]
fn restart_restores_initial_values() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![Step::Write(1, 5), Step::Scoped(0, 1), until_release()],
        ),
        (k(1), vec![Step::NoteState(0), Step::NoteState(1)]),
    ]);
    run(
        &mut d,
        0,
        &[at(0, press(0)), Row::Restart, at(10, press(1))],
    );
    assert_eq!(d.state_notes, [0, 0]);
}

#[test]
fn the_keymap_sees_state() {
    let mut d = Double::new(&[(k(0), vec![Step::Write(0, 4)])]);
    d.keymap_reads = Some(0);
    run(&mut d, 0, &[at(0, press(0)), at(10, press(1))]);
    assert_eq!(d.keymap_notes, [0, 4]);
}

#[test]
fn two_adds_union_until_both_end() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Add(0, 1), until_release()]),
        (k(1), vec![Step::Add(0, 1), until_release()]),
        (k(2), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            at(10, press(1)),
            at(20, release(0)),
            at(30, press(2)),
            at(40, release(1)),
            at(50, press(2)),
        ],
    );
    assert_eq!(d.state_notes, [1, 0]);
}

#[test]
fn an_add_over_a_base_value() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Write(0, 1)]),
        (k(1), vec![Step::Add(0, 1), until_release()]),
        (k(2), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            at(10, press(1)),
            at(20, release(1)),
            at(30, press(2)),
        ],
    );
    assert_eq!(d.state_notes, [1]);
}

#[test]
fn a_plain_write_under_adds_keeps_them() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Add(0, 2), until_release()]),
        (k(1), vec![Step::Write(0, 1)]),
        (k(2), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            at(10, press(1)),
            at(20, press(2)),
            at(30, release(0)),
            at(40, press(2)),
        ],
    );
    assert_eq!(d.state_notes, [3, 1]);
}

#[test]
fn a_scoped_write_and_adds_union() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Scoped(0, 4), until_release()]),
        (k(1), vec![Step::Add(0, 1), until_release()]),
        (k(2), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(0, press(0)),
            at(10, press(1)),
            at(20, press(2)),
            at(30, release(0)),
            at(40, press(2)),
            at(50, release(1)),
            at(60, press(2)),
        ],
    );
    assert_eq!(d.state_notes, [5, 1, 0]);
}

#[test]
fn a_second_add_replaces_only_its_own() {
    let mut d = Double::new(&[
        (
            k(0),
            vec![
                Step::Add(0, 1),
                Step::Scoped(0, 8),
                Step::Add(1, 2),
                Step::Wait(
                    vec![(
                        On::PressOther { take: false },
                        vec![Step::Add(0, 4), until_release()],
                    )],
                    None,
                ),
            ],
        ),
        (k(1), vec![]),
        (k(2), vec![Step::NoteState(0), Step::NoteState(1)]),
    ]);
    run(
        &mut d,
        0,
        &[at(0, press(0)), at(10, press(1)), at(20, press(2))],
    );
    // Variable 0: the scoped write 8 with the new add 4; the old add 1
    // is gone. Variable 1 keeps its add 2.
    assert_eq!(d.state_notes, [12, 2]);
}

#[test]
fn restart_drops_adds() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Add(0, 1), until_release()]),
        (k(1), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[at(0, press(0)), Row::Restart, at(10, press(1))],
    );
    assert_eq!(d.state_notes, [0]);
}

#[test]
fn base_ignores_adds() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Add(0, 1), until_release()]),
        (k(1), vec![Step::NoteBase(0)]),
    ]);
    run(&mut d, 0, &[at(0, press(0)), at(10, press(1))]);
    assert_eq!(d.state_notes, [0]);
}

#[test]
fn a_two_word_variable_reads_back() {
    let mut vars = Vars::of(&[1, 2], 4);
    let s = vars.state();
    let mut out = [7, 7, 7];
    s.read(1, &mut out);
    assert_eq!(out, [0, 0, 7]);
    assert_eq!(s.base(1), &[0, 0]);
    assert_eq!(s.len(), 2);
}

#[test]
fn adds_unite_as_bits_over_a_write() {
    // Key 0 makes a scoped write of 0b0011 and holds it; key 1 adds
    // 0b0100, then 0b1000 in place of it, and finishes at its release.
    let mut d = Double::new(&[
        (k(0), vec![Step::Scoped(0, 0b0011), until_release()]),
        (
            k(1),
            vec![Step::Add(0, 0b0100), Step::Add(0, 0b1000), until_release()],
        ),
        (k(2), vec![Step::NoteState(0)]),
    ]);
    run(
        &mut d,
        0,
        &[
            at(10, press(0)),
            at(20, press(1)),
            at(30, press(2)),
            at(40, release(1)),
            at(50, press(2)),
        ],
    );
    assert_eq!(d.state_notes, [0b1011, 0b0011]);
}

#[test]
fn the_keymap_is_asked_at_start() {
    let mut d = Double::new(&[(k(0), vec![until_release()])]);
    run(
        &mut d,
        0,
        &[at(10, press(0)), at(20, release(0)), at(30, press(0))],
    );
    assert_eq!(d.keymap_calls, 2);
}
