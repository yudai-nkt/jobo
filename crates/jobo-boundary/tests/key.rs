//! A key's debounce (Rules 4.11, 4.12) and keys held at the start of a
//! run (Rule 4.16). Scans every 1000 µs.

use jobo_boundary::{Change, KeyState};
use jobo_bytecode::{Debounce, KeySetting, Mode};

fn setting(press: Mode, release: Mode) -> KeySetting {
    KeySetting {
        press: Debounce {
            mode: press,
            duration: 5000,
        },
        release: Debounce {
            mode: release,
            duration: 5000,
        },
    }
}

/// The changes of reading `rows` (time, closed) in turn.
fn changes(key: &mut KeyState, rows: &[(u64, bool)]) -> Vec<Change> {
    rows.iter()
        .filter_map(|&(t, closed)| key.read(t, closed))
        .collect()
}

/// Every scan from `from` to `to` (inclusive), reading `closed`.
fn hold(from: u64, to: u64, closed: bool) -> Vec<(u64, bool)> {
    (from / 1000..=to / 1000)
        .map(|i| (i * 1000, closed))
        .collect()
}

#[test]
fn eager_press_is_stamped_when_first_seen() {
    let mut k = KeyState::new(setting(Mode::Eager, Mode::Eager));
    let rows = [
        (0, false),
        (3000, true),
        (4000, false),
        (7000, true),
        (8000, true),
        (9000, false),
    ];
    assert_eq!(
        changes(&mut k, &rows),
        [Change::Press(3000), Change::Release(9000)]
    );
}

#[test]
fn deferred_press_keeps_its_first_time() {
    let mut k = KeyState::new(setting(Mode::Deferred, Mode::Eager));
    assert_eq!(
        changes(&mut k, &[(0, false), (3000, true), (4000, false)]),
        []
    );
    assert_eq!(k.pending(), Some(3000));
    assert_eq!(changes(&mut k, &hold(5000, 7000, true)), []);
    assert_eq!(k.pending(), Some(3000));
    assert_eq!(changes(&mut k, &[(8000, true)]), [Change::Press(3000)]);
    assert_eq!(k.pending(), None);
}

#[test]
fn a_glitch_is_dropped() {
    let mut k = KeyState::new(setting(Mode::Deferred, Mode::Eager));
    let mut rows = vec![(0, false), (3000, true)];
    rows.extend(hold(4000, 8000, false));
    assert_eq!(changes(&mut k, &rows), []);
    assert_eq!(k.pending(), None);
}

#[test]
fn a_key_held_at_the_start_is_silent_until_released() {
    // TV 4.25's K0: closed when the run starts.
    let mut k = KeyState::new(setting(Mode::Eager, Mode::Eager));
    let mut rows = hold(0, 59000, true);
    rows.extend(hold(60000, 99000, false));
    rows.extend(hold(100000, 149000, true));
    rows.push((150000, false));
    assert_eq!(
        changes(&mut k, &rows),
        [Change::Press(100000), Change::Release(150000)]
    );
}

#[test]
fn a_held_key_bouncing_on_release_stays_silent() {
    let mut k = KeyState::new(setting(Mode::Eager, Mode::Eager));
    let mut rows = vec![(0, true), (1000, false), (2000, true), (3000, false)];
    rows.extend(hold(4000, 20000, false));
    assert_eq!(changes(&mut k, &rows), []);
}

#[test]
fn a_held_key_released_with_deferred_debounce_stays_silent() {
    let mut k = KeyState::new(setting(Mode::Eager, Mode::Deferred));
    let mut rows = vec![(0, true), (1000, false), (2000, true)];
    rows.extend(hold(3000, 20000, false));
    rows.push((21000, true));
    assert_eq!(changes(&mut k, &rows), [Change::Press(21000)]);
}

#[test]
fn undo_gives_the_change_again() {
    let mut k = KeyState::new(setting(Mode::Eager, Mode::Eager));
    assert_eq!(
        changes(&mut k, &[(0, false), (3000, true)]),
        [Change::Press(3000)]
    );
    k.undo();
    assert_eq!(k.read(4000, true), Some(Change::Press(4000)));
}

#[test]
fn a_zero_duration_accepts_at_once() {
    let zero = Debounce {
        mode: Mode::Deferred,
        duration: 0,
    };
    let mut k = KeyState::new(KeySetting {
        press: zero,
        release: zero,
    });
    let rows = [(0, false), (1000, true), (2000, false)];
    assert_eq!(
        changes(&mut k, &rows),
        [Change::Press(1000), Change::Release(2000)]
    );
}
