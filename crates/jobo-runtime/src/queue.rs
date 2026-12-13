//! The activation queue and delivery along it (Rules 3.9, 5.2, 5.5,
//! 5.12).

use core::marker::PhantomData;

use crate::behaviors::{Behaviors, Ending, Event, Offer, Reaction};
use crate::claims::{ActId, ClaimSlot, Claims, Output};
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
    pub(crate) state: State<'s, B::Value>,
    /// `bootloader` or `reset` ended the run (Rule 6.9).
    pub(crate) ended: bool,
    /// The latest timestamp processed.
    pub(crate) now: Option<Time>,
    pub(crate) behaviors: PhantomData<fn(&mut B)>,
}

impl<'s, B: Behaviors> Runtime<'s, B> {
    /// A run of a keyboard with `indicators` indicators, at its start,
    /// over the caller's storage.
    pub fn new(
        indicators: u16,
        activations: &'s mut [ActivationSlot],
        claims: &'s mut [ClaimSlot],
        state: State<'s, B::Value>,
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
            state,
            ended: false,
            now: None,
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
                Input::Press(k) => self.deliver(Event::Press(Source::Key(k)), 0, at, b, out),
                Input::Release(k) => self.deliver(Event::Release(Source::Key(k)), 0, at, b, out),
                Input::Step(e, d) => {
                    // Two consecutive events, with nothing between (Rule 3.9).
                    let s = Source::Step(e, d);
                    self.deliver(Event::Press(s), 0, at, b, out);
                    if !self.ended {
                        self.deliver(Event::Release(s), 0, at, b, out);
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
                    self.deliver(Event::Host(h), 0, at, b, out)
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

    /// Delivers `e` along the queue from position `from` (Rule 5.5); a
    /// press that passes the last activation starts a new one (Rule 3.9).
    pub(crate) fn deliver(
        &mut self,
        e: Event,
        from: usize,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        let mut taken = false;
        // The length is read on each pass, and finished activations stay
        // in place until the step ends, so positions do not shift while
        // an event walks the queue (4b replays from inside a delivery).
        let mut i = from;
        while i < self.len {
            if !self.queue[i].live {
                i += 1;
                continue;
            }
            let id = self.queue[i].id;
            let mut r = Reaction {
                claims: &mut self.claims,
                state: &mut self.state,
                owner: id,
                at,
                event_time: at,
                host: self.host,
                out: &mut *out,
            };
            if let Offer::Reacted { took, ending } = b.offer(id, &e, &mut r) {
                self.ended_with(i, ending, at, at, out);
                if self.ended {
                    return;
                }
                if took && matches!(e, Event::Press(_)) {
                    taken = true;
                    break;
                }
            }
            i += 1;
        }
        if let (Event::Press(s), false) = (e, taken) {
            let behavior = b.keymap(s, &self.host, &self.state);
            let i = self.push();
            let id = self.queue[i].id;
            let mut r = Reaction {
                claims: &mut self.claims,
                state: &mut self.state,
                owner: id,
                at,
                event_time: at,
                host: self.host,
                out: &mut *out,
            };
            let ending = b.start(id, behavior, &e, &mut r);
            self.ended_with(i, ending, at, at, out);
        }
    }

    /// Applies how activation `i`'s reaction ended.
    pub(crate) fn ended_with(
        &mut self,
        i: usize,
        ending: Ending,
        event_time: Time,
        at: Time,
        out: &mut dyn FnMut(Time, Output),
    ) {
        let slot = &mut self.queue[i];
        match ending {
            Ending::Wait { timeout } => slot.timer = timeout.map(|d| event_time.saturating_add(d)),
            Ending::Finish => {
                // Its remaining claims end as one change (Rule 5.12).
                slot.live = false;
                slot.timer = None;
                let id = slot.id;
                self.claims.end_all(id, at, out);
                // Then its scoped writes, all at once (Rule 6.7).
                self.state.end(id);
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

    /// A new activation, at the back of the queue, with the smallest id
    /// not in use.
    fn push(&mut self) -> usize {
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
        };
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
        self.state.clear();
        self.host = HostState::default();
        self.lit = 0;
        self.ended = false;
        self.now = None;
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
