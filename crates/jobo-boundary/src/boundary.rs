//! The boundary: input events held until nothing earlier can still
//! arrive, then handed to the runtime one timestamp at a time, in
//! timestamp order (Rule 4.13); late events re-stamped.
//!
//! **The horizon.** At physical time *now*, nothing stamped at or before
//! *H* can still arrive, where *H* is the least of *now*, 1 µs before
//! the first change still waiting in deferred debounce (it will be
//! stamped with the time it was first seen), and *now* − *L* when events
//! can come over a link. [`Boundary::release`] hands every held event
//! up to *H*; the caller then lets the runtime's timers up to *H*
//! expire, so that a timer waits for the events before it as Rule 4.13
//! says. Arrivals at a time are given before the release at that time.
//!
//! **Storage.** Held events lie within *L* plus a scan of the horizon,
//! and each scan adds a bounded number of them (the per-scan budget), so
//! [`held_capacity`] slots suffice. If the store is full all the same, a
//! key's change is taken back and seen again at the next scan,
//! [`Boundary::host`] and [`Boundary::arrive`] return `false`, and an
//! encoder step is lost (as Rule 4.15 allows beyond the reported speed).
//! A slot is kept free for each key whose change waits in deferred
//! debounce, so that its change always fits once confirmed: otherwise it
//! would hold the horizon back with no way for the store to empty.
//! Nothing panics, and no key change is lost.

use jobo_bytecode::Bytecode;
use jobo_runtime::{Encoder, HostEvent, Input, Key, Time};

use crate::encoder::EncoderState;
use crate::key::{Change, KeyState};

/// The most steps of each encoder one scan takes; further steps in that
/// scan are lost, as Rule 4.15 allows beyond the reported speed.
pub const STEPS_PER_SCAN: usize = 4;
/// The most host events one scan takes.
pub const HOST_PER_SCAN: usize = 4;
/// The most events one scan takes from a link.
pub const ARRIVALS_PER_SCAN: usize = 16;

/// The most inputs one scan holds: each key's change (Rule 4.14),
/// [`STEPS_PER_SCAN`] per encoder (Rule 4.15), [`HOST_PER_SCAN`], and
/// [`ARRIVALS_PER_SCAN`] from a link.
fn held_per_scan(keys: u16, encoders: u16, link: bool) -> usize {
    keys as usize
        + encoders as usize * STEPS_PER_SCAN
        + HOST_PER_SCAN
        + if link { ARRIVALS_PER_SCAN } else { 0 }
}

/// The most events the runtime is offered for one scan's inputs, which
/// bound the events of one timestamp and so the burst (Rule 7.23): as
/// [`held_per_scan`], but an encoder step is two, a press and a release
/// (Rule 4.15), and so may be an input from a link.
pub fn events_per_scan(keys: u16, encoders: u16, link: bool) -> usize {
    keys as usize
        + encoders as usize * 2 * STEPS_PER_SCAN
        + HOST_PER_SCAN
        + if link { 2 * ARRIVALS_PER_SCAN } else { 0 }
}

/// The held events a boundary needs room for: the per-scan budget times
/// the scans in *L* plus one.
pub fn held_capacity(
    keys: u16,
    encoders: u16,
    latency: Time,
    scan_period: Time,
    link: bool,
) -> usize {
    let budget = held_per_scan(keys, encoders, link);
    let scans = latency.div_ceil(scan_period.max(1)).saturating_add(1);
    budget.saturating_mul(usize::try_from(scans).unwrap_or(usize::MAX))
}

/// The storage of held events: their timestamps and the events, kept in
/// timestamp order, so that one timestamp's events are one slice.
pub struct Held<'s> {
    pub stamps: &'s mut [Time],
    pub inputs: &'s mut [Input],
}

/// The input boundary over the caller's storage.
pub struct Boundary<'s> {
    latency: Time,
    link: bool,
    keys: &'s mut [KeyState],
    encoders: &'s mut [EncoderState],
    held: Held<'s>,
    len: usize,
    /// The latest `now` given.
    now: Option<Time>,
    /// The horizon last released.
    done: Option<Time>,
    /// The last timestamp a late event was given.
    restamped: Option<Time>,
    /// This scan's steps, host events and link events.
    steps: usize,
    hosts: usize,
    arrivals: usize,
}

impl<'s> Boundary<'s> {
    /// A boundary with delivery bound `latency`, events over a link if
    /// `link`, and the given states and storage.
    pub fn new(
        latency: Time,
        link: bool,
        keys: &'s mut [KeyState],
        encoders: &'s mut [EncoderState],
        held: Held<'s>,
    ) -> Boundary<'s> {
        Boundary {
            latency,
            link,
            keys,
            encoders,
            held,
            len: 0,
            now: None,
            done: None,
            restamped: None,
            steps: 0,
            hosts: 0,
            arrivals: 0,
        }
    }

    /// A boundary set up from `code`'s Hardware section; `None` if the
    /// section does not read or a slice is shorter than it needs.
    pub fn from_bytecode(
        code: &Bytecode<'_>,
        link: bool,
        keys: &'s mut [KeyState],
        encoders: &'s mut [EncoderState],
        held: Held<'s>,
    ) -> Option<Boundary<'s>> {
        let info = code.info()?;
        let timing = code.timing()?;
        let need = held_capacity(
            info.keys,
            info.encoders,
            timing.latency,
            timing.scan_period,
            link,
        );
        if held.stamps.len() < need || held.inputs.len() < need {
            return None;
        }
        let keys = keys.get_mut(..info.keys as usize)?;
        for (k, state) in keys.iter_mut().enumerate() {
            *state = KeyState::new(code.key_setting(k as u32)?);
        }
        let encoders = encoders.get_mut(..info.encoders as usize)?;
        for (e, state) in encoders.iter_mut().enumerate() {
            *state = EncoderState::new(code.encoder_setting(e as u32)?);
        }
        Some(Boundary::new(timing.latency, link, keys, encoders, held))
    }

    /// Whether `now` does not go back; records it.
    fn at(&mut self, now: Time) -> bool {
        if self.now.is_some_and(|n| now < n) {
            return false;
        }
        self.now = Some(now);
        true
    }

    fn room(&self) -> usize {
        self.held.stamps.len().min(self.held.inputs.len())
    }

    /// The keys whose change waits in deferred debounce: each has a slot
    /// kept for it.
    fn waiting(&self) -> usize {
        self.keys.iter().filter(|k| k.pending().is_some()).count()
    }

    /// Whether one more event fits besides the slots kept for `kept`
    /// waiting keys.
    fn fits(&self, kept: usize) -> bool {
        self.len.saturating_add(kept) < self.room()
    }

    /// Holds `input` at `stamp`, after every held event at or before
    /// it; a stamp already released moves to just after it. `false` if
    /// it does not fit besides the slots kept for `kept` waiting keys.
    fn hold(&mut self, stamp: Time, input: Input, kept: usize) -> bool {
        if !self.fits(kept) {
            return false;
        }
        let stamp = match self.done {
            Some(d) if stamp <= d => d.saturating_add(1),
            _ => stamp,
        };
        let at = self.held.stamps[..self.len].partition_point(|&t| t <= stamp);
        self.held.stamps.copy_within(at..self.len, at + 1);
        self.held.inputs.copy_within(at..self.len, at + 1);
        self.held.stamps[at] = stamp;
        self.held.inputs[at] = input;
        self.len += 1;
        true
    }

    /// Reads every key at scan time `now`, in declaration order, and
    /// starts a new scan's budget.
    pub fn scan(&mut self, now: Time, closed: &mut dyn FnMut(u16) -> bool) {
        if !self.at(now) {
            return;
        }
        (self.steps, self.hosts, self.arrivals) = (0, 0, 0);
        for k in 0..self.keys.len() {
            let was_waiting = self.keys[k].pending().is_some();
            // The slots kept for the other waiting keys.
            let others = self.waiting() - was_waiting as usize;
            let Some(change) = self.keys[k].read(now, closed(k as u16)) else {
                // A change that starts to wait needs a slot kept for it.
                if !was_waiting && self.keys[k].pending().is_some() && !self.fits(others) {
                    self.keys[k].undo();
                }
                continue;
            };
            let key = Key(k as u16);
            let (stamp, input) = match change {
                Change::Press(t) => (t, Input::Press(key)),
                Change::Release(t) => (t, Input::Release(key)),
            };
            // A confirmed change takes the slot kept for it.
            if !self.hold(stamp, input, others) {
                self.keys[k].undo();
            }
        }
    }

    /// Reads encoder `encoder`'s phases at `now`; it may be read several
    /// times in a scan, each step stamped `now`.
    pub fn phases(&mut self, now: Time, encoder: u16, a: bool, b: bool) {
        if !self.at(now) {
            return;
        }
        let Some(state) = self.encoders.get_mut(encoder as usize) else {
            return;
        };
        let Some(dir) = state.read(a, b) else {
            return;
        };
        let kept = self.waiting();
        if self.steps < self.encoders.len() * STEPS_PER_SCAN
            && self.hold(now, Input::Step(Encoder(encoder), dir), kept)
        {
            self.steps += 1;
        }
    }

    /// A host event that arrived at `now` (Rule 4.12); `false` if this
    /// scan takes no more, and the caller gives it again at the next.
    pub fn host(&mut self, now: Time, event: HostEvent) -> bool {
        let kept = self.waiting();
        if !self.at(now) || self.hosts >= HOST_PER_SCAN || !self.hold(now, Input::Host(event), kept)
        {
            return false;
        }
        self.hosts += 1;
        true
    }

    /// An event stamped `stamp` elsewhere that arrived at `now`, as over
    /// a link. Late if it arrived after `stamp` + *L*, or its timestamp
    /// was already released: it is then given the later of `now` − *L*
    /// and 1 µs after the latest timestamp released or given to a late
    /// event (Rule 4.13). The caller gives a link's events in their
    /// original order. `false` if this scan takes no more.
    pub fn arrive(&mut self, now: Time, stamp: Time, input: Input) -> bool {
        let kept = self.waiting();
        if !self.at(now) || self.arrivals >= ARRIVALS_PER_SCAN || !self.fits(kept) {
            return false;
        }
        let late =
            now > stamp.saturating_add(self.latency) || self.done.is_some_and(|d| stamp <= d);
        let stamp = if late {
            let floor = match (self.done, self.restamped) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            let after = floor.map_or(0, |f| f.saturating_add(1));
            let t = now.saturating_sub(self.latency).max(after);
            self.restamped = Some(t);
            t
        } else {
            stamp
        };
        self.arrivals += 1;
        self.hold(stamp, input, kept)
    }

    /// The horizon at `now`, if there is one yet.
    fn horizon(&self, now: Time) -> Option<Time> {
        let mut h = Some(now);
        for k in self.keys.iter() {
            if let Some(first) = k.pending() {
                h = h.min(first.checked_sub(1));
            }
        }
        if self.link {
            h = h.min(now.checked_sub(self.latency));
        }
        match (h, self.done) {
            (Some(h), Some(d)) => Some(h.max(d)),
            (h, d) => h.or(d),
        }
    }

    /// Hands `sink` every held batch stamped at or before the horizon,
    /// earliest first, each in the order it arrived; gives the horizon,
    /// which never decreases, or `None` while there is none yet.
    pub fn release(&mut self, now: Time, sink: &mut dyn FnMut(Time, &mut [Input])) -> Option<Time> {
        if !self.at(now) {
            return self.done;
        }
        let h = self.horizon(now)?;
        let mut from = 0;
        while from < self.len && self.held.stamps[from] <= h {
            let t = self.held.stamps[from];
            let to = from + self.held.stamps[from..self.len].partition_point(|&s| s == t);
            sink(t, &mut self.held.inputs[from..to]);
            from = to;
        }
        self.held.stamps.copy_within(from..self.len, 0);
        self.held.inputs.copy_within(from..self.len, 0);
        self.len -= from;
        self.done = Some(h);
        Some(h)
    }
}
