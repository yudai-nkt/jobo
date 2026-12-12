//! The behavior side of the runtime's interface: one frame per
//! activation, resumed from its block (design §5.2).

use std::collections::HashMap;

use jobo_ir::{BehaviorValue, Outcome, OutputItem, Program, Stmt, Subject, Term, Value};
use jobo_runtime::{
    ActId, Behaviors, Ending, Event, HostEvent, HostLed, HostState, Item, Offer, Reaction, Source,
};

use crate::eval::{Env, call_with, normal};
use crate::fault::{Fault, First};

/// The interpreter of one program.
pub struct Interp<'p> {
    program: &'p Program,
    frames: HashMap<u16, Frame>,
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
            fault: First::default(),
        }
    }

    /// The first fault of the run, if the IR turned out ill-formed.
    pub fn fault(&self) -> Option<Fault> {
        self.fault.get()
    }

    /// Runs `act`'s frame from block `block` until a wait or the end.
    fn run(&mut self, act: ActId, mut block: u32, r: &mut Reaction, took: &mut bool) -> Ending {
        let program = self.program;
        let Some(frame) = self.frames.get_mut(&act.0) else {
            return Ending::Finish;
        };
        let Kind::Decl(id) = frame.kind else {
            return Ending::Finish;
        };
        let behavior = &program.behaviors[id as usize];
        let mut env = Env {
            program,
            locals: &mut frame.locals,
            host: r.host(),
            source: Some(frame.source),
            fault: &self.fault,
        };
        // `return` in a behavior ends it (Rule 5.12): at the top of a
        // block the lowering makes it `Term::Finish`; nested in an
        // expression it is a `Flow::Return` from evaluation.
        let ending = 'run: loop {
            let Some(b) = behavior.blocks.get(block as usize) else {
                env.fail(Fault::Callable);
                break Ending::Finish;
            };
            for s in &b.stmts {
                match s {
                    Stmt::Claim(e) | Stmt::End(e) => {
                        let Ok(v) = env.eval(e) else {
                            break 'run Ending::Finish;
                        };
                        match (item_of(&v), s) {
                            (Some(item), Stmt::Claim(_)) => r.claim(item),
                            (Some(item), _) => r.end(item),
                            (None, _) => {
                                env.fail(Fault::NotItem);
                            }
                        }
                    }
                    Stmt::Take => *took = true,
                    other => {
                        if env.stmt(other).is_err() {
                            break 'run Ending::Finish;
                        }
                    }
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
                Term::Wait { timeout, .. } => {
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
                    frame.block = block;
                    return Ending::Wait { timeout };
                }
                Term::Finish => break Ending::Finish,
                Term::Bootloader => break Ending::Bootloader,
                Term::Reset => break Ending::Reset,
            }
        };
        self.frames.remove(&act.0);
        ending
    }
}

/// The claimable item an output value stands for (Rule 3.11).
fn item_of(v: &Value) -> Option<Item> {
    match normal(v) {
        Value::Intent { key, add, suppress } => Some(match (key, add, suppress) {
            (Some(k), 0, 0) => Item::HostKey(k),
            (None, m, 0) if m.count_ones() == 1 => Item::Modifier(m.trailing_zeros() as u8),
            _ => Item::Intent { key, add, suppress },
        }),
        Value::Consumer(c) => Some(Item::Consumer(c)),
        _ => None,
    }
}

impl Behaviors for Interp<'_> {
    type Behavior = BehaviorValue;

    fn keymap(&mut self, source: Source, host: &HostState) -> BehaviorValue {
        let index = source.index(self.program.keys);
        match call_with(
            self.program,
            self.program.keymap,
            vec![Value::Source(index)],
            *host,
            &self.fault,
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

    fn start(&mut self, act: ActId, b: BehaviorValue, first: &Event, r: &mut Reaction) -> Ending {
        let Event::Press(source) = *first else {
            return Ending::Finish;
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
                Ending::Wait { timeout: None }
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

    fn offer(&mut self, act: ActId, e: &Event, r: &mut Reaction) -> Offer {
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
        let mut env = Env {
            program,
            locals: &mut frame.locals,
            host: r.host(),
            source: Some(own),
            fault: &self.fault,
        };
        let mut target = None;
        for arm in outcomes {
            let hit = match (&arm.outcome, e) {
                (Outcome::Press(subject), Event::Press(s))
                | (Outcome::Release(subject), Event::Release(s)) => {
                    let s = s.index(keys);
                    match subject {
                        Subject::SelfSource => s == own,
                        Subject::Other(p) => {
                            s != own && p.as_ref().is_none_or(|p| env.matches(p, &Value::Source(s)))
                        }
                        Subject::Source(p) => env.matches(p, &Value::Source(s)),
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

    fn timeout(&mut self, act: ActId, r: &mut Reaction) -> Ending {
        let program = self.program;
        let Some(frame) = self.frames.get(&act.0) else {
            return Ending::Finish;
        };
        let Kind::Decl(id) = frame.kind else {
            return Ending::Wait { timeout: None };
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
            let mut env = Env {
                program,
                locals: &mut frame.locals,
                host: r.host(),
                source: Some(frame.source),
                fault: &self.fault,
            };
            // A false guard: the timeout does not end the wait (Rule 5.3).
            if !matches!(env.cond(g), Ok(true)) {
                return Ending::Wait { timeout: None };
            }
        }
        let mut took = false;
        self.run(act, block, r, &mut took)
    }

    fn indicator(&mut self, index: u16, host: &HostState) -> bool {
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
        };
        matches!(env.cond(&binding.body), Ok(true))
    }
}

fn led_index(l: HostLed) -> u8 {
    l as u8
}
