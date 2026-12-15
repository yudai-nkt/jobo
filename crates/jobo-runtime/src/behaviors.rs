//! The behavior interface (design §5.2): what the runtime asks of the
//! side that runs behaviors' code. The runtime decides every order; the
//! behavior side matches outcomes and guards (Rule 5.3) and never sees
//! other activations.

use crate::claims::{ActId, Claims, Item, Output};
use crate::defer::Deferred;
use crate::event::{HostEvent, Source, Time};
use crate::host::HostState;
use crate::state::State;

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
    /// runtime counts from the event time (Rule 5.9); `deferring` for
    /// `match await deferring` (Rule 5.6).
    Wait {
        timeout: Option<Time>,
        deferring: bool,
    },
    Finish,
    /// `become` (or `become tap`, `tap: true`): the code ended by
    /// handing over to another behavior, which the runtime asks for with
    /// [`Behaviors::successor`] (Rule 5.10).
    Become {
        tap: bool,
    },
    Bootloader,
    Reset,
}

/// What a reaction may do while it runs: change its activation's claims
/// (Rule 3.13), and read and write shared state (Rules 3.6, 6.7). Each
/// change takes effect at once, at the step time.
pub struct Reaction<'r, 's> {
    pub(crate) claims: &'r mut Claims<'s>,
    pub(crate) state: &'r mut State<'s>,
    pub(crate) deferred: &'r Deferred<'s>,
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

    /// Writes what `var` reads now into `out` (Rules 6.7, 8.8).
    pub fn read(&self, var: u32, out: &mut [u32]) {
        self.state.read(var, out)
    }

    /// The base value of `var` (Rule 6.7).
    pub fn base(&self, var: u32) -> &[u32] {
        self.state.base(var)
    }

    /// Shared state as it is now, to read.
    pub fn state(&self) -> &State<'_> {
        self.state
    }

    /// A plain write of `var`.
    pub fn write(&mut self, var: u32, v: &[u32]) {
        self.state.write(var, v);
    }

    /// A scoped write of `var`, owned by this reaction's activation
    /// until it finishes.
    pub fn scoped(&mut self, var: u32, v: &[u32]) {
        self.state.scoped(self.owner, var, v);
    }

    /// A scoped add to `var`, owned by this reaction's activation until
    /// it finishes; it replaces the activation's earlier add to `var`
    /// (Rule 8.8).
    pub fn add(&mut self, var: u32, v: &[u32]) {
        self.state.add(self.owner, var, v);
    }

    /// Whether this activation defers a press of `source`: a release of
    /// it is `release(deferred …)` (Rule 5.3).
    pub fn deferred_press(&self, source: Source) -> bool {
        self.deferred.has_press(self.owner, source)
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

/// Where the behavior an activation starts with comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// The keymap, applied to the source of the first press (Rule 3.9),
    /// with the host state and shared state as they are then: the
    /// language gives them to the keymap (Rules 3.8, 6.5).
    Keymap,
    /// What the activation's code became, after a reaction ended in
    /// [`Ending::Become`] (Rule 5.10): it starts in the activation's
    /// place.
    Successor,
}

/// The side that runs behaviors' code: the interpreter (`jobo-interp`);
/// in tests, a double. It keeps behavior values itself: the runtime
/// says only where the behavior to start comes from.
pub trait Behaviors {
    /// Starts activation `act` with the behavior `from` gives; `first`
    /// is the press that started it, which is its first event.
    fn start(&mut self, act: ActId, from: Start, first: &Event, r: &mut Reaction<'_, '_>)
    -> Ending;

    /// Offers `e` to `act`, which is waiting.
    fn offer(&mut self, act: ActId, e: &Event, r: &mut Reaction<'_, '_>) -> Offer;

    /// Gives `act`, in a deferring wait, the outcome `full` (Rule 5.13).
    fn full(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending;

    /// Ends `act`'s wait by its timeout.
    fn timeout(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending;

    /// Evaluates indicator `index`'s binding (Rule 4.25).
    fn indicator(&mut self, index: u16, host: &HostState, state: &State<'_>) -> bool;
}
