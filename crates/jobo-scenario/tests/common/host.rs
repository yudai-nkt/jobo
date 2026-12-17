//! Running a program with delivery and a host that reads one report
//! per millisecond (plan 5b, Task 4).
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_bytecode::Bytecode;
use jobo_delivery::{Delivery, Protocol, Report, backlog_len};
use jobo_ir::to_bytecode;
use jobo_runtime::{HostEvent, Input, Output, Time};
use jobo_scenario::Buffers;

pub const MS: Time = 1000;

/// What happens at a time.
#[derive(Debug, Clone, Copy)]
pub enum Event {
    Input(Input),
    Connect,
    Disconnect,
    /// Also a host event for the runtime (Rule 4.24).
    Suspend,
    Resume,
    Protocol(Protocol),
}

/// Commits `outs` in order, settling each timestamp when the next
/// begins and the last at the end.
fn feed(d: &mut Delivery<'_>, outs: &mut Vec<(Time, Output)>) {
    let mut last: Option<Time> = None;
    for (t, o) in outs.drain(..) {
        if let Some(l) = last.filter(|l| *l != t) {
            d.settle(l);
        }
        d.commit(t, o);
        last = Some(t);
    }
    if let Some(l) = last {
        d.settle(l);
    }
}

/// The reports the host gets from `ir` when `events` (sorted by time)
/// happen; with `connected`, the host connects at 0. The backlog is the
/// burst's (`backlog_len`). At each time: the timers due before it, the
/// connection, the protocol events, the suspension, then the inputs and the
/// timers due at it, then `settle`; on each whole millisecond up to
/// `until`, the host reads at most one report.
pub fn delivered(
    ir: &jobo_ir::Program,
    events: &[(Time, Event)],
    connected: bool,
    min_interval: Time,
    until: Time,
) -> Vec<(Time, Report)> {
    let bytes = to_bytecode(ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    let info = code.info().expect("Info");
    let mut queue = vec![(0, Report::default()); backlog_len(info.burst)];
    let mut d = Delivery::from_bytecode(&code, min_interval, &mut queue).expect("delivery starts");
    let mut buffers = Buffers::new(&code).expect("the storage is sized");
    let (mut rt, mut interp) = buffers.run(code).expect("the interpreter starts");
    if connected {
        d.connect(0);
    }
    let mut times: Vec<Time> = (0..=until / MS).map(|i| i * MS).collect();
    times.extend(events.iter().map(|e| e.0));
    times.sort_unstable();
    times.dedup();
    let mut outs: Vec<(Time, Output)> = Vec::new();
    let mut got = Vec::new();
    for t in times {
        rt.advance(t, &mut interp, &mut |at, o| outs.push((at, o)));
        feed(&mut d, &mut outs);
        let now: Vec<Event> = events.iter().filter(|e| e.0 == t).map(|e| e.1).collect();
        let mut batch = Vec::new();
        // The caller's order: connection, protocol, suspension, inputs.
        for e in &now {
            match e {
                Event::Connect => d.connect(t),
                Event::Disconnect => d.disconnect(t),
                _ => {}
            }
        }
        for e in &now {
            if let Event::Protocol(p) = e {
                d.protocol(t, *p);
            }
        }
        for e in &now {
            match e {
                Event::Suspend => {
                    d.suspend(t);
                    batch.push(Input::Host(HostEvent::Suspend));
                }
                Event::Resume => {
                    d.resume(t);
                    batch.push(Input::Host(HostEvent::Resume));
                }
                Event::Input(i) => batch.push(*i),
                Event::Connect | Event::Disconnect | Event::Protocol(_) => {}
            }
        }
        let out = &mut |at, o| outs.push((at, o));
        if !batch.is_empty() {
            rt.process(t, &mut batch, &mut interp, out);
        }
        rt.advance(t + 1, &mut interp, out);
        feed(&mut d, &mut outs);
        d.settle(t);
        if t % MS == 0
            && let Some(r) = d.poll(t)
        {
            got.push((t, r));
        }
    }
    assert_eq!(interp.fault(), None);
    got
}
