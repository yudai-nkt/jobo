//! Deferred events (Rules 5.6, 5.7, 5.13): one caller-given slice for
//! the whole run, whose length is the program's deferral capacity.

use crate::behaviors::Event;
use crate::claims::ActId;
use crate::event::{Source, Time};

/// One deferred event, or an unused slot.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeferredSlot {
    owner: ActId,
    event: Option<Event>,
    time: Time,
    /// The replay that let it through (Rule 5.7): it no longer counts as
    /// deferred, and waits to be delivered by that replay.
    released: Option<u32>,
}

/// The deferred events of every activation, in the order they were
/// deferred.
pub(crate) struct Deferred<'s> {
    slots: &'s mut [DeferredSlot],
    len: usize,
    next_tag: u32,
}

impl<'s> Deferred<'s> {
    pub(crate) fn new(slots: &'s mut [DeferredSlot]) -> Self {
        for s in slots.iter_mut() {
            *s = DeferredSlot::default();
        }
        Deferred {
            slots,
            len: 0,
            next_tag: 0,
        }
    }

    /// The deferral capacity *N* (Rule 5.13): half the slots. The other
    /// half holds events let through that wait for their replay, while
    /// the events deferred meanwhile count against *N* again.
    pub(crate) fn capacity(&self) -> usize {
        self.slots.len() / 2
    }

    /// How many events count as deferred: those not let through.
    pub(crate) fn count(&self) -> usize {
        self.live().filter(|s| s.released.is_none()).count()
    }

    fn live(&self) -> impl Iterator<Item = &DeferredSlot> {
        self.slots[..self.len].iter()
    }

    /// `owner` defers `e`, which happened at `time`. The caller checked
    /// the capacity; every slot taken is counted or waits for a replay
    /// that freed one before delivering it.
    pub(crate) fn push(&mut self, owner: ActId, e: Event, time: Time) {
        if self.len == self.slots.len() {
            panic!(
                "the deferred slice is full: it must have two slots per event of the deferral capacity"
            );
        }
        self.slots[self.len] = DeferredSlot {
            owner,
            event: Some(e),
            time,
            released: None,
        };
        self.len += 1;
    }

    /// Lets every event `owner` defers through (Rule 5.7); gives the tag
    /// of this replay, or `None` if it deferred nothing.
    pub(crate) fn release_all(&mut self, owner: ActId) -> Option<u32> {
        let tag = self.next_tag;
        let mut any = false;
        for s in &mut self.slots[..self.len] {
            if s.owner == owner && s.released.is_none() {
                s.released = Some(tag);
                any = true;
            }
        }
        if any {
            self.next_tag = self.next_tag.wrapping_add(1);
            Some(tag)
        } else {
            None
        }
    }

    /// Removes and gives the first event let through by replay `tag`.
    pub(crate) fn take_first(&mut self, tag: u32) -> Option<(Event, Time)> {
        let k = self.slots[..self.len]
            .iter()
            .position(|s| s.released == Some(tag))?;
        let s = self.slots[k];
        self.slots.copy_within(k + 1..self.len, k);
        self.len -= 1;
        self.slots[self.len] = DeferredSlot::default();
        s.event.map(|e| (e, s.time))
    }

    /// Whether `owner` defers a press of `source` (Rule 5.3's
    /// `release(deferred s)`).
    pub(crate) fn has_press(&self, owner: ActId, source: Source) -> bool {
        self.live().any(|s| {
            s.owner == owner && s.released.is_none() && s.event == Some(Event::Press(source))
        })
    }

    /// Whether `owner` defers an event with a timestamp at or before `t`
    /// (Rule 5.8).
    pub(crate) fn defers_by(&self, owner: ActId, t: Time) -> bool {
        self.live()
            .any(|s| s.owner == owner && s.released.is_none() && s.time <= t)
    }

    pub(crate) fn clear(&mut self) {
        for s in &mut self.slots[..self.len] {
            *s = DeferredSlot::default();
        }
        self.len = 0;
    }
}
