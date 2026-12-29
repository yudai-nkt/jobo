//! The engine's main loop, apart from the hardware: the input
//! boundary, the runtime with the interpreter, and delivery, joined in
//! the order `jobo-delivery` documents.

use jobo_boundary::{Boundary, Held};
use jobo_bytecode::Bytecode;
use jobo_delivery::{Action, Delivery, Protocol, Report};
use jobo_interp::{Fault, Interp, Storage};
use jobo_runtime::{HostEvent, Input, Output, Runtime, State, Time};

use crate::pools::{NeedError, Pools, Shortfall, needs};

/// The most expressions one call or reaction evaluates, as on the
/// development machine: every loop is bounded (Rule 7.16), so only
/// damaged bytecode reaches it.
pub const MAX_STEPS: u32 = 1 << 26;

/// Why a run could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// A pool is too small for the program.
    Short(Shortfall),
    /// The bytecode does not read.
    Bytecode,
    /// The interpreter refused the bytecode.
    Fault(Fault),
}

impl From<NeedError> for Start {
    fn from(_: NeedError) -> Start {
        // Pools give one layout per element, so too few layouts is a
        // shortfall `fits` reports first; anything else is the bytecode.
        Start::Bytecode
    }
}

/// One run of a program on a keyboard.
pub struct Keyboard<'a> {
    rt: Runtime<'a, Interp<'a, 'a>>,
    interp: Interp<'a, 'a>,
    boundary: Boundary<'a>,
    delivery: Delivery<'a>,
    /// Whether timestamp 0 has been processed: the bindings are first
    /// evaluated there (Rule 4.25).
    started: bool,
}

/// Splits `n` elements off the front of `slice`.
fn take<'a, T>(slice: &mut &'a mut [T], n: u32) -> Option<&'a mut [T]> {
    let n = usize::try_from(n).ok()?;
    if n > slice.len() {
        return None;
    }
    let (head, tail) = core::mem::take(slice).split_at_mut(n);
    *slice = tail;
    Some(head)
}

/// The first `n` elements of `slice`.
fn first<T>(slice: &mut [T], n: u32) -> Option<&mut [T]> {
    slice.get_mut(..usize::try_from(n).ok()?)
}

impl<'a> Keyboard<'a> {
    /// A run of `code` over `pools`, reports at least `min_interval`
    /// apart (Rule 4.20). Every pool is checked before anything is
    /// written: a pool too small is named.
    pub fn new(
        code: Bytecode<'a>,
        pools: Pools<'a>,
        min_interval: Time,
    ) -> Result<Keyboard<'a>, Start> {
        let have = pools.capacity();
        // The layouts are scratch for the needs: too few of them is the
        // layouts' shortfall.
        let types = code.types_len();
        if have.layouts < types {
            return Err(Start::Short(Shortfall {
                pool: crate::Pool::Layouts,
                need: types,
                have: have.layouts,
            }));
        }
        let Pools {
            words,
            acts,
            claims,
            deferred,
            scoped,
            slots,
            layouts,
            keys,
            encoders,
            stamps,
            inputs,
            backlog,
            depth: _,
        } = pools;
        let n = needs(&code, layouts)?;
        have.fits(&n.capacity).map_err(Start::Short)?;
        let bad = Start::Bytecode;
        let sizes = n.sizes;
        let info = code.info().ok_or(bad)?;
        let mut words = words;
        let states = code.states_len();
        let offsets = take(&mut words, states + 1).ok_or(bad)?;
        let initial = take(&mut words, n.state_words).ok_or(bad)?;
        let base = take(&mut words, n.state_words).ok_or(bad)?;
        let values = take(&mut words, sizes.values).ok_or(bad)?;
        let frame_words = sizes
            .activations
            .checked_mul(sizes.frame_words)
            .ok_or(bad)?;
        let frames = take(&mut words, frame_words).ok_or(bad)?;
        let stack = take(&mut words, sizes.stack).ok_or(bad)?;
        // Each variable's words, and its initial value.
        let mut at = 0u32;
        offsets[0] = 0;
        for i in 0..states {
            let (t, c) = code.state(i).ok_or(bad)?;
            let len = layouts.get(t as usize).ok_or(bad)?.words;
            let value = code.constant(c, len).ok_or(bad)?;
            let end = at.checked_add(len).ok_or(bad)?;
            let dest = initial.get_mut(at as usize..end as usize).ok_or(bad)?;
            for (d, w) in dest.iter_mut().zip(value) {
                *d = w;
            }
            at = end;
            *offsets.get_mut(i as usize + 1).ok_or(bad)? = at;
        }
        base.copy_from_slice(initial);
        let layouts = first(layouts, types).ok_or(bad)?;
        let interp = Interp::new(
            code,
            Storage {
                frames,
                slots: first(slots, sizes.activations).ok_or(bad)?,
                stack,
                layouts,
                max_depth: sizes.depth,
                max_steps: MAX_STEPS,
            },
        )
        .map_err(Start::Fault)?;
        let state = State::new(
            offsets,
            initial,
            base,
            first(scoped, sizes.scoped).ok_or(bad)?,
            values,
        );
        let rt = Runtime::new(
            info.indicators,
            first(acts, sizes.activations).ok_or(bad)?,
            first(claims, sizes.claims).ok_or(bad)?,
            first(deferred, sizes.deferred).ok_or(bad)?,
            info.deferral_capacity,
            state,
        );
        let held = Held {
            stamps: first(stamps, n.capacity.held).ok_or(bad)?,
            inputs: first(inputs, n.capacity.held).ok_or(bad)?,
        };
        let boundary = Boundary::from_bytecode(
            &code,
            false,
            first(keys, n.capacity.keys).ok_or(bad)?,
            first(encoders, n.capacity.encoders).ok_or(bad)?,
            held,
        )
        .ok_or(bad)?;
        let delivery = Delivery::from_bytecode(
            &code,
            min_interval,
            first(backlog, n.capacity.backlog).ok_or(bad)?,
        )
        .ok_or(bad)?;
        Ok(Keyboard {
            rt,
            interp,
            boundary,
            delivery,
            started: false,
        })
    }

    /// One scan of the direct-pin keys at `now`: `closed(k)` reads key
    /// `k`'s switch.
    pub fn scan(&mut self, now: Time, closed: &mut dyn FnMut(u16) -> bool) {
        self.boundary.scan(now, closed);
    }

    /// Encoder `encoder`'s phases, read at `now`.
    pub fn phases(&mut self, now: Time, encoder: u16, a: bool, b: bool) {
        self.boundary.phases(now, encoder, a, b);
    }

    /// A host event that arrived at `now`; `false` if this scan takes no
    /// more, and the caller gives it again at the next.
    pub fn host(&mut self, now: Time, event: HostEvent) -> bool {
        self.boundary.host(now, event)
    }

    /// The host connected, in the report protocol.
    pub fn connect(&mut self, now: Time) {
        self.delivery.connect(now);
    }

    pub fn disconnect(&mut self, now: Time) {
        self.delivery.disconnect(now);
    }

    /// The host suspended: delivery stops, and the program sees the
    /// host event (Rule 3.4). `false` if this scan takes no more host
    /// events: the caller gives it again at the next scan, which only
    /// repeats delivery's part.
    pub fn suspend(&mut self, now: Time) -> bool {
        self.delivery.suspend(now);
        self.boundary.host(now, HostEvent::Suspend)
    }

    /// The host resumed; `false` as for [`Keyboard::suspend`]. Repeating
    /// it restarts delivery once more, which delivers the current
    /// reports again (Rule 4.21).
    pub fn resume(&mut self, now: Time) -> bool {
        self.delivery.resume(now);
        self.boundary.host(now, HostEvent::Resume)
    }

    /// The host chose `protocol` (Rule 4.22).
    pub fn protocol(&mut self, now: Time, protocol: Protocol) {
        self.delivery.protocol(now, protocol);
    }

    /// Processes everything the boundary lets through at `now`: each
    /// batch of input events, then the timers up to the horizon; each
    /// indicator change goes to `indicator`, every other output to
    /// delivery. Gives `bootloader` or `reset` once it may take effect
    /// (Rule 6.9).
    pub fn step(&mut self, now: Time, indicator: &mut dyn FnMut(u16, bool)) -> Option<Action> {
        let Keyboard {
            rt,
            interp,
            boundary,
            delivery,
            started,
        } = self;
        let horizon = boundary.release(now, &mut |t, batch: &mut [Input]| {
            if !*started && t != 0 {
                process(rt, interp, delivery, indicator, 0, &mut []);
            }
            *started = true;
            process(rt, interp, delivery, indicator, t, batch);
        });
        if let Some(h) = horizon {
            if !*started {
                process(rt, interp, delivery, indicator, 0, &mut []);
                *started = true;
            }
            // The timers up to the horizon: nothing at or before it can
            // still arrive (Rule 4.13).
            rt.advance(h.saturating_add(1), interp, &mut |at, o| {
                commit(delivery, indicator, at, o)
            });
            delivery.settle(h);
        }
        delivery.action()
    }

    /// The next report for the host at `now`, if one may be delivered.
    pub fn poll(&mut self, now: Time) -> Option<Report> {
        self.delivery.poll(now)
    }

    /// Whether to ask a suspended host to resume (Rule 4.21).
    pub fn wake(&mut self) -> bool {
        self.delivery.wake()
    }

    /// The interpreter's fault, if the bytecode turned out ill-formed.
    pub fn fault(&self) -> Option<Fault> {
        self.interp.fault()
    }
}

/// An output of the runtime: an indicator change to `indicator`, the
/// rest to delivery.
fn commit(delivery: &mut Delivery<'_>, indicator: &mut dyn FnMut(u16, bool), at: Time, o: Output) {
    match o {
        Output::Indicator { index, on } => indicator(index, on),
        o => delivery.commit(at, o),
    }
}

/// Processes the batch of timestamp `t`, then settles delivery.
fn process<'a>(
    rt: &mut Runtime<'a, Interp<'a, 'a>>,
    interp: &mut Interp<'a, 'a>,
    delivery: &mut Delivery<'_>,
    indicator: &mut dyn FnMut(u16, bool),
    t: Time,
    batch: &mut [Input],
) {
    rt.process(t, batch, interp, &mut |at, o| {
        commit(delivery, indicator, at, o)
    });
    delivery.settle(t);
}
