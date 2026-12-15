//! Running a test program on the runtime.
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_interp::Interp;
use jobo_runtime::{ActivationSlot, ClaimSlot, Input, Output, Runtime, ScopedSlot, State, Time};

/// A row: inputs at a time, or an advance to a time.
pub enum Row {
    At(Time, Vec<Input>),
    Advance(Time),
}

/// Runs `ir` over `rows`; gives the outputs.
pub fn run(ir: &jobo_ir::Program, rows: &[Row]) -> Vec<(Time, Output)> {
    let mut interp = Interp::new(ir);
    let mut acts = vec![ActivationSlot::default(); 16];
    let mut claims = vec![ClaimSlot::default(); 32];
    let mut deferred =
        vec![jobo_runtime::DeferredSlot::default(); 2 * ir.deferral_capacity as usize];
    let (offsets, initial) = jobo_scenario::state_words(ir);
    let widest = offsets.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0);
    let mut base = initial.clone();
    let mut scoped = vec![ScopedSlot::default(); 16 * ir.states.len() * 2];
    let mut values = vec![0; scoped.len() * widest as usize];
    let mut rt = Runtime::new(
        ir.indicators,
        &mut acts,
        &mut claims,
        &mut deferred,
        State::new(&offsets, &initial, &mut base, &mut scoped, &mut values),
    );
    let mut got = Vec::new();
    for row in rows {
        let out = &mut |t, o| got.push((t, o));
        match row {
            Row::At(t, batch) => rt.process(*t, &mut batch.clone(), &mut interp, out),
            Row::Advance(t) => rt.advance(*t, &mut interp, out),
        }
    }
    got
}
