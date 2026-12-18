//! The delivery of committed reports to the host (Rules 4.20–4.23,
//! 6.9).
//!
//! **The caller's order.** At each timestamp *t*: `connect` or
//! `disconnect`; then the host's protocol events (a host sets the
//! protocol after it connects); then `suspend` or `resume`; then the
//! runtime processes *t*, each output given to [`Delivery::commit`];
//! then [`Delivery::settle`]. [`Delivery::poll`] is called whenever the
//! host can take a report; between a restart's mark and `settle` it
//! gives nothing, since the reports queued before it are discarded.
//!
//! **Restarts.** Connecting, resuming, a protocol change and an
//! overflow each deliver the *current* reports: the keyboard report and
//! then the consumer report, once each, even if empty, after everything
//! at that timestamp has been processed (Rules 4.21–4.23). Each marks a
//! restart, and `settle` performs it: the queue is cleared and the two
//! reports queued. Until then, commits queue nothing.

use jobo_bytecode::Bytecode;
use jobo_runtime::{ConsumerReport, KeyboardReport, Output, Time};

use crate::order::Order;

/// A delivered report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Keyboard(KeyboardReport),
    Consumer(ConsumerReport),
}

impl Report {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub const EMPTY: Report = Report::Consumer(ConsumerReport(0));
}

impl Default for Report {
    fn default() -> Self {
        Report::Consumer(ConsumerReport::default())
    }
}

/// The protocol the host chose (Rule 4.22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Protocol {
    #[default]
    Report,
    Boot,
}

/// An output event that ends the run (Rule 6.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Bootloader,
    Reset,
}

/// Delivery's settings: the program's host connection (Rules 4.21,
/// 4.22), and the minimum interval between delivered reports, which the
/// prebuilt firmware sets (Rule 4.20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    pub capacity: Option<u16>,
    pub remote_wakeup: bool,
    pub min_interval: Time,
}

/// The backlog's slots for a program whose largest burst is `burst`
/// (Rule 7.23): the burst, and the two reports of a restart, which may
/// still be queued when a burst follows it.
pub fn backlog_len(burst: u32) -> usize {
    usize::try_from(burst)
        .unwrap_or(usize::MAX)
        .saturating_add(2)
}

/// The host keys the boot protocol allows (Rule 4.22). Consumer
/// controls have no boot format; their capacity stays as declared.
const BOOT_CAPACITY: u16 = 6;

/// Delivery over the caller's backlog.
pub struct Delivery<'s> {
    settings: Settings,
    queue: &'s mut [(Time, Report)],
    head: usize,
    len: usize,
    connected: bool,
    suspended: bool,
    protocol: Protocol,
    restart: bool,
    wake: bool,
    /// A pending action, and the queued reports before it.
    action: Option<Action>,
    ahead: usize,
    last_sent: Option<Time>,
    /// The committed reports, and the last queued of each kind.
    kb: KeyboardReport,
    queued_kb: KeyboardReport,
    queued_cc: ConsumerReport,
    order: Order,
}

impl<'s> Delivery<'s> {
    /// A delivery, not connected, in the report protocol.
    pub fn new(settings: Settings, queue: &'s mut [(Time, Report)]) -> Delivery<'s> {
        Delivery {
            settings,
            queue,
            head: 0,
            len: 0,
            connected: false,
            suspended: false,
            protocol: Protocol::Report,
            restart: false,
            wake: false,
            action: None,
            ahead: 0,
            last_sent: None,
            kb: KeyboardReport::default(),
            queued_kb: KeyboardReport::default(),
            queued_cc: ConsumerReport::default(),
            order: Order::new(),
        }
    }

    /// A delivery set up from `code`'s host connection; `None` if Info
    /// or the Hardware section does not read, or `queue` is shorter than
    /// the burst needs ([`backlog_len`]).
    pub fn from_bytecode(
        code: &Bytecode<'_>,
        min_interval: Time,
        queue: &'s mut [(Time, Report)],
    ) -> Option<Delivery<'s>> {
        let info = code.info()?;
        let host = code.host()?;
        if queue.len() < backlog_len(info.burst) {
            return None;
        }
        let settings = Settings {
            capacity: host.capacity,
            remote_wakeup: host.remote_wakeup,
            min_interval,
        };
        Some(Delivery::new(settings, queue))
    }

    /// The keyboard report's capacity in force: six host keys in the
    /// boot protocol, else as declared.
    fn keyboard_capacity(&self) -> Option<u16> {
        match self.protocol {
            Protocol::Boot => Some(BOOT_CAPACITY),
            Protocol::Report => self.settings.capacity,
        }
    }

    fn deliverable(&self) -> bool {
        self.connected && !self.suspended
    }

    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
        self.ahead = 0;
    }

    /// Queues `r` at `at`; `false` if the backlog is full.
    fn push(&mut self, at: Time, r: Report) -> bool {
        let n = self.queue.len();
        if self.len >= n {
            return false;
        }
        let i = (self.head + self.len) % n;
        self.queue[i] = (at, r);
        self.len += 1;
        true
    }

    /// Queues `r` unless a restart is pending; on a full backlog, marks
    /// one (Rule 4.23).
    fn queue_report(&mut self, at: Time, r: Report) {
        if self.restart {
            return;
        }
        if !self.push(at, r) {
            self.clear();
            self.restart = true;
        }
    }

    /// An output the runtime committed at `at`. Indicators are not
    /// delivered (Rule 4.25).
    pub fn commit(&mut self, at: Time, out: Output) {
        match out {
            Output::Keyboard(r) => {
                self.kb = r;
                self.order.enter_keyboard(&r);
                self.changed();
                let limited = self.order.keyboard(r.mods, self.keyboard_capacity());
                if self.deliverable() && !self.restart && limited != self.queued_kb {
                    self.queued_kb = limited;
                    self.queue_report(at, Report::Keyboard(limited));
                }
            }
            Output::Consumer(r) => {
                self.order.enter_consumer(&r);
                self.changed();
                let limited = self.order.consumer(self.settings.capacity);
                if self.deliverable() && !self.restart && limited != self.queued_cc {
                    self.queued_cc = limited;
                    self.queue_report(at, Report::Consumer(limited));
                }
            }
            Output::Bootloader | Output::Reset => {
                self.action = Some(match out {
                    Output::Bootloader => Action::Bootloader,
                    _ => Action::Reset,
                });
                self.ahead = self.len;
            }
            Output::Indicator { .. } => {}
        }
    }

    /// A report change committed while the host is suspended asks it to
    /// resume, if the connection declares remote wakeup (Rule 4.21).
    fn changed(&mut self) {
        if self.connected && self.suspended && self.settings.remote_wakeup {
            self.wake = true;
        }
    }

    /// The end of the processing of timestamp `at`: a pending restart
    /// queues the current reports.
    pub fn settle(&mut self, at: Time) {
        if !self.restart {
            return;
        }
        self.restart = false;
        if !self.deliverable() {
            return;
        }
        self.clear();
        self.queued_kb = self.order.keyboard(self.kb.mods, self.keyboard_capacity());
        self.queued_cc = self.order.consumer(self.settings.capacity);
        self.push(at, Report::Keyboard(self.queued_kb));
        self.push(at, Report::Consumer(self.queued_cc));
        // An action of this timestamp comes after these reports.
        if self.action.is_some() {
            self.ahead = self.len;
        }
    }

    /// The next report to deliver at physical time `now`, if one may be:
    /// the host is connected and not suspended, its timestamp has come,
    /// and the minimum interval since the last has passed (Rule 4.20).
    pub fn poll(&mut self, now: Time) -> Option<Report> {
        if !self.deliverable() || self.restart || self.len == 0 {
            return None;
        }
        let (at, r) = self.queue[self.head];
        if at > now {
            return None;
        }
        if self
            .last_sent
            .is_some_and(|t| now < t.saturating_add(self.settings.min_interval))
        {
            return None;
        }
        self.head = (self.head + 1) % self.queue.len();
        self.len -= 1;
        self.ahead = self.ahead.saturating_sub(1);
        self.last_sent = Some(now);
        Some(r)
    }

    /// The host connects at `at`, in the report protocol (Rule 4.21).
    pub fn connect(&mut self, _at: Time) {
        self.wake = false;
        self.connected = true;
        self.suspended = false;
        self.protocol = Protocol::Report;
        self.restart = true;
    }

    /// The host disconnects: nothing queued is delivered (Rule 4.21).
    pub fn disconnect(&mut self, _at: Time) {
        self.wake = false;
        self.connected = false;
        self.restart = false;
        self.clear();
    }

    /// The host suspends: nothing is delivered until it resumes, and
    /// what was queued never is (Rule 4.21).
    pub fn suspend(&mut self, _at: Time) {
        self.suspended = true;
        self.restart = false;
        self.clear();
    }

    /// The host resumes: the current reports are delivered (Rule 4.21).
    pub fn resume(&mut self, _at: Time) {
        self.wake = false;
        self.suspended = false;
        if self.connected {
            self.restart = true;
        }
    }

    /// The host chooses `protocol` (Rule 4.22). A change while the host
    /// is connected and not suspended starts delivery over; otherwise
    /// the new capacity applies when delivery next restarts.
    pub fn protocol(&mut self, _at: Time, protocol: Protocol) {
        if protocol == self.protocol {
            return;
        }
        self.protocol = protocol;
        if self.deliverable() {
            self.restart = true;
        }
    }

    /// Whether to ask the host to resume (Rule 4.21); asking clears it.
    /// Only a connected, suspended host is asked, as USB requires.
    pub fn wake(&mut self) -> bool {
        core::mem::take(&mut self.wake) && self.connected && self.suspended
    }

    /// `bootloader` or `reset`, once it may take effect: every report
    /// queued before it has been delivered, or none can be (Rule 6.9).
    pub fn action(&self) -> Option<Action> {
        let due = self.ahead == 0 || !self.deliverable();
        self.action
            .filter(|_| due && !(self.restart && self.deliverable()))
    }
}
