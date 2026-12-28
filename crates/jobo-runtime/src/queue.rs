//! The activation queue and delivery along it (Rules 3.9, 5.2, 5.5,
//! 5.12).

use core::marker::PhantomData;

use crate::behaviors::{Behaviors, Ending, Event, Offer, Reaction, Start};
use crate::claims::{ActId, ClaimSlot, Claims, Output};
use crate::defer::{Deferred, DeferredSlot};
use crate::event::{HostEvent, Input, Source, Time};
use crate::host::HostState;
use crate::order::order;
use crate::state::State;

/// One running activation, or an unused slot.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActivationSlot {
    pub(crate) id: ActId,
    /// Its timer's deadline (Rule 5.3).
    pub(crate) timer: Option<Time>,
    pub(crate) live: bool,
    /// The input source whose press started it; none for a resident.
    pub(crate) source: Option<Source>,
    /// The time of its most recent press of its own source (Rule 5.10).
    pub(crate) pressed: Time,
    /// It is in a deferring wait (Rule 5.6).
    pub(crate) deferring: bool,
    /// Its place in start order, which compacting the queue keeps: a
    /// delivery holds a place by it, not by an index (Rule 5.2).
    pub(crate) seq: u32,
}

impl ActivationSlot {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub const EMPTY: ActivationSlot = ActivationSlot {
        id: ActId(0),
        timer: None,
        live: false,
        source: None,
        pressed: 0,
        deferring: false,
        seq: 0,
    };
}

/// What a reaction was reacting to, for what follows its ending.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Cause {
    /// The press that started the activation.
    Start,
    /// An event offered to it, and whether it took it.
    Event { e: Event, took: bool },
    /// Its timer.
    Timer,
    /// `full`, instead of deferring `e`; `reacted` if it had reacted to
    /// `e` first (Rule 5.13).
    Full { e: Event, reacted: bool },
}

/// The runtime of one run, over caller-given storage.
pub struct Runtime<'s, B: Behaviors> {
    pub(crate) indicators: u16,
    /// The indicators' values last output, one bit each (Rule 4.25).
    pub(crate) lit: u64,
    pub(crate) host: HostState,
    /// The queue, in the order activations started (Rule 5.2): the first
    /// `len` slots.
    pub(crate) queue: &'s mut [ActivationSlot],
    pub(crate) len: usize,
    pub(crate) claims: Claims<'s>,
    pub(crate) deferred: Deferred<'s>,
    pub(crate) state: State<'s>,
    /// `bootloader` or `reset` ended the run (Rule 6.9).
    pub(crate) ended: bool,
    /// The latest timestamp processed.
    pub(crate) now: Option<Time>,
    /// The `seq` of the next activation to start; 0 is the front.
    pub(crate) next_seq: u32,
    pub(crate) behaviors: PhantomData<fn(&mut B)>,
}

impl<'s, B: Behaviors> Runtime<'s, B> {
    /// A run of a keyboard with `indicators` indicators, at its start,
    /// over the caller's storage. `capacity` is the program's deferral
    /// capacity *N* (Rule 5.13); `deferred` has the slots
    /// [`crate::deferred_slots`] gives for it.
    pub fn new(
        indicators: u16,
        activations: &'s mut [ActivationSlot],
        claims: &'s mut [ClaimSlot],
        deferred: &'s mut [DeferredSlot],
        capacity: u32,
        state: State<'s>,
    ) -> Self {
        if indicators > 64 {
            panic!("more than 64 indicators: the runtime keeps their values in one word");
        }
        for a in activations.iter_mut() {
            *a = ActivationSlot::default();
        }
        Runtime {
            indicators,
            lit: 0,
            host: HostState::default(),
            queue: activations,
            len: 0,
            claims: Claims::new(claims),
            deferred: Deferred::new(deferred, capacity),
            state,
            ended: false,
            now: None,
            next_seq: 1,
            behaviors: PhantomData,
        }
    }

    /// Processes the input events with timestamp `at`, given in the
    /// order they arrived.
    pub fn process(
        &mut self,
        at: Time,
        batch: &mut [Input],
        b: &mut B,
        out: &mut impl FnMut(Time, Output),
    ) {
        let out: &mut dyn FnMut(Time, Output) = out;
        if self.ended {
            return;
        }
        // Timers due before `at` first, then this timestamp: its inputs,
        // then its timers (Rule 5.4).
        self.advance_dyn(at, b, out);
        if self.ended {
            return;
        }
        if let Some(now) = self.now
            && at <= now
        {
            panic!("time went back: inputs were given at a timestamp already processed");
        }
        self.check_time(at);
        order(batch);
        for input in batch.iter() {
            match *input {
                Input::Press(k) => self.deliver(Event::Press(Source::Key(k)), 0, at, at, b, out),
                Input::Release(k) => {
                    self.deliver(Event::Release(Source::Key(k)), 0, at, at, b, out)
                }
                Input::Step(e, d) => {
                    // Two consecutive events, with nothing between (Rule 3.9).
                    let s = Source::Step(e, d);
                    self.deliver(Event::Press(s), 0, at, at, b, out);
                    if !self.ended {
                        self.deliver(Event::Release(s), 0, at, at, b, out);
                    }
                }
                Input::Host(h) => {
                    // Host state first, then delivery (Rule 4.24).
                    match h {
                        HostEvent::Led(l, on) => {
                            let bit = 1 << l as u8;
                            self.host.leds = if on {
                                self.host.leds | bit
                            } else {
                                self.host.leds & !bit
                            };
                        }
                        HostEvent::Suspend => self.host.suspended = true,
                        HostEvent::Resume => self.host.suspended = false,
                    }
                    self.deliver(Event::Host(h), 0, at, at, b, out)
                }
            }
            if self.ended {
                return;
            }
            // A step ends: finished activations leave the queue.
            self.compact();
        }
        self.expire(at, b, out);
        if !self.ended {
            self.finish_timestamp(at, b, out);
        }
    }

    /// A reaction of activation `owner` to something of `event_time`, at
    /// step time `at`.
    pub(crate) fn reaction<'r>(
        &'r mut self,
        owner: ActId,
        event_time: Time,
        at: Time,
        out: &'r mut dyn FnMut(Time, Output),
    ) -> Reaction<'r, 's> {
        Reaction {
            claims: &mut self.claims,
            state: &mut self.state,
            deferred: &self.deferred,
            owner,
            at,
            event_time,
            host: self.host,
            out,
        }
    }

    /// The index of the first activation whose place is `seq` or later.
    pub(crate) fn first_from(&self, seq: u32) -> usize {
        (0..self.len)
            .find(|&i| self.queue[i].seq >= seq)
            .unwrap_or(self.len)
    }

    /// Delivers `e`, which happened at `event_time`, along the queue from
    /// the place `from` (a `seq`; 0 is the front) at step time `at` (Rule
    /// 5.5); a press that passes the last activation starts a new one
    /// (Rule 3.9).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn deliver(
        &mut self,
        e: Event,
        from: u32,
        event_time: Time,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        // A reaction may start activations, which can compact the queue:
        // the walk goes by place, and finds its index again after each.
        let mut i = self.first_from(from);
        while i < self.len {
            let seq = self.queue[i].seq;
            if !self.queue[i].live {
                i = self.first_from(seq + 1);
                continue;
            }
            let id = self.queue[i].id;
            // Step 1: it reacts if it is waiting for `e`.
            let mut r = self.reaction(id, event_time, at, out);
            let reacted = match b.offer(id, &e, &mut r) {
                Offer::Reacted { took, ending } => {
                    let became = matches!(ending, Ending::Become { .. });
                    self.ended_with(i, ending, Cause::Event { e, took }, event_time, at, b, out);
                    // A hand-over delivered `e` on from here (Rule 5.5,
                    // step 3).
                    if self.ended || became {
                        return;
                    }
                    if took && matches!(e, Event::Press(_)) {
                        return;
                    }
                    true
                }
                Offer::NotWaiting => false,
            };
            // Step 2: in a deferring wait, it keeps `e`, or receives
            // `full` if the capacity is reached (Rules 5.6, 5.13).
            let j = self.first_from(seq);
            if j < self.len
                && self.queue[j].seq == seq
                && self.queue[j].live
                && self.queue[j].deferring
            {
                if self.deferred.count() < self.deferred.capacity() {
                    self.deferred.push(id, e, event_time);
                    return;
                }
                let mut r = self.reaction(id, event_time, at, out);
                let ending = b.full(id, &mut r);
                if matches!(
                    ending,
                    Ending::Wait {
                        deferring: true,
                        ..
                    }
                ) {
                    panic!("the reaction to `full` stayed in a deferring wait (Rule 5.13)");
                }
                let became = matches!(ending, Ending::Become { .. });
                self.ended_with(
                    j,
                    ending,
                    Cause::Full { e, reacted },
                    event_time,
                    at,
                    b,
                    out,
                );
                // A successor that had not seen `e` was handed it;
                // otherwise `e` goes on behind (Rules 5.13, 5.5 step 3).
                if self.ended || (became && !reacted) {
                    return;
                }
            }
            // Step 3: `e` passes.
            i = self.first_from(seq + 1);
        }
        if let Event::Press(s) = e {
            let i = self.push(s, event_time);
            let id = self.queue[i].id;
            let mut r = self.reaction(id, event_time, at, out);
            let ending = b.start(id, Start::Keymap, &e, &mut r);
            self.ended_with(i, ending, Cause::Start, event_time, at, b, out);
        }
    }

    /// Applies how activation `i`'s reaction to `cause` ended.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ended_with(
        &mut self,
        i: usize,
        ending: Ending,
        cause: Cause,
        event_time: Time,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        let slot = &mut self.queue[i];
        let id = slot.id;
        let was_deferring = slot.deferring;
        // A press of its own source that it reacted to, taken or not, is
        // its most recent press (Rule 5.10).
        if let Cause::Event {
            e: Event::Press(s), ..
        } = cause
            && Some(s) == slot.source
        {
            slot.pressed = event_time;
        }
        match ending {
            Ending::Wait { timeout, deferring } => {
                slot.timer = timeout.map(|d| event_time.saturating_add(d));
                slot.deferring = deferring;
                // A wait that does not defer lets its events through,
                // behind it (Rules 5.6, 5.7).
                if was_deferring && !deferring {
                    let behind = slot.seq + 1;
                    self.replay(id, behind, event_time, at, b, out);
                }
            }
            Ending::Finish => {
                // Its remaining claims end as one change (Rule 5.12).
                let behind = slot.seq + 1;
                slot.live = false;
                slot.timer = None;
                slot.deferring = false;
                self.claims.end_all(id, at, out);
                // Then its scoped writes, all at once (Rule 6.7), and only
                // then its deferred events go on (Rule 5.7).
                self.state.end(id);
                if was_deferring {
                    self.replay(id, behind, event_time, at, b, out);
                }
            }
            Ending::Become { tap } => {
                // The event it reacted to goes on to the successor, unless
                // it took it or it is the press the successor starts from
                // (the start press, or for `become` its own press), or the
                // made-up release of `become tap` stands for it (Rule 5.10).
                // After `full`, only an event it had not reacted to
                // (Rule 5.13).
                let own = |x: Source| Some(x) == slot.source;
                let handed = match cause {
                    Cause::Event { e, took: false } => {
                        let stood_for = match e {
                            Event::Press(s) => !tap && own(s),
                            Event::Release(s) => tap && own(s),
                            Event::Host(_) => false,
                        };
                        (!stood_for).then_some(e)
                    }
                    Cause::Full { e, reacted: false } => Some(e),
                    _ => None,
                };
                slot.deferring = false;
                self.hand_over(i, tap, handed, event_time, at, b, out);
            }
            Ending::Bootloader => {
                out(at, Output::Bootloader);
                self.ended = true;
            }
            Ending::Reset => {
                out(at, Output::Reset);
                self.ended = true;
            }
        }
    }

    /// `owner` stops deferring in a reaction with event time `event_time`:
    /// its deferred events are delivered from the place `from`, in the
    /// order they were deferred, each with its own timestamp, at step
    /// time `at`; timers due before each fire first, and those due before
    /// `event_time` by the end (Rules 5.7, 5.8). Within an enclosing
    /// replay, later timers are left to it.
    #[allow(clippy::too_many_arguments)]
    fn replay(
        &mut self,
        owner: ActId,
        from: u32,
        event_time: Time,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        let Some(tag) = self.deferred.release_all(owner) else {
            return;
        };
        self.replay_tag(tag, from, at, b, out);
        if !self.ended {
            self.catch_up(event_time, at, b, out);
        }
    }

    fn replay_tag(
        &mut self,
        tag: u32,
        from: u32,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        while !self.ended {
            let Some((e, t)) = self.deferred.take_first(tag) else {
                break;
            };
            self.catch_up(t, at, b, out);
            if self.ended {
                break;
            }
            self.deliver(e, from, t, at, b, out);
        }
    }

    /// Activation `i`'s code became another behavior in a reaction with
    /// event time `event_time`, at step time `at` (Rule 5.10). Its claims
    /// end, then its scoped writes (Rule 6.7); the successor starts in its
    /// place, from its most recent press (`become`) or from a press at
    /// `event_time` (`become tap`), and is handed the made-up release,
    /// then the events the activation deferred, then `handed`, each
    /// delivered on from its position (Rule 5.5) with its own timestamp.
    /// Timers due before a handed event fire before it, and those overdue
    /// at `at` by the end (Rule 5.8).
    #[allow(clippy::too_many_arguments)]
    fn hand_over(
        &mut self,
        i: usize,
        tap: bool,
        handed: Option<Event>,
        event_time: Time,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        let slot = self.queue[i];
        let seq = slot.seq;
        let Some(source) = slot.source else {
            panic!("`become` in a resident activation: residents are not implemented");
        };
        self.queue[i].timer = None;
        self.claims.end_all(slot.id, at, out);
        self.state.end(slot.id);
        // Its deferred events no longer count, before the successor
        // starts and may defer in turn (Rule 5.7).
        let deferred = self.deferred.release_all(slot.id);
        let first_time = if tap {
            self.queue[i].pressed = event_time;
            event_time
        } else {
            slot.pressed
        };
        let first = Event::Press(source);
        let mut r = self.reaction(slot.id, first_time, at, out);
        let ending = b.start(slot.id, Start::Successor, &first, &mut r);
        self.ended_with(i, ending, Cause::Start, first_time, at, b, out);
        if tap && !self.ended {
            self.catch_up(event_time, at, b, out);
            if !self.ended {
                self.deliver(Event::Release(source), seq, event_time, at, b, out);
            }
        }
        if let Some(tag) = deferred {
            self.replay_tag(tag, seq, at, b, out);
        }
        if let Some(e) = handed
            && !self.ended
        {
            self.catch_up(event_time, at, b, out);
            if !self.ended {
                self.deliver(e, seq, event_time, at, b, out);
            }
        }
        if !self.ended {
            self.catch_up(event_time, at, b, out);
        }
    }

    /// A new activation for a press of `source` at `at`, at the back of
    /// the queue, with the smallest id not in use.
    fn push(&mut self, source: Source, at: Time) -> usize {
        if self.len == self.queue.len() {
            // Slots of activations that finished in this step.
            self.compact();
        }
        if self.len == self.queue.len() {
            panic!("the activations slice is full: the program's activation bound is too small");
        }
        let used = &self.queue[..self.len];
        let id = (0..self.queue.len() as u16)
            .find(|&n| !used.iter().any(|a| a.live && a.id.0 == n))
            .unwrap_or(0);
        let i = self.len;
        self.queue[i] = ActivationSlot {
            id: ActId(id),
            timer: None,
            live: true,
            source: Some(source),
            pressed: at,
            deferring: false,
            seq: self.next_seq,
        };
        self.next_seq = self.next_seq.wrapping_add(1);
        self.len += 1;
        i
    }

    /// Begins a new run after `reset` (Rule 6.9): no activation, no
    /// claim, host state and indicators cleared, time from 0 again.
    pub fn restart(&mut self) {
        for a in self.queue.iter_mut() {
            *a = ActivationSlot::default();
        }
        self.len = 0;
        self.claims.clear();
        self.deferred.clear();
        self.state.clear();
        self.host = HostState::default();
        self.lit = 0;
        self.ended = false;
        self.now = None;
        self.next_seq = 1;
    }

    /// Removes finished activations, keeping the order of the others.
    pub(crate) fn compact(&mut self) {
        let mut kept = 0;
        for i in 0..self.len {
            if self.queue[i].live {
                self.queue[kept] = self.queue[i];
                kept += 1;
            }
        }
        for slot in &mut self.queue[kept..self.len] {
            *slot = ActivationSlot::default();
        }
        self.len = kept;
    }
}
