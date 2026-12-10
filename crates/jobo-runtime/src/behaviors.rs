//! The behavior interface (design §5.2): what the runtime asks of the
//! side that runs behaviors' code. The runtime decides every order; the
//! behavior side matches outcomes and guards (Rule 5.3) and never sees
//! other activations.

use crate::claims::{ActId, Claims, Item, Output};
use crate::event::{HostEvent, Source, Time};
use crate::host::HostState;

/// An event as an activation sees it: a press or release of an input
/// source (an encoder step is both, Rule 3.9), or a host event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Press(Source),
    Release(Source),
    Host(HostEvent),
}

/// What an activation did with an event offered to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// It was not waiting for the event (Rule 5.3); nothing happened.
    NotWaiting,
    /// It reacted. `took` matters for a press only (Rule 5.5).
    Reacted { took: bool, ending: Ending },
}

/// How a reaction ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// At a wait; `timeout` is its `after(d)`, a duration that the
    /// runtime counts from the event time (Rule 5.9).
    Wait {
        timeout: Option<Time>,
    },
    Finish,
    Bootloader,
    Reset,
}

/// What a reaction may do while it runs: change its activation's claims
/// (Rule 3.13). Each change takes effect at once, at the step time.
pub struct Reaction<'r, 's> {
    pub(crate) claims: &'r mut Claims<'s>,
    pub(crate) owner: ActId,
    pub(crate) at: Time,
    pub(crate) event_time: Time,
    pub(crate) host: HostState,
    pub(crate) out: &'r mut dyn FnMut(Time, Output),
}

impl Reaction<'_, '_> {
    pub fn claim(&mut self, item: Item) {
        self.claims.begin(self.owner, item, self.at, self.out);
    }

    pub fn end(&mut self, item: Item) {
        self.claims.end(self.owner, item, self.at, self.out);
    }

    pub fn tap(&mut self, item: Item) {
        self.claims.tap(self.owner, item, self.at, self.out);
    }

    /// The event time of this reaction (Rule 5.9).
    pub fn event_time(&self) -> Time {
        self.event_time
    }

    /// Host state, which a behavior reads as an effect (Rule 4.24).
    pub fn host(&self) -> HostState {
        self.host
    }
}

/// The side that runs behaviors' code: in milestone 1, the IR
/// interpreter (plan 5); in tests, a double.
pub trait Behaviors {
    /// A behavior, as the keymap gives it; it is moved to `start`.
    type Behavior;

    /// Applies the keymap to a press of `source` (Rule 3.9), with the
    /// host state as it is then (a keymap may read `host.x`, Rule 6.5).
    fn keymap(&mut self, source: Source, host: &HostState) -> Self::Behavior;

    /// Starts `b` as activation `act`; `first` is the press that started
    /// it, which is its first event.
    fn start(&mut self, act: ActId, b: Self::Behavior, first: &Event, r: &mut Reaction) -> Ending;

    /// Offers `e` to `act`, which is waiting.
    fn offer(&mut self, act: ActId, e: &Event, r: &mut Reaction) -> Offer;

    /// Ends `act`'s wait by its timeout.
    fn timeout(&mut self, act: ActId, r: &mut Reaction) -> Ending;

    /// Evaluates indicator `index`'s binding (Rule 4.25).
    fn indicator(&mut self, index: u16, host: &HostState) -> bool;
}
