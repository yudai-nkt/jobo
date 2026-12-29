//! Running a program from physical switch movements: its bytecode, the
//! input boundary set up from it, and the runtime (plan 4, Task 4).
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_boundary::{Boundary, EncoderState, Held, KeyState, held_capacity};
use jobo_bytecode::{Bytecode, EncoderSetting};
use jobo_ir::to_bytecode;
use jobo_runtime::{HostEvent, Input, Key, Output, Time};
use jobo_scenario::Buffers;

/// The scan period of `Virtual`.
pub const SCAN: Time = 1000;

/// What happens to the hardware at a time.
#[derive(Debug, Clone, Copy)]
pub enum Physical {
    /// Key `k`'s switch closes, or opens.
    Close(u16),
    Open(u16),
    /// Encoder `e`'s phases now read (`a`, `b`). Every scan reads each
    /// encoder: each reading given since the last scan, or else the
    /// phases as they stand.
    Phases(u16, bool, bool),
    /// The host sends an event; given when it arrives.
    Host(HostEvent),
}

/// The outputs of `ir` when the keys in `start` are closed when the run
/// starts and `timeline` happens (sorted by time); scans every
/// [`SCAN`] from 0 to `until`. Each scan: host events up to it, the
/// keys, the phases read since the last scan, then the release; each
/// batch is processed, and the runtime's timers then advanced to just
/// past the horizon.
pub fn physical(
    ir: &jobo_ir::Program,
    start: &[u16],
    timeline: &[(Time, Physical)],
    until: Time,
) -> Vec<(Time, Output)> {
    let bytes = to_bytecode(ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    let info = code.info().expect("Info");
    let timing = code.timing().expect("the Hardware section reads");
    let mut keys = vec![KeyState::default(); info.keys as usize];
    let any = EncoderSetting {
        resolution: 1,
        reversed: false,
    };
    let mut encoders = vec![EncoderState::new(any); info.encoders as usize];
    let cap = held_capacity(
        info.keys,
        info.encoders,
        timing.latency,
        timing.scan_period,
        false,
    );
    let mut stamps = vec![0; cap];
    let mut inputs = vec![Input::Press(Key(0)); cap];
    let mut boundary = Boundary::from_bytecode(
        &code,
        false,
        &mut keys,
        &mut encoders,
        Held {
            stamps: &mut stamps,
            inputs: &mut inputs,
        },
    )
    .expect("the boundary starts");
    let mut buffers = Buffers::new(&code).expect("the storage is sized");
    let (mut rt, mut interp) = buffers.run(code).expect("the interpreter starts");
    let mut closed: Vec<bool> = (0..info.keys).map(|k| start.contains(&k)).collect();
    let mut standing = vec![(false, false); info.encoders as usize];
    let mut got = Vec::new();
    let mut next = 0;
    let mut now = 0;
    while now <= until {
        let mut phases = Vec::new();
        while next < timeline.len() && timeline[next].0 <= now {
            let (t, what) = timeline[next];
            match what {
                Physical::Close(k) => closed[k as usize] = true,
                Physical::Open(k) => closed[k as usize] = false,
                Physical::Phases(e, a, b) => {
                    standing[e as usize] = (a, b);
                    phases.push((e, a, b));
                }
                Physical::Host(h) => assert!(boundary.host(t.max(now - SCAN.min(now)), h)),
            }
            next += 1;
        }
        boundary.scan(now, &mut |k| closed[k as usize]);
        for (e, &(a, b)) in standing.iter().enumerate() {
            let e = e as u16;
            if !phases.iter().any(|p| p.0 == e) {
                boundary.phases(now, e, a, b);
            }
        }
        for (e, a, b) in phases {
            boundary.phases(now, e, a, b);
        }
        let out = &mut |t, o| got.push((t, o));
        let h = boundary.release(now, &mut |t, batch| {
            rt.process(t, batch, &mut interp, out);
        });
        if let Some(h) = h {
            rt.advance(h + 1, &mut interp, out);
        }
        now += SCAN;
    }
    assert_eq!(interp.fault(), None);
    got
}
