//! A test double for behaviors: each behavior is a small script.
#![allow(dead_code)]

use std::collections::HashMap;

use jobo_runtime::{
    ActId, Behaviors, Ending, Event, HostEvent, HostState, Item, Offer, Reaction, ScopedSlot,
    Source, Start, State, Time,
};

/// One step of a script.
#[derive(Debug, Clone)]
pub enum Step {
    Claim(Item),
    End(Item),
    Tap(Item),
    /// Waits for the first outcome that occurs; its branch is the rest
    /// of the behavior (an empty one finishes). The timeout is the
    /// `After` branch's duration.
    Wait(Vec<(On, Vec<Step>)>, Option<Time>),
    /// The same, as a deferring wait (Rule 5.6).
    Defer(Vec<(On, Vec<Step>)>, Option<Time>),
    Finish,
    Bootloader,
    Reset,
    /// Records the host state as the reaction sees it.
    Note,
    /// Sets [`FLAG`], which an indicator binding can read.
    SetFlag,
    /// A plain write of a variable.
    Write(u32, u8),
    /// A scoped write of a variable.
    Scoped(u32, u8),
    /// A scoped add to a variable, a set kept as bits.
    Add(u32, u8),
    /// Records what a variable reads, into `state_notes`.
    NoteState(u32),
    /// Records a variable's base value, into `state_notes`.
    NoteBase(u32),
    /// Becomes the behavior whose script is `to`'s (Rule 5.10); `tap`
    /// for `become tap`.
    Become {
        tap: bool,
        to: Source,
    },
    /// Records the reaction's event time, into `times`.
    NoteTime,
}

/// The double's state values: each variable is one word, of which the
/// double uses the low byte.
pub type V = u8;

/// Storage for `n` one-word shared state variables that start at 0,
/// with `slots` slots for scoped writes and adds.
pub struct Vars {
    offsets: Vec<u32>,
    initial: Vec<u32>,
    base: Vec<u32>,
    scoped: Vec<ScopedSlot>,
    values: Vec<u32>,
}

impl Vars {
    pub fn new(n: u32, slots: usize) -> Vars {
        Vars::of(&vec![1; n as usize], slots)
    }

    /// Variables of `widths` words each.
    pub fn of(widths: &[u32], slots: usize) -> Vars {
        let mut offsets = vec![0];
        for w in widths {
            offsets.push(offsets.last().unwrap() + w);
        }
        let words = *offsets.last().unwrap() as usize;
        let widest = widths.iter().copied().max().unwrap_or(0) as usize;
        Vars {
            offsets,
            initial: vec![0; words],
            base: vec![0; words],
            scoped: vec![ScopedSlot::default(); slots],
            values: vec![0; slots * widest],
        }
    }

    pub fn state(&mut self) -> State<'_> {
        State::new(
            &self.offsets,
            &self.initial,
            &mut self.base,
            &mut self.scoped,
            &mut self.values,
        )
    }
}

/// What one-word variable `var` reads.
pub fn read(s: &State<'_>, var: u32) -> V {
    let mut w = [0];
    s.read(var, &mut w);
    w[0] as V
}

/// A flag a script can set and an indicator binding read.
pub static FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An outcome of a wait (Rule 5.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum On {
    /// Its own press, taken.
    PressSelf,
    /// Its own press, not taken.
    PressSelfKept,
    ReleaseSelf,
    PressOther {
        take: bool,
    },
    ReleaseOther,
    Press(Source),
    Release(Source),
    Host(HostEvent),
    After,
    /// `full` (Rule 5.13).
    Full,
    /// A release whose press it defers (Rule 5.3).
    ReleaseDeferred,
}

struct Frame {
    source: Source,
    waiting: Vec<(On, Vec<Step>)>,
}

/// The keymap (scripts by source), the running frames, and a record of
/// what the runtime asked.
#[derive(Default)]
pub struct Double {
    pub scripts: HashMap<Source, Vec<Step>>,
    pub indicators: Vec<fn(&HostState) -> bool>,
    /// Bindings of the indicators after those of `indicators`, which
    /// read shared state.
    pub state_bindings: Vec<fn(&State<'_>) -> bool>,
    /// What `NoteState` recorded.
    pub state_notes: Vec<V>,
    /// A variable the keymap records on each call, into `keymap_notes`.
    pub keymap_reads: Option<u32>,
    pub keymap_notes: Vec<V>,
    pub keymap_calls: usize,
    pub starts: Vec<u16>,
    pub notes: Vec<HostState>,
    /// What `NoteTime` recorded.
    pub times: Vec<Time>,
    /// Every event offered or given as a first event, by activation.
    pub seen: Vec<(u16, Event)>,
    frames: HashMap<u16, Frame>,
    successors: HashMap<u16, Source>,
}

impl Double {
    pub fn new(scripts: &[(Source, Vec<Step>)]) -> Self {
        Double {
            scripts: scripts.iter().cloned().collect(),
            ..Double::default()
        }
    }

    /// Runs `steps` for `act` until a wait or the end.
    fn run(&mut self, act: ActId, steps: Vec<Step>, r: &mut Reaction<'_, '_>) -> Ending {
        for s in steps {
            match s {
                Step::Claim(i) => r.claim(i),
                Step::End(i) => r.end(i),
                Step::Tap(i) => r.tap(i),
                Step::Wait(branches, timeout) => {
                    self.frames.get_mut(&act.0).expect("a live frame").waiting = branches;
                    return Ending::Wait {
                        timeout,
                        deferring: false,
                    };
                }
                Step::Defer(branches, timeout) => {
                    self.frames.get_mut(&act.0).expect("a live frame").waiting = branches;
                    return Ending::Wait {
                        timeout,
                        deferring: true,
                    };
                }
                Step::Finish => break,
                Step::Bootloader => return Ending::Bootloader,
                Step::Reset => return Ending::Reset,
                Step::Note => self.notes.push(r.host()),
                Step::SetFlag => FLAG.store(true, std::sync::atomic::Ordering::SeqCst),
                Step::Write(var, v) => r.write(var, &[v as u32]),
                Step::Scoped(var, v) => r.scoped(var, &[v as u32]),
                Step::Add(var, v) => r.add(var, &[v as u32]),
                Step::NoteState(var) => self.state_notes.push(read(r.state(), var)),
                Step::NoteBase(var) => self.state_notes.push(r.base(var)[0] as V),
                Step::Become { tap, to } => {
                    self.frames.remove(&act.0);
                    self.successors.insert(act.0, to);
                    return Ending::Become { tap };
                }
                Step::NoteTime => self.times.push(r.event_time()),
            }
        }
        self.frames.remove(&act.0);
        Ending::Finish
    }
}

fn matches(on: On, own: Source, e: &Event) -> bool {
    match (on, e) {
        (On::PressSelf | On::PressSelfKept, Event::Press(s))
        | (On::ReleaseSelf, Event::Release(s)) => *s == own,
        (On::PressOther { .. }, Event::Press(s)) | (On::ReleaseOther, Event::Release(s)) => {
            *s != own
        }
        (On::Press(x), Event::Press(s)) | (On::Release(x), Event::Release(s)) => *s == x,
        (On::Host(h), Event::Host(g)) => h == *g,
        _ => false,
    }
}

impl Behaviors for Double {
    fn start(
        &mut self,
        act: ActId,
        from: Start,
        first: &Event,
        r: &mut Reaction<'_, '_>,
    ) -> Ending {
        let Event::Press(source) = *first else {
            panic!("an activation starts with a press");
        };
        let b = match from {
            Start::Keymap => {
                self.keymap_calls += 1;
                if let Some(var) = self.keymap_reads {
                    self.keymap_notes.push(read(r.state(), var));
                }
                source
            }
            Start::Successor => self
                .successors
                .remove(&act.0)
                .expect("a successor after `become`"),
        };
        self.starts.push(act.0);
        self.seen.push((act.0, *first));
        self.frames.insert(
            act.0,
            Frame {
                source,
                waiting: Vec::new(),
            },
        );
        let script = self.scripts.get(&b).cloned().unwrap_or_default();
        self.run(act, script, r)
    }

    fn offer(&mut self, act: ActId, e: &Event, r: &mut Reaction<'_, '_>) -> Offer {
        let frame = self
            .frames
            .get(&act.0)
            .expect("only a live activation is offered events");
        let own = frame.source;
        self.seen.push((act.0, *e));
        let Some((on, branch)) = frame
            .waiting
            .iter()
            .find(|(on, _)| match (on, e) {
                (On::ReleaseDeferred, Event::Release(s)) => r.deferred_press(*s),
                _ => matches(*on, own, e),
            })
            .cloned()
        else {
            return Offer::NotWaiting;
        };
        let took = matches!(on, On::PressSelf | On::PressOther { take: true });
        let ending = self.run(act, branch, r);
        Offer::Reacted { took, ending }
    }

    fn timeout(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending {
        let frame = self
            .frames
            .get(&act.0)
            .expect("only a live activation times out");
        let branch = frame
            .waiting
            .iter()
            .find(|(on, _)| *on == On::After)
            .map(|(_, b)| b.clone())
            .expect("a timeout has an After branch");
        self.run(act, branch, r)
    }

    fn full(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending {
        let frame = self
            .frames
            .get(&act.0)
            .expect("only a live activation receives `full`");
        let branch = frame
            .waiting
            .iter()
            .find(|(on, _)| *on == On::Full)
            .map(|(_, b)| b.clone())
            .expect("a deferring wait has a Full branch");
        self.run(act, branch, r)
    }

    fn indicator(&mut self, index: u16, host: &HostState, state: &State<'_>) -> bool {
        let i = index as usize;
        match self.indicators.get(i) {
            Some(f) => f(host),
            None => self.state_bindings[i - self.indicators.len()](state),
        }
    }
}
