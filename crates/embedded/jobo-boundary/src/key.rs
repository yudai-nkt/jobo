//! One key's debounce (Rules 4.11, 4.12) and Rule 4.16's keys held at
//! the start of a run.
//!
//! *Eager* debounce accepts a change at the scan that first sees it and
//! then ignores the switch for the duration. *Deferred* debounce reads
//! the switch again a duration after the scan that first saw the change
//! (ch. 4, Concepts): readings in between are not looked at, since the
//! contacts may still bounce then. Either way the change is stamped
//! with the time it was first seen, within a scan period of the first
//! contact (Rule 4.12).

use jobo_bytecode::{KeySetting, Mode};
use jobo_runtime::Time;

/// A change of a key that debouncing accepted, with its timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Press(Time),
    Release(Time),
}

#[derive(Debug, Clone, Copy, Default)]
struct Inner {
    /// Whether the switch counts as closed; `None` before the first
    /// reading of the run.
    closed: Option<bool>,
    /// Held since the start of the run and not yet released: its
    /// release makes no event (Rule 4.16).
    silent: bool,
    /// Readings before this time are ignored (eager debounce).
    quiet_until: Time,
    /// When a change waiting in deferred debounce was first seen.
    pending: Option<Time>,
}

impl Inner {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub(crate) const EMPTY: Inner = Inner {
        closed: None,
        silent: false,
        quiet_until: 0,
        pending: None,
    };
}

/// One key's debounce state.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyState {
    setting: KeySetting,
    now: Inner,
    /// The state before the last reading, for [`KeyState::undo`].
    before: Inner,
}

impl KeyState {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub const EMPTY: KeyState = KeyState {
        setting: KeySetting::EMPTY,
        now: Inner::EMPTY,
        before: Inner::EMPTY,
    };
}

impl KeyState {
    pub fn new(setting: KeySetting) -> KeyState {
        KeyState {
            setting,
            ..KeyState::default()
        }
    }

    /// Reads the switch at scan time `now`; gives the change accepted,
    /// if any. The run's first reading only takes the switch's state.
    pub fn read(&mut self, now: Time, closed: bool) -> Option<Change> {
        self.before = self.now;
        let s = &mut self.now;
        let Some(was) = s.closed else {
            s.closed = Some(closed);
            s.silent = closed;
            return None;
        };
        let debounce = if was {
            self.setting.release
        } else {
            self.setting.press
        };
        let first = match s.pending {
            Some(first) => {
                if now < first.saturating_add(debounce.duration) {
                    return None;
                }
                s.pending = None;
                if closed == was {
                    return None; // noise
                }
                first
            }
            None => {
                if now < s.quiet_until || closed == was {
                    return None;
                }
                match debounce.mode {
                    Mode::Eager => {
                        s.quiet_until = now.saturating_add(debounce.duration);
                    }
                    Mode::Deferred if debounce.duration > 0 => {
                        s.pending = Some(now);
                        return None;
                    }
                    Mode::Deferred => {}
                }
                now
            }
        };
        s.closed = Some(closed);
        if s.silent {
            // The release of a key held at the start (Rule 4.16).
            s.silent = false;
            return None;
        }
        Some(if closed {
            Change::Press(first)
        } else {
            Change::Release(first)
        })
    }

    /// When a change waiting in deferred debounce was first seen.
    pub fn pending(&self) -> Option<Time> {
        self.now.pending
    }

    /// Takes back the last reading, so that its change is seen again at
    /// the next one.
    pub fn undo(&mut self) {
        self.now = self.before;
    }
}
