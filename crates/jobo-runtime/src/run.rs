//! Steps in timestamp order, and timers (Rules 5.3, 5.4, 5.9).

use crate::behaviors::{Behaviors, Reaction};
use crate::claims::Output;
use crate::event::Time;
use crate::queue::{Cause, Runtime};

impl<B: Behaviors> Runtime<'_, B> {
    /// Expires every timer with a deadline before `to`, one timestamp at
    /// a time, in order.
    pub fn advance(&mut self, to: Time, b: &mut B, out: &mut impl FnMut(Time, Output)) {
        let out: &mut dyn FnMut(Time, Output) = out;
        self.advance_dyn(to, b, out);
    }

    pub(crate) fn advance_dyn(&mut self, to: Time, b: &mut B, out: &mut dyn FnMut(Time, Output)) {
        while !self.ended {
            let next = self.queue[..self.len]
                .iter()
                .filter(|a| a.live && self.is_due(a))
                .filter_map(|a| a.timer)
                .filter(|&t| t < to)
                .min();
            let Some(t) = next else { break };
            self.check_time(t);
            self.expire(t, b, out);
            // `bootloader` or `reset` stops the step: no indicator change
            // of its timestamp is output (Rule 6.9).
            if self.ended {
                break;
            }
            self.finish_timestamp(t, b, out);
        }
    }

    /// Expires the timers with deadline `t`, front of the queue first,
    /// until none is left (a reaction may set one that is due at once).
    pub(crate) fn expire(&mut self, t: Time, b: &mut B, out: &mut dyn FnMut(Time, Output)) {
        while !self.ended {
            let Some(i) = (0..self.len).find(|&i| {
                self.queue[i].live && self.queue[i].timer == Some(t) && self.is_due(&self.queue[i])
            }) else {
                break;
            };
            self.fire(i, t, t, b, out);
            self.compact();
        }
    }

    /// Fires every live timer with a deadline before `before`, earliest
    /// first and front of the queue first among equal deadlines, at step
    /// time `at`: the timers due during a hand-over before an event of
    /// timestamp `before`, or overdue at its end (Rule 5.8).
    pub(crate) fn catch_up(
        &mut self,
        before: Time,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        while !self.ended {
            let next = (0..self.len)
                .filter(|&i| self.queue[i].live && self.is_due(&self.queue[i]))
                .filter_map(|i| self.queue[i].timer.map(|t| (t, i)))
                .filter(|&(t, _)| t < before)
                .min();
            let Some((t, i)) = next else { break };
            self.fire(i, t, at, b, out);
        }
    }

    /// Activation `i`'s timer with deadline `deadline` fires at step time
    /// `at`.
    fn fire(
        &mut self,
        i: usize,
        deadline: Time,
        at: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        self.queue[i].timer = None;
        let id = self.queue[i].id;
        let mut r = Reaction {
            claims: &mut self.claims,
            state: &mut self.state,
            owner: id,
            at,
            // A reaction to a timer has its deadline as event time
            // (Rule 5.9).
            event_time: deadline,
            host: self.host,
            out: &mut *out,
        };
        let ending = b.timeout(id, &mut r);
        self.ended_with(i, ending, Cause::Timer, deadline, at, b, out);
    }

    /// Whether a timer may expire: always in step 1; 4b adds activations
    /// behind a pending one (Rule 5.8).
    pub(crate) fn is_due(&self, _a: &crate::queue::ActivationSlot) -> bool {
        true
    }

    /// Records that processing reached timestamp `t`; time never goes
    /// back.
    pub(crate) fn check_time(&mut self, t: Time) {
        if let Some(now) = self.now
            && t < now
        {
            panic!("time went back: the runtime was given an earlier timestamp");
        }
        self.now = Some(t);
    }

    /// The end of a timestamp: each indicator whose binding's value
    /// differs from the last one output changes, in index order, after
    /// the report changes (Rule 4.25).
    pub(crate) fn finish_timestamp(
        &mut self,
        t: Time,
        b: &mut B,
        out: &mut dyn FnMut(Time, Output),
    ) {
        for index in 0..self.indicators {
            let on = b.indicator(index, &self.host, &self.state);
            let bit = 1u64 << index;
            if on != (self.lit & bit != 0) {
                self.lit ^= bit;
                out(t, Output::Indicator { index, on });
            }
        }
    }
}
