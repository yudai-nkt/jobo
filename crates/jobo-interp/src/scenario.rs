//! Running a scenario on the runtime, and comparing what it outputs
//! with what its lines expect.

use jobo_ir::{Expected, Program, Scenario, ScenarioInput, Value};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, Dir, Encoder, HostEvent, HostLed, Input, Key, Output, Runtime,
    ScopedSlot, State,
};

use crate::fault::Fault;
use crate::run::Interp;

/// The slots a scenario runs with. Milestone 1 runs on the development
/// machine, so these are generous rather than the program's bounds.
const ACTIVATIONS: usize = 64;
const CLAIMS: usize = 256;

/// Runs `s` on `program`: timestamp 0 first, then the lines; lines with
/// one timestamp are one batch; a line without input lets the timers up
/// to its time expire. It stops after the last line. It fails if the IR
/// turned out ill-formed.
pub fn run_scenario(program: &Program, s: &Scenario) -> Result<Vec<(u64, Output)>, Fault> {
    let mut interp = Interp::new(program);
    let mut acts = vec![ActivationSlot::default(); ACTIVATIONS];
    let mut claims = vec![ClaimSlot::default(); CLAIMS];
    let mut deferred =
        vec![jobo_runtime::DeferredSlot::default(); 2 * program.deferral_capacity as usize];
    // At most one scoped write (Rule 7.27) and one scoped add (Rule 8.8)
    // per variable per activation.
    let mut base = program.states.clone();
    let mut scoped = vec![ScopedSlot::default(); ACTIVATIONS * program.states.len() * 2];
    let mut rt = Runtime::new(
        program.indicators,
        &mut acts,
        &mut claims,
        &mut deferred,
        State::new(&program.states, &mut base, &mut scoped, Value::union_with),
    );
    let mut got = Vec::new();
    // A scenario runs at least to the end of timestamp 0 (Rule 6.12),
    // where the bindings are first evaluated (Rule 4.25).
    if s.lines.first().is_none_or(|l| l.at != 0) {
        rt.process(0, &mut [], &mut interp, &mut |t, o| got.push((t, o)));
    }
    let mut i = 0;
    while i < s.lines.len() {
        let at = s.lines[i].at;
        let mut batch = Vec::new();
        while i < s.lines.len() && s.lines[i].at == at {
            if let Some(input) = s.lines[i].input {
                batch.push(input_of(input));
            }
            i += 1;
        }
        rt.process(at, &mut batch, &mut interp, &mut |t, o| got.push((t, o)));
    }
    match interp.fault() {
        Some(f) => Err(f),
        None => Ok(got),
    }
}

fn input_of(i: ScenarioInput) -> Input {
    let dir = |cw| if cw { Dir::Cw } else { Dir::Ccw };
    match i {
        ScenarioInput::Press(k) => Input::Press(Key(k)),
        ScenarioInput::Release(k) => Input::Release(Key(k)),
        ScenarioInput::Step(e, cw) => Input::Step(Encoder(e), dir(cw)),
        ScenarioInput::Led(l, on) => Input::Host(HostEvent::Led(led(l), on)),
        ScenarioInput::Suspend => Input::Host(HostEvent::Suspend),
        ScenarioInput::Resume => Input::Host(HostEvent::Resume),
    }
}

/// A host LED by its index in `builtin_constants::HOST_LEDS` (the runtime's order).
fn led(i: u8) -> HostLed {
    match i {
        0 => HostLed::Num,
        1 => HostLed::Caps,
        2 => HostLed::Scroll,
        3 => HostLed::Compose,
        _ => HostLed::Kana,
    }
}

/// An output as an expectation states it.
pub fn observed(o: &Output) -> Expected {
    match o {
        Output::Keyboard(r) => {
            let keys = (0..=255u8)
                .filter(|&k| r.keys[k as usize / 64] & (1 << (k % 64)) != 0)
                .collect();
            Expected::Kb { mods: r.mods, keys }
        }
        Output::Consumer(r) => Expected::Cc((0..64u16).filter(|&c| r.0 & (1 << c) != 0).collect()),
        Output::Indicator { index, on } => Expected::Ind(*index, *on),
        Output::Bootloader => Expected::Bootloader,
        Output::Reset => Expected::Reset,
    }
}

/// The first difference between what `s` expects and what was output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// The index of the line it belongs to.
    pub line: usize,
    pub expected: Option<(u64, Expected)>,
    pub got: Option<(u64, Expected)>,
}

/// Compares, in order, every `(time, output)` with the expectations of
/// the lines; `None` when they agree.
pub fn compare(s: &Scenario, got: &[(u64, Output)]) -> Option<Mismatch> {
    let expected: Vec<(usize, u64, &Expected)> = s
        .lines
        .iter()
        .enumerate()
        .flat_map(|(i, l)| l.expect.iter().map(move |e| (i, l.at, e)))
        .collect();
    let n = expected.len().max(got.len());
    for k in 0..n {
        let want = expected.get(k);
        let have = got.get(k).map(|(t, o)| (*t, observed(o)));
        let same = match (want, &have) {
            (Some((_, t, e)), Some((u, f))) => t == u && *e == f,
            _ => false,
        };
        if !same {
            let line = match (want, &have) {
                (Some((i, _, _)), _) => *i,
                (None, Some((t, _))) => s.lines.iter().rposition(|l| l.at <= *t).unwrap_or(0),
                (None, None) => 0,
            };
            return Some(Mismatch {
                line,
                expected: want.map(|(_, t, e)| (*t, (*e).clone())),
                got: have,
            });
        }
    }
    None
}
