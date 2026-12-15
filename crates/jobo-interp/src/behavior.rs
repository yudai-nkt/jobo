//! The behavior side of the runtime's interface: one frame per
//! activation, in the caller's storage, resumed from its block
//! (milestone 4 design, §4.3).

use jobo_bytecode::{Bytecode, Info, Layout, NONE, Outcome, StructureKind, Subject, Term, Ty};
use jobo_runtime::{
    ActId, Behaviors, Ending, Event, HostEvent, HostState, Item, Offer, Reaction, Start, State,
};

use crate::fault::{Fault, First};
use crate::machine::{Act, Flow, Locals, Machine, output_item};
use crate::storage::{ActSlot, Sizes, SlotKind, Storage};

/// The interpreter of one program's bytecode, over the caller's
/// storage.
pub struct Interp<'p, 's> {
    code: Bytecode<'p>,
    info: Info,
    frames: &'s mut [u32],
    slots: &'s mut [ActSlot],
    stack: &'s mut [u32],
    layouts: &'s [Layout],
    frame_words: usize,
    max_depth: u32,
    max_steps: u32,
    /// The first fault of the run.
    fault: First,
}

/// An evaluator over `code`, with nothing of an activation yet.
#[allow(clippy::too_many_arguments)]
fn machine<'p, 'a>(
    code: &'a Bytecode<'p>,
    info: &Info,
    layouts: &'a [Layout],
    fault: &'a First,
    stack: &'a mut [u32],
    frame: &'a mut [u32],
    max_depth: u32,
    max_steps: u32,
) -> Machine<'p, 'a> {
    Machine {
        code,
        layouts,
        fault,
        stack,
        sp: 0,
        frame,
        locals: Locals::Frame,
        local_types: None,
        host: HostState::default(),
        source: None,
        keys: info.keys,
        behavior_data: info.behavior_data,
        act: None,
        view: None,
        depth: 0,
        max_depth,
        max_steps,
        steps: 0,
    }
}

/// The activation's side of a reaction, as the code sees it.
struct Acting<'x, 'r, 's> {
    r: &'x mut Reaction<'r, 's>,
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

    fn read(&self, var: u32, out: &mut [u32]) {
        self.r.read(var, out);
    }

    fn base(&self, var: u32, out: &mut [u32]) {
        let b = self.r.base(var);
        out[..b.len()].copy_from_slice(b);
    }

    fn write(&mut self, var: u32, v: &[u32]) {
        self.r.write(var, v);
    }

    fn scoped(&mut self, var: u32, v: &[u32]) {
        self.r.scoped(var, v);
    }

    fn add(&mut self, var: u32, v: &[u32]) {
        self.r.add(var, v);
    }
}

impl<'p, 's> Interp<'p, 's> {
    /// The interpreter of `code` over `storage`: it fills the layouts
    /// and checks that a frame fits each activation.
    pub fn new(code: Bytecode<'p>, storage: Storage<'s>) -> Result<Interp<'p, 's>, Fault> {
        let info = code.info().ok_or(Fault::Bytecode)?;
        let sizes = Sizes::of(&code, storage.layouts).ok_or(Fault::Bytecode)?;
        let frame_words = sizes.frame_words as usize;
        let need = frame_words.checked_mul(storage.slots.len());
        if need.is_none_or(|n| n > storage.frames.len()) {
            return Err(Fault::Storage);
        }
        for s in storage.slots.iter_mut() {
            *s = ActSlot::default();
        }
        Ok(Interp {
            code,
            info,
            frames: storage.frames,
            slots: storage.slots,
            stack: storage.stack,
            layouts: storage.layouts,
            frame_words,
            max_depth: storage.max_depth,
            max_steps: storage.max_steps,
            fault: First::default(),
        })
    }

    /// Forgets every activation, for a new run after `reset` (Rule 6.9).
    /// A fault found earlier is kept.
    pub fn restart(&mut self) {
        for s in self.slots.iter_mut() {
            *s = ActSlot::default();
        }
    }

    /// The first fault of the run, if the bytecode turned out
    /// ill-formed or the storage too small.
    pub fn fault(&self) -> Option<Fault> {
        self.fault.get()
    }

    /// Activation `act`'s slot number, if the storage has one.
    fn slot(&self, act: ActId) -> Option<usize> {
        let a = act.0 as usize;
        if a < self.slots.len() {
            Some(a)
        } else {
            self.fault.record(Fault::Storage);
            None
        }
    }

    /// Runs activation `a`'s code from block `block` until a wait or
    /// the end.
    fn run(
        &mut self,
        a: usize,
        mut block: u32,
        r: &mut Reaction<'_, '_>,
        took: &mut bool,
    ) -> Ending {
        let slot = self.slots[a];
        let Some(b) = self.code.behavior(slot.behavior) else {
            self.fault.record(Fault::Callable);
            self.slots[a].kind = SlotKind::Free;
            return Ending::Finish;
        };
        let fw = self.frame_words;
        let host = r.host();
        let mut acting = Acting { r, took: false };
        let bw = self.info.behavior_data as usize + 1;
        let mut m = machine(
            &self.code,
            &self.info,
            self.layouts,
            &self.fault,
            self.stack,
            &mut self.frames[a * fw..(a + 1) * fw],
            self.max_depth,
            self.max_steps,
        );
        m.local_types = Some(b.local_types);
        m.source = Some(slot.source);
        m.host = host;
        m.act = Some(&mut acting);
        // A block of the code; `None` once the reaction ends.
        let mut wait = None;
        // `return` in a behavior ends it (Rule 5.12): at the top of a
        // block the lowering makes it `Term::Finish`; nested in an
        // expression it is a `Flow::Return` from evaluation.
        let ending = 'run: loop {
            m.sp = 0;
            // A block is a step too, so a cycle of blocks ends.
            if m.enter().is_err() {
                break Ending::Finish;
            }
            m.depth -= 1;
            let Some(bv) = b.block(block) else {
                m.fault.record(Fault::Callable);
                break Ending::Finish;
            };
            for s in bv.stmts {
                if m.stmt(s).is_err() {
                    break 'run Ending::Finish;
                }
            }
            match bv.term {
                Term::Goto(next) => block = next,
                Term::If(c, t, o) => match m.cond(c) {
                    Ok(true) => block = t,
                    Ok(false) => block = o,
                    Err(_) => break Ending::Finish,
                },
                Term::Match(head, arms) => {
                    let Ok(ht) = m.type_of(head) else {
                        break Ending::Finish;
                    };
                    if m.eval(head).is_err() {
                        break Ending::Finish;
                    }
                    let mut next = None;
                    for (pat, guard, target) in arms {
                        match m.matches(pat, 0, ht) {
                            Ok(true) => {}
                            Ok(false) => continue,
                            Err(_) => break 'run Ending::Finish,
                        }
                        let pass = match guard {
                            Some(g) => match m.cond(g) {
                                Ok(p) => p,
                                Err(_) => break 'run Ending::Finish,
                            },
                            None => true,
                        };
                        if pass {
                            next = Some(target);
                            break;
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
                    let timeout = match timeout {
                        Some((d, _, _)) => {
                            if m.eval(d).is_err() || m.sp != 2 {
                                break Ending::Finish;
                            }
                            Some(m.stack[0] as u64 | (m.stack[1] as u64) << 32)
                        }
                        None => None,
                    };
                    wait = Some(block);
                    break Ending::Wait { timeout, deferring };
                }
                Term::Finish => break Ending::Finish,
                Term::Become { tap, target } => {
                    match m.eval(target) {
                        Ok(()) if m.sp == bw && bw <= m.frame.len() => {}
                        Ok(()) => {
                            m.fault.record(Fault::NotBehavior);
                            break Ending::Finish;
                        }
                        Err(_) => break Ending::Finish,
                    }
                    // What the code became waits in the frame until the
                    // runtime starts it (Rule 5.10).
                    m.frame[..bw].copy_from_slice(&m.stack[..bw]);
                    wait = None;
                    self.slots[a].kind = SlotKind::Successor;
                    break Ending::Become { tap };
                }
                Term::Bootloader => break Ending::Bootloader,
                Term::Reset => break Ending::Reset,
            }
        };
        *took |= acting.took;
        match (wait, ending) {
            (Some(block), _) => self.slots[a].block = block,
            (None, Ending::Become { .. }) => {}
            _ => self.slots[a].kind = SlotKind::Free,
        }
        ending
    }

    /// Whether the input source `s` matches pattern `p`, binding its
    /// slots in activation `a`'s frame.
    fn source_matches(m: &mut Machine<'_, '_>, p: u32, s: u16) -> bool {
        m.sp = 0;
        m.push(s as u32).is_ok() && matches!(m.matches(p, 0, NONE), Ok(true))
    }
}

impl Behaviors for Interp<'_, '_> {
    fn start(
        &mut self,
        act: ActId,
        from: Start,
        first: &Event,
        r: &mut Reaction<'_, '_>,
    ) -> Ending {
        let Event::Press(raw) = *first else {
            return Ending::Finish;
        };
        let Some(a) = self.slot(act) else {
            return Ending::Finish;
        };
        let source = raw.index(self.info.keys);
        let fw = self.frame_words;
        let bw = self.info.behavior_data as usize + 1;
        // The behavior value, onto the stack.
        match from {
            Start::Keymap => {
                let keymap = self.info.keymap;
                let is_behavior = self
                    .code
                    .function(keymap)
                    .and_then(|f| self.code.ty(f.result))
                    .is_some_and(|t| matches!(t, Ty::Behavior));
                if !is_behavior {
                    self.fault.record(Fault::NotBehavior);
                    return Ending::Finish;
                }
                let mut m = machine(
                    &self.code,
                    &self.info,
                    self.layouts,
                    &self.fault,
                    self.stack,
                    &mut [],
                    self.max_depth,
                    self.max_steps,
                );
                m.host = r.host();
                m.view = Some(r.state());
                if m.load(&[source as u32]).is_err() || m.invoke(keymap, 0).is_err() {
                    return Ending::Finish;
                }
                if m.sp != bw {
                    m.fault.record(Fault::NotBehavior);
                    return Ending::Finish;
                }
            }
            Start::Successor => {
                if self.slots[a].kind != SlotKind::Successor || bw > self.stack.len() {
                    self.fault.record(Fault::NotBehavior);
                    self.slots[a].kind = SlotKind::Free;
                    return Ending::Finish;
                }
                self.stack[..bw].copy_from_slice(&self.frames[a * fw..a * fw + bw]);
            }
        }
        self.slots[a] = ActSlot::default();
        let Some(v) = self.code.structure(self.stack[0]) else {
            self.fault.record(Fault::NotBehavior);
            return Ending::Finish;
        };
        let frame = &mut self.frames[a * fw..(a + 1) * fw];
        match v.kind {
            StructureKind::Hold => {
                let (Some(words), Some(place)) = (self.stack.get(1..3), frame.get_mut(..2)) else {
                    self.fault.record(Fault::Bytecode);
                    return Ending::Finish;
                };
                let Some(item) = output_item(words) else {
                    self.fault.record(Fault::NotItem);
                    return Ending::Finish;
                };
                r.claim(item);
                place.copy_from_slice(words);
                self.slots[a] = ActSlot {
                    kind: SlotKind::Hold,
                    behavior: 0,
                    source,
                    block: 0,
                };
                Ending::Wait {
                    timeout: None,
                    deferring: false,
                }
            }
            StructureKind::Bootloader => Ending::Bootloader,
            StructureKind::Reset => Ending::Reset,
            StructureKind::Decl(_) => {
                frame.fill(0);
                let mut m = machine(
                    &self.code,
                    &self.info,
                    self.layouts,
                    &self.fault,
                    self.stack,
                    frame,
                    self.max_depth,
                    self.max_steps,
                );
                m.sp = bw;
                let Ok(id) = m.unpack(0) else {
                    return Ending::Finish;
                };
                let Some(b) = self.code.behavior(id) else {
                    self.fault.record(Fault::Callable);
                    return Ending::Finish;
                };
                self.slots[a] = ActSlot {
                    kind: SlotKind::Decl,
                    behavior: id,
                    source,
                    block: b.entry,
                };
                let mut took = false;
                self.run(a, b.entry, r, &mut took)
            }
        }
    }

    fn offer(&mut self, act: ActId, e: &Event, r: &mut Reaction<'_, '_>) -> Offer {
        let Some(a) = self.slot(act) else {
            return Offer::NotWaiting;
        };
        let slot = self.slots[a];
        let keys = self.info.keys;
        let own = slot.source;
        let fw = self.frame_words;
        match slot.kind {
            SlotKind::Hold => {
                // Rule 3.7: the claim ends at the release of its press.
                return match *e {
                    Event::Release(s) if s.index(keys) == own => {
                        if let Some(item) = output_item(&self.frames[a * fw..a * fw + 2]) {
                            r.end(item);
                        }
                        self.slots[a].kind = SlotKind::Free;
                        Offer::Reacted {
                            took: false,
                            ending: Ending::Finish,
                        }
                    }
                    _ => Offer::NotWaiting,
                };
            }
            SlotKind::Decl => {}
            _ => return Offer::NotWaiting,
        }
        let Some(b) = self.code.behavior(slot.behavior) else {
            return Offer::NotWaiting;
        };
        let Some(Term::Wait { outcomes, .. }) = b.block(slot.block).map(|v| v.term) else {
            return Offer::NotWaiting;
        };
        let mut m = machine(
            &self.code,
            &self.info,
            self.layouts,
            &self.fault,
            self.stack,
            &mut self.frames[a * fw..(a + 1) * fw],
            self.max_depth,
            self.max_steps,
        );
        m.local_types = Some(b.local_types);
        m.source = Some(own);
        m.host = r.host();
        m.view = Some(r.state());
        let mut target = None;
        for (outcome, guard, block) in outcomes {
            let hit = match (outcome, e) {
                (Outcome::Press(subject), Event::Press(raw))
                | (Outcome::Release(subject), Event::Release(raw)) => {
                    let s = raw.index(keys);
                    match subject {
                        Subject::SelfSource => s == own,
                        Subject::Other(p) => {
                            s != own && p.is_none_or(|p| Self::source_matches(&mut m, p, s))
                        }
                        Subject::Source(p) => Self::source_matches(&mut m, p, s),
                        // A release whose press this activation defers
                        // (Rule 5.3).
                        Subject::Deferred(p) => {
                            matches!(e, Event::Release(_))
                                && r.deferred_press(*raw)
                                && p.is_none_or(|p| Self::source_matches(&mut m, p, s))
                        }
                    }
                }
                (Outcome::Led(l, state), Event::Host(HostEvent::Led(led, on))) => {
                    *led as u8 == l && state.is_none_or(|st| st == *on)
                }
                (Outcome::Suspend, Event::Host(HostEvent::Suspend))
                | (Outcome::Resume, Event::Host(HostEvent::Resume)) => true,
                _ => false,
            };
            let pass = hit
                && match guard {
                    Some(g) => {
                        m.sp = 0;
                        matches!(m.cond(g), Ok(true))
                    }
                    None => true,
                };
            if pass {
                target = Some(block);
                break;
            }
        }
        let Some(block) = target else {
            return Offer::NotWaiting;
        };
        let mut took = false;
        let ending = self.run(a, block, r, &mut took);
        Offer::Reacted {
            took: took && matches!(e, Event::Press(_)),
            ending,
        }
    }

    fn timeout(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending {
        let Some(a) = self.slot(act) else {
            return Ending::Finish;
        };
        let slot = self.slots[a];
        match slot.kind {
            SlotKind::Hold => {
                return Ending::Wait {
                    timeout: None,
                    deferring: false,
                };
            }
            SlotKind::Decl => {}
            _ => return Ending::Finish,
        }
        let Some(b) = self.code.behavior(slot.behavior) else {
            self.slots[a].kind = SlotKind::Free;
            return Ending::Finish;
        };
        let Some(Term::Wait {
            timeout: Some((_, guard, block)),
            deferring,
            ..
        }) = b.block(slot.block).map(|v| v.term)
        else {
            self.slots[a].kind = SlotKind::Free;
            return Ending::Finish;
        };
        if let Some(g) = guard {
            let fw = self.frame_words;
            let mut m = machine(
                &self.code,
                &self.info,
                self.layouts,
                &self.fault,
                self.stack,
                &mut self.frames[a * fw..(a + 1) * fw],
                self.max_depth,
                self.max_steps,
            );
            m.local_types = Some(b.local_types);
            m.source = Some(slot.source);
            m.host = r.host();
            m.view = Some(r.state());
            // A false guard: the timeout does not end the wait (Rule 5.3).
            if !matches!(m.cond(g), Ok(true)) {
                return Ending::Wait {
                    timeout: None,
                    deferring,
                };
            }
        }
        let mut took = false;
        self.run(a, block, r, &mut took)
    }

    fn full(&mut self, act: ActId, r: &mut Reaction<'_, '_>) -> Ending {
        let Some(a) = self.slot(act) else {
            return Ending::Finish;
        };
        let slot = self.slots[a];
        let fw = self.frame_words;
        let target = match (slot.kind, self.code.behavior(slot.behavior)) {
            (SlotKind::Decl, Some(b)) => match b.block(slot.block).map(|v| v.term) {
                Some(Term::Wait { outcomes, .. }) => {
                    let mut m = machine(
                        &self.code,
                        &self.info,
                        self.layouts,
                        &self.fault,
                        self.stack,
                        &mut self.frames[a * fw..(a + 1) * fw],
                        self.max_depth,
                        self.max_steps,
                    );
                    m.local_types = Some(b.local_types);
                    m.source = Some(slot.source);
                    m.host = r.host();
                    m.view = Some(r.state());
                    let mut found = None;
                    for (outcome, guard, block) in outcomes {
                        if outcome != Outcome::Full {
                            continue;
                        }
                        let pass = match guard {
                            Some(g) => {
                                m.sp = 0;
                                matches!(m.cond(g), Ok(true))
                            }
                            None => true,
                        };
                        if pass {
                            found = Some(block);
                            break;
                        }
                    }
                    found
                }
                _ => None,
            },
            _ => None,
        };
        // A deferring wait has a `full` outcome that leaves it (Rule
        // 5.13): anything else is ill-formed bytecode.
        let Some(block) = target else {
            self.fault.record(Fault::Callable);
            self.slots[a].kind = SlotKind::Free;
            return Ending::Finish;
        };
        let mut took = false;
        self.run(a, block, r, &mut took)
    }

    fn indicator(&mut self, index: u16, host: &HostState, state: &State<'_>) -> bool {
        let Some(binding) = self.code.binding(index as u32) else {
            return false;
        };
        let mut m = machine(
            &self.code,
            &self.info,
            self.layouts,
            &self.fault,
            self.stack,
            &mut [],
            self.max_depth,
            self.max_steps,
        );
        m.locals = Locals::Stack(0);
        m.local_types = Some(binding.local_types);
        m.host = *host;
        m.view = Some(state);
        let mut words = 0usize;
        for t in binding.local_types {
            match m.words(t) {
                Ok(n) => words += n,
                Err(_) => return false,
            }
        }
        if m.alloc(words).is_err() {
            return false;
        }
        match m.eval(binding.body) {
            Ok(()) | Err(Flow::Return) => m.sp > words && m.stack[m.sp - 1] != 0,
            Err(Flow::Fault) => false,
        }
    }
}
