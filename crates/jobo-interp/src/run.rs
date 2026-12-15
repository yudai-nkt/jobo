//! The behavior side of the runtime's interface: one frame per
//! activation, resumed from its block (design §5.2).

use std::collections::HashMap;

use jobo_ir::{BehaviorValue, Outcome, OutputItem, Program, Subject, Term, Value};
use jobo_runtime::{
    ActId, Behaviors, Ending, Event, HostEvent, HostLed, HostState, Item, Offer, Reaction, Source,
    Start, State,
};

use crate::eval::{Act, Env, View, Words, call_with, item_of, state_words};
use crate::fault::{Fault, First};

/// The interpreter of one program.
pub struct Interp<'p> {
    program: &'p Program,
    frames: HashMap<u16, Frame>,
    /// What each activation's code became, until the runtime asks for it
    /// (Rule 5.10).
    successors: HashMap<u16, BehaviorValue>,
    /// The first fault of the run: ill-formed IR.
    fault: First,
}

struct Frame {
    kind: Kind,
    locals: Vec<Value>,
    /// The activation's own input source, by index.
    source: u16,
    /// The block it waits in.
    block: u32,
}

enum Kind {
    /// A declared behavior, by index.
    Decl(u32),
    /// Rule 3.7's behavior for an output item: it holds the item until
    /// its press is released.
    Hold(OutputItem),
}

impl<'p> Interp<'p> {
    pub fn new(program: &'p Program) -> Self {
        Interp {
            program,
            frames: HashMap::new(),
            successors: HashMap::new(),
            fault: First::default(),
        }
    }

    /// Forgets every activation, for a new run after `reset` (Rule 6.9).
    /// A fault found earlier is kept. Defensive today: a new activation's
    /// start replaces any frame of its number, and a successor is taken
    /// in the reaction that made it, so nothing of the old run is read.
    pub fn restart(&mut self) {
        self.frames.clear();
        self.successors.clear();
    }

    /// The first fault of the run, if the IR turned out ill-formed.
    pub fn fault(&self) -> Option<Fault> {
        self.fault.get()
    }

    /// Runs `act`'s frame from block `block` until a wait or the end.
    fn run(
        &mut self,
        act: ActId,
        mut block: u32,
        r: &mut Reaction<'_, '_>,
        took: &mut bool,
    ) -> Ending {
        let program = self.program;
        let Some(frame) = self.frames.get_mut(&act.0) else {
            return Ending::Finish;
        };
        let Kind::Decl(id) = frame.kind else {
            return Ending::Finish;
        };
        let behavior = &program.behaviors[id as usize];
        let host = r.host();
        let mut acting = Acting {
            r,
            program,
            took: false,
        };
        let mut env = Env {
            program,
            locals: &mut frame.locals,
            host,
            source: Some(frame.source),
            fault: &self.fault,
            act: Some(&mut acting),
            view: None,
        };
        let mut successor = None;
        // `return` in a behavior ends it (Rule 5.12): at the top of a
        // block the lowering makes it `Term::Finish`; nested in an
        // expression it is a `Flow::Return` from evaluation.
        let ending = 'run: loop {
            let Some(b) = behavior.blocks.get(block as usize) else {
                env.fail(Fault::Callable);
                break Ending::Finish;
            };
            for s in &b.stmts {
                if env.stmt(s).is_err() {
                    break 'run Ending::Finish;
                }
            }
            match &b.term {
                Term::Goto(next) => block = *next,
                Term::If(c, t, o) => {
                    block = match env.cond(c) {
                        Ok(true) => *t,
                        Ok(false) => *o,
                        Err(_) => break Ending::Finish,
                    }
                }
                Term::Match(head, arms) => {
                    let Ok(v) = env.eval(head) else {
                        break Ending::Finish;
                    };
                    let mut next = None;
                    for (pat, guard, target) in arms {
                        if env.matches(pat, &v) {
                            let pass = match guard {
                                Some(g) => match env.cond(g) {
                                    Ok(pass) => pass,
                                    Err(_) => break 'run Ending::Finish,
                                },
                                None => true,
                            };
                            if pass {
                                next = Some(*target);
                                break;
                            }
                        }
                    }
                    match next {
                        Some(n) => block = n,
                        None => break Ending::Finish,
                    }
                }
                Term::Wait {
                    timeout, deferring, ..
                } => {
                    let deferring = *deferring;
                    let timeout = match timeout {
                        Some(t) => match env.eval(&t.duration) {
                            Ok(Value::Duration(us)) => Some(us),
                            Ok(_) => {
                                env.fail(Fault::Operand);
                                None
                            }
                            Err(_) => break Ending::Finish,
                        },
                        None => None,
                    };
                    *took |= acting.took;
                    frame.block = block;
                    return Ending::Wait { timeout, deferring };
                }
                Term::Finish => break Ending::Finish,
                Term::Become { tap, target } => match env.eval(target) {
                    Ok(Value::Behavior(b)) => {
                        successor = Some(b);
                        break Ending::Become { tap: *tap };
                    }
                    Ok(_) => {
                        env.fail(Fault::NotBehavior);
                        break Ending::Finish;
                    }
                    Err(_) => break Ending::Finish,
                },
                Term::Bootloader => break Ending::Bootloader,
                Term::Reset => break Ending::Reset,
            }
        };
        *took |= acting.took;
        self.frames.remove(&act.0);
        if let Some(b) = successor {
            self.successors.insert(act.0, b);
        }
        ending
    }
}

/// The activation's side of a reaction, as the code sees it.
struct Acting<'x, 'r, 's> {
    r: &'x mut Reaction<'r, 's>,
    program: &'x Program,
    /// `take` ran (Rule 5.5).
    took: bool,
}

impl Act for Acting<'_, '_, '_> {
    fn claim(&mut self, item: Item) {
        self.r.claim(item);
    }

    fn end(&mut self, item: Item) {
        self.r.end(item);
    }

    fn tap(&mut self, item: Item) {
        self.r.tap(item);
    }

    fn take(&mut self) {
        self.took = true;
    }

    fn read(&self, var: u32) -> Value {
        Words {
            program: self.program,
            state: self.r.state(),
        }
        .read(var)
    }

    fn base(&self, var: u32) -> Value {
        Words {
            program: self.program,
            state: self.r.state(),
        }
        .base(var)
    }

    fn write(&mut self, var: u32, v: Value) {
        self.r.write(var, &state_words(self.program, var, &v));
    }

    fn scoped(&mut self, var: u32, v: Value) {
        self.r.scoped(var, &state_words(self.program, var, &v));
    }

    fn add(&mut self, var: u32, v: Value) {
        self.r.add(var, &state_words(self.program, var, &v));
    }
}

impl Interp<'_> {
    /// Applies the keymap to a press of `source`.
    fn keymap(&mut self, source: Source, host: &HostState, state: &State<'_>) -> BehaviorValue {
        let index = source.index(self.program.keys);
        let view = Words {
            program: self.program,
            state,
        };
        match call_with(
            self.program,
            self.program.keymap,
            vec![Value::Source(index)],
            *host,
            &self.fault,
            None,
            Some(&view),
        ) {
            Value::Behavior(b) => b,
            // An accepted program's keymap gives a behavior: anything
            // else is ill-formed IR. The stand-in finishes at once.
            _ => {
                self.fault.record(Fault::NotBehavior);
                BehaviorValue::Decl {
                    id: u32::MAX,
                    args: Vec::new(),
                }
            }
        }
    }
}

impl Behaviors for Interp<'_> {
    fn start(
        &mut self,
        act: ActId,
        from: Start,
        first: &Event,
        r: &mut Reaction<'_, '_>,
    ) -> Ending {
        let Event::Press(source) = *first else {
            return Ending::Finish;
        };
        let b = match from {
            Start::Keymap => {
                let host = r.host();
                self.keymap(source, &host, r.state())
            }
            Start::Successor => self.successor(act),
        };
        let source = source.index(self.program.keys);
        match b {
            BehaviorValue::Hold(item) => {
                if let Some(i) = item_of(&Value::Output(item)) {
                    r.claim(i);
                }
                self.frames.insert(
                    act.0,
                    Frame {
                        kind: Kind::Hold(item),
                        locals: Vec::new(),
                        source,
                        block: 0,
                    },
                );
                Ending::Wait {
                    timeout: None,
                    deferring: false,
                }
            }
            BehaviorValue::Bootloader => Ending::Bootloader,
            BehaviorValue::Reset => Ending::Reset,
            BehaviorValue::Decl { id, args } => {
                let Some(behavior) = self.program.behaviors.get(id as usize) else {
                    self.fault.record(Fault::Callable);
                    return Ending::Finish;
                };
                let mut locals = vec![Value::Unit; (behavior.locals as usize).max(args.len())];
                for (i, a) in args.into_iter().enumerate() {
                    locals[i] = a;
                }
                let entry = behavior.entry;
                self.frames.insert(
                    act.0,
                    Frame {
                        kind: Kind::Decl(id),
                        locals,
                        source,
                        block: entry,
                    },
                );
                let mut took = false;
                self.run(act, entry, r, &mut took)
            }
        }
    }

    fn offer(&mut self, act: ActId, e: &Event, r: &mut Reaction<'_, '_>) -> Offer {
        let program = self.program;
        let keys = program.keys;
        let Some(frame) = self.frames.get_mut(&act.0) else {
            return Offer::NotWaiting;
        };
        let own = frame.source;
        let id = match frame.kind {
            Kind::Hold(item) => {
                // Rule 3.7: the claim ends at the release of its press.
                return match *e {
                    Event::Release(s) if s.index(keys) == own => {
                        if let Some(i) = item_of(&Value::Output(item)) {
                            r.end(i);
                        }
                        self.frames.remove(&act.0);
                        Offer::Reacted {
                            took: false,
                            ending: Ending::Finish,
                        }
                    }
                    _ => Offer::NotWaiting,
                };
            }
            Kind::Decl(id) => id,
        };
        let behavior = &program.behaviors[id as usize];
        let Some(Term::Wait { outcomes, .. }) =
            behavior.blocks.get(frame.block as usize).map(|b| &b.term)
        else {
            return Offer::NotWaiting;
        };
        let words = Words {
            program,
            state: r.state(),
        };
        let mut env = Env {
            program,
            locals: &mut frame.locals,
            host: r.host(),
            source: Some(own),
            fault: &self.fault,
            act: None,
            view: Some(&words),
        };
        let mut target = None;
        for arm in outcomes {
            let hit = match (&arm.outcome, e) {
                (Outcome::Press(subject), Event::Press(raw))
                | (Outcome::Release(subject), Event::Release(raw)) => {
                    let s = raw.index(keys);
                    match subject {
                        Subject::SelfSource => s == own,
                        Subject::Other(p) => {
                            s != own && p.as_ref().is_none_or(|p| env.matches(p, &Value::Source(s)))
                        }
                        Subject::Source(p) => env.matches(p, &Value::Source(s)),
                        // A release whose press this activation defers
                        // (Rule 5.3).
                        Subject::Deferred(p) => {
                            matches!(e, Event::Release(_))
                                && r.deferred_press(*raw)
                                && p.as_ref().is_none_or(|p| env.matches(p, &Value::Source(s)))
                        }
                    }
                }
                (Outcome::Led(l, state), Event::Host(HostEvent::Led(led, on))) => {
                    led_index(*led) == *l && state.is_none_or(|st| st == *on)
                }
                (Outcome::Suspend, Event::Host(HostEvent::Suspend))
                | (Outcome::Resume, Event::Host(HostEvent::Resume)) => true,
                _ => false,
            };
            let pass = hit
                && match &arm.guard {
                    Some(g) => matches!(env.cond(g), Ok(true)),
                    None => true,
                };
            if pass {
                target = Some(arm.block);
                break;
            }
        }
        let Some(block) = target else {
            return Offer::NotWaiting;
        };
        let mut took = false;
        let ending = self.run(act, block, r, &mut took);
        Offer::Reacted {
            took: took && matches!(e, Event::Press(_)),
            ending,
        }
    }

    fn timeout(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending {
        let program = self.program;
        let Some(frame) = self.frames.get(&act.0) else {
            return Ending::Finish;
        };
        let Kind::Decl(id) = frame.kind else {
            return Ending::Wait {
                timeout: None,
                deferring: false,
            };
        };
        let Some(Term::Wait {
            timeout: Some(t), ..
        }) = program.behaviors[id as usize]
            .blocks
            .get(frame.block as usize)
            .map(|b| &b.term)
        else {
            self.frames.remove(&act.0);
            return Ending::Finish;
        };
        let block = t.block;
        if let Some(g) = &t.guard {
            let frame = self
                .frames
                .get_mut(&act.0)
                .expect("the frame looked up above");
            let words = Words {
                program,
                state: r.state(),
            };
            let mut env = Env {
                program,
                locals: &mut frame.locals,
                host: r.host(),
                source: Some(frame.source),
                fault: &self.fault,
                act: None,
                view: Some(&words),
            };
            // A false guard: the timeout does not end the wait (Rule 5.3).
            if !matches!(env.cond(g), Ok(true)) {
                let deferring = matches!(
                    program.behaviors[id as usize].blocks[frame.block as usize].term,
                    Term::Wait {
                        deferring: true,
                        ..
                    }
                );
                return Ending::Wait {
                    timeout: None,
                    deferring,
                };
            }
        }
        let mut took = false;
        self.run(act, block, r, &mut took)
    }

    fn full(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending {
        let program = self.program;
        let Some(frame) = self.frames.get_mut(&act.0) else {
            return Ending::Finish;
        };
        let target = match frame.kind {
            Kind::Decl(id) => match program.behaviors[id as usize]
                .blocks
                .get(frame.block as usize)
                .map(|b| &b.term)
            {
                Some(Term::Wait { outcomes, .. }) => {
                    let words = Words {
                        program,
                        state: r.state(),
                    };
                    let mut env = Env {
                        program,
                        locals: &mut frame.locals,
                        host: r.host(),
                        source: Some(frame.source),
                        fault: &self.fault,
                        act: None,
                        view: Some(&words),
                    };
                    outcomes
                        .iter()
                        .filter(|arm| arm.outcome == Outcome::Full)
                        .find(|arm| match &arm.guard {
                            Some(g) => matches!(env.cond(g), Ok(true)),
                            None => true,
                        })
                        .map(|arm| arm.block)
                }
                _ => None,
            },
            Kind::Hold(_) => None,
        };
        // A deferring wait has a `full` outcome that leaves it (Rule
        // 5.13): anything else is ill-formed IR.
        let Some(block) = target else {
            self.fault.record(Fault::Callable);
            self.frames.remove(&act.0);
            return Ending::Finish;
        };
        let mut took = false;
        self.run(act, block, r, &mut took)
    }

    fn indicator(&mut self, index: u16, host: &HostState, state: &State<'_>) -> bool {
        let view = Words {
            program: self.program,
            state,
        };
        let Some(binding) = self.program.bindings.get(index as usize) else {
            return false;
        };
        let mut locals = vec![Value::Unit; binding.locals as usize];
        let mut env = Env {
            program: self.program,
            locals: &mut locals,
            host: *host,
            source: None,
            fault: &self.fault,
            act: None,
            view: Some(&view),
        };
        matches!(env.cond(&binding.body), Ok(true))
    }
}

fn led_index(l: HostLed) -> u8 {
    l as u8
}

impl Interp<'_> {
    /// What `act`'s code became.
    fn successor(&mut self, act: ActId) -> BehaviorValue {
        self.successors.remove(&act.0).unwrap_or_else(|| {
            // The runtime asks only after `Ending::Become`, which `run`
            // returns with a successor: anything else is a broken
            // contract. The stand-in finishes at once.
            self.fault.record(Fault::NotBehavior);
            BehaviorValue::Decl {
                id: u32::MAX,
                args: Vec::new(),
            }
        })
    }
}
