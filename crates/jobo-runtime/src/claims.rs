//! Claims and the reports derived from them (Rules 3.13–3.16).

use crate::event::Time;

/// An activation, by an id that is reused after it finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ActId(pub u16);

/// What a claim claims: an output item or a key intent (Rule 3.13).
/// Host keys, modifiers and consumer controls are indices into Rule
/// 7.3's tables; modifier bits are in that table's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    HostKey(u8),
    Modifier(u8),
    Consumer(u16),
    Intent {
        key: Option<u8>,
        add: u8,
        suppress: u8,
    },
}

/// One claim, or an unused slot.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClaimSlot {
    claim: Option<Claim>,
}

impl ClaimSlot {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub const EMPTY: ClaimSlot = ClaimSlot { claim: None };
}

#[derive(Debug, Clone, Copy)]
struct Claim {
    owner: ActId,
    item: Item,
    /// Its place in the run's sequence of claim changes (Rule 3.13).
    seq: u64,
}

/// The keyboard report: its modifiers, and its host keys as a bit set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyboardReport {
    pub mods: u8,
    pub keys: [u64; 4],
}

/// The consumer report, as a bit set over Rule 7.3's 23 consumer
/// controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConsumerReport(pub u64);

/// An output event (ch. 3), without its timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Keyboard(KeyboardReport),
    Consumer(ConsumerReport),
    Indicator { index: u16, on: bool },
    Bootloader,
    Reset,
}

/// The claims of a run, in caller-given storage, with the reports last
/// output.
pub struct Claims<'s> {
    slots: &'s mut [ClaimSlot],
    next: u64,
    keyboard: KeyboardReport,
    consumer: ConsumerReport,
}

impl<'s> Claims<'s> {
    pub fn new(slots: &'s mut [ClaimSlot]) -> Self {
        for s in slots.iter_mut() {
            s.claim = None;
        }
        Claims {
            slots,
            next: 0,
            keyboard: KeyboardReport::default(),
            consumer: ConsumerReport::default(),
        }
    }

    /// No claim, and both reports empty: a new run.
    pub fn clear(&mut self) {
        for s in self.slots.iter_mut() {
            s.claim = None;
        }
        self.next = 0;
        self.keyboard = KeyboardReport::default();
        self.consumer = ConsumerReport::default();
    }

    /// Begins a claim (Rules 3.13, 3.16).
    pub fn begin(&mut self, owner: ActId, item: Item, at: Time, out: &mut dyn FnMut(Time, Output)) {
        self.add(owner, item);
        self.changed(Some(item), at, out);
    }

    /// Ends the most recently begun of `owner`'s claims of `item`; does
    /// nothing if it has none.
    pub fn end(&mut self, owner: ActId, item: Item, at: Time, out: &mut dyn FnMut(Time, Output)) {
        let latest = self
            .slots
            .iter_mut()
            .filter(|s| s.claim.is_some_and(|c| c.owner == owner && c.item == item))
            .max_by_key(|s| s.claim.map(|c| c.seq));
        if let Some(slot) = latest {
            slot.claim = None;
            self.changed(None, at, out);
        }
    }

    /// Ends all of `owner`'s claims, as one claim change.
    pub fn end_all(&mut self, owner: ActId, at: Time, out: &mut dyn FnMut(Time, Output)) {
        let mut any = false;
        for s in self.slots.iter_mut() {
            if s.claim.is_some_and(|c| c.owner == owner) {
                s.claim = None;
                any = true;
            }
        }
        if any {
            self.changed(None, at, out);
        }
    }

    /// Taps `item`: claims it and, as the next claim change, ends that
    /// claim (Rule 3.15).
    pub fn tap(&mut self, owner: ActId, item: Item, at: Time, out: &mut dyn FnMut(Time, Output)) {
        let i = self.add(owner, item);
        self.changed(Some(item), at, out);
        self.slots[i].claim = None;
        self.changed(None, at, out);
    }

    fn add(&mut self, owner: ActId, item: Item) -> usize {
        let Some(i) = self.slots.iter().position(|s| s.claim.is_none()) else {
            panic!("the claims slice is full: the program's claim bound is too small");
        };
        self.slots[i].claim = Some(Claim {
            owner,
            item,
            seq: self.next,
        });
        self.next += 1;
        i
    }

    /// After a claim change: Rule 3.16 for a claim `begun` of an item
    /// already reported, then each report that differs (Rule 3.15).
    fn changed(&mut self, begun: Option<Item>, at: Time, out: &mut dyn FnMut(Time, Output)) {
        match begun {
            Some(Item::HostKey(k)) | Some(Item::Intent { key: Some(k), .. })
                if has_key(&self.keyboard, k) =>
            {
                self.keyboard.keys[k as usize / 64] &= !(1 << (k % 64));
                out(at, Output::Keyboard(self.keyboard));
            }
            Some(Item::Consumer(c)) if self.consumer.0 & (1 << c) != 0 => {
                self.consumer.0 &= !(1 << c);
                out(at, Output::Consumer(self.consumer));
            }
            _ => {}
        }
        let (keyboard, consumer) = self.reports();
        if keyboard != self.keyboard {
            self.keyboard = keyboard;
            out(at, Output::Keyboard(keyboard));
        }
        if consumer != self.consumer {
            self.consumer = consumer;
            out(at, Output::Consumer(consumer));
        }
    }

    /// The current reports (Rule 3.14).
    fn reports(&self) -> (KeyboardReport, ConsumerReport) {
        let mut kb = KeyboardReport::default();
        let mut cc = ConsumerReport::default();
        // The most recent claim mentioning each modifier, and whether it
        // puts the modifier in.
        let mut latest: [Option<(u64, bool)>; 8] = [None; 8];
        let mut mention = |m: u8, seq: u64, puts: bool| {
            let l = &mut latest[m as usize];
            if l.is_none_or(|(s, _)| seq > s) {
                *l = Some((seq, puts));
            }
        };
        for c in self.slots.iter().filter_map(|s| s.claim) {
            match c.item {
                Item::HostKey(k) => kb.keys[k as usize / 64] |= 1 << (k % 64),
                Item::Modifier(m) => mention(m, c.seq, true),
                Item::Consumer(x) => cc.0 |= 1 << x,
                Item::Intent { key, add, suppress } => {
                    if let Some(k) = key {
                        kb.keys[k as usize / 64] |= 1 << (k % 64);
                    }
                    for m in 0..8 {
                        if (add | suppress) & (1 << m) != 0 {
                            mention(m, c.seq, add & (1 << m) != 0);
                        }
                    }
                }
            }
        }
        for (m, l) in latest.iter().enumerate() {
            if let Some((_, true)) = l {
                kb.mods |= 1 << m;
            }
        }
        (kb, cc)
    }
}

fn has_key(r: &KeyboardReport, k: u8) -> bool {
    r.keys[k as usize / 64] & (1 << (k % 64)) != 0
}
