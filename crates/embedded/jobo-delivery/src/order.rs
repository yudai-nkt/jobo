//! The order in which items entered the committed reports, and the
//! reports limited to a capacity by it (Rule 4.22): over the capacity,
//! the items that entered earliest are delivered.

use jobo_runtime::{ConsumerReport, KeyboardReport};

/// Items in entry order: host keys, and consumer controls.
pub(crate) struct Order {
    keys: [u8; 256],
    nkeys: usize,
    controls: [u8; 64],
    ncontrols: usize,
    /// The reports the lists follow.
    kb: [u64; 4],
    cc: u64,
}

impl Order {
    pub(crate) const fn new() -> Order {
        Order {
            keys: [0; 256],
            nkeys: 0,
            controls: [0; 64],
            ncontrols: 0,
            kb: [0; 4],
            cc: 0,
        }
    }

    /// Follows the keyboard report `r`: keys gone leave, new keys enter
    /// at the end in ascending code.
    pub(crate) fn enter_keyboard(&mut self, r: &KeyboardReport) {
        let has = |bits: &[u64; 4], k: u8| bits[k as usize / 64] & (1 << (k % 64)) != 0;
        let mut kept = 0;
        for i in 0..self.nkeys {
            let k = self.keys[i];
            if has(&r.keys, k) {
                self.keys[kept] = k;
                kept += 1;
            }
        }
        self.nkeys = kept;
        for k in 0..=255u8 {
            if has(&r.keys, k) && !has(&self.kb, k) && self.nkeys < self.keys.len() {
                self.keys[self.nkeys] = k;
                self.nkeys += 1;
            }
        }
        self.kb = r.keys;
    }

    /// Follows the consumer report `r`, as [`Order::enter_keyboard`].
    pub(crate) fn enter_consumer(&mut self, r: &ConsumerReport) {
        let mut kept = 0;
        for i in 0..self.ncontrols {
            let c = self.controls[i];
            if r.0 & (1 << c) != 0 {
                self.controls[kept] = c;
                kept += 1;
            }
        }
        self.ncontrols = kept;
        for c in 0..64u8 {
            if r.0 & (1 << c) != 0 && self.cc & (1 << c) == 0 && self.ncontrols < 64 {
                self.controls[self.ncontrols] = c;
                self.ncontrols += 1;
            }
        }
        self.cc = r.0;
    }

    /// The keyboard report followed, with its first `capacity` keys and
    /// every modifier.
    pub(crate) fn keyboard(&self, mods: u8, capacity: Option<u16>) -> KeyboardReport {
        let n = capacity.map_or(self.nkeys, |c| self.nkeys.min(c as usize));
        let mut r = KeyboardReport {
            mods,
            ..KeyboardReport::default()
        };
        for &k in &self.keys[..n] {
            r.keys[k as usize / 64] |= 1 << (k % 64);
        }
        r
    }

    /// The consumer report followed, with its first `capacity` controls.
    pub(crate) fn consumer(&self, capacity: Option<u16>) -> ConsumerReport {
        let n = capacity.map_or(self.ncontrols, |c| self.ncontrols.min(c as usize));
        ConsumerReport(self.controls[..n].iter().fold(0, |r, &c| r | 1 << c))
    }
}
