//! Running a scenario on the runtime, and comparing what it outputs
//! with what its lines expect.

use std::collections::BTreeSet;

use jobo_ir::{Expected, Program, Scenario, ScenarioInput};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, Dir, Encoder, HostEvent, HostLed, Input, Key, Output, Runtime,
    ScopedSlot, State,
};

use jobo_interp::{Fault, Interp};

/// The slots a scenario runs with. Milestone 1 runs on the development
/// machine, so these are generous rather than the program's bounds.
const ACTIVATIONS: usize = 64;
const CLAIMS: usize = 256;

/// Runs `s` on `program`, simulating the keyboard: timestamp 0 first,
/// then the lines; lines with one timestamp are one batch; a line
/// without input lets the timers up to its time expire. It stops after
/// the last line, or at `bootloader`. It fails if the IR turned out
/// ill-formed.
///
/// After `reset`, a new run starts at the reset's step time (Rule 6.9),
/// and a key held through it produces no input event until it has been
/// seen open (Rule 4.16). A test block's scenario stops at the end of
/// the run instead (Rule 6.12): see [`run_with`].
pub fn run_scenario(program: &Program, s: &Scenario) -> Result<Vec<(u64, Output)>, Fault> {
    run_with(program, s, AfterReset::NewRun)
}

/// What a scenario's run does after `reset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterReset {
    /// A new run starts, as on a keyboard (Rule 6.9).
    NewRun,
    /// The scenario ends: later input is not processed (Rule 6.12).
    Stop,
}

/// Runs `s` on `program` as [`run_scenario`] does, with `after_reset`
/// saying whether a reset starts a new run.
pub fn run_with(
    program: &Program,
    s: &Scenario,
    after_reset: AfterReset,
) -> Result<Vec<(u64, Output)>, Fault> {
    let mut interp = Interp::new(program);
    let mut acts = vec![ActivationSlot::default(); ACTIVATIONS];
    let mut claims = vec![ClaimSlot::default(); CLAIMS];
    let mut deferred =
        vec![jobo_runtime::DeferredSlot::default(); 2 * program.deferral_capacity as usize];
    // At most one scoped write (Rule 7.27) and one scoped add (Rule 8.8)
    // per variable per activation.
    let (offsets, initial) = state_words(program);
    let widest = offsets.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0);
    let mut base = initial.clone();
    let mut scoped = vec![ScopedSlot::default(); ACTIVATIONS * program.states.len() * 2];
    let mut values = vec![0; scoped.len() * widest as usize];
    let mut rt = Runtime::new(
        program.indicators,
        &mut acts,
        &mut claims,
        &mut deferred,
        State::new(&offsets, &initial, &mut base, &mut scoped, &mut values),
    );
    let mut got = Vec::new();
    // The switches: the keys whose last line is a press, and those held
    // since the start of the current run (Rule 4.16).
    let mut down = BTreeSet::new();
    let mut held = BTreeSet::new();
    // A scenario runs at least to the end of timestamp 0 (Rule 6.12),
    // where the bindings are first evaluated (Rule 4.25).
    if s.lines.first().is_none_or(|l| l.at != 0) {
        rt.process(0, &mut [], &mut interp, &mut |t, o| got.push((t, o)));
    }
    let mut i = 0;
    let stop = |got: &[(u64, Output)]| {
        ended(got, Output::Bootloader)
            || (after_reset == AfterReset::Stop && ended(got, Output::Reset))
    };
    while i < s.lines.len() && !stop(&got) {
        let at = s.lines[i].at;
        let mut inputs = Vec::new();
        while i < s.lines.len() && s.lines[i].at == at {
            if let Some(input) = s.lines[i].input {
                inputs.push(input);
            }
            i += 1;
        }
        // A timer before `at` may reset: the batch then belongs to the
        // new run, and the keys down before it are held.
        loop {
            let before = got.len();
            rt.advance(at, &mut interp, &mut |t, o| got.push((t, o)));
            let Some(t) = reset_at(&got[before..]) else {
                break;
            };
            if after_reset == AfterReset::Stop {
                break;
            }
            held.clone_from(&down);
            new_run(&mut rt, &mut interp, t, &mut got);
        }
        if stop(&got) {
            break;
        }
        let mut batch = Vec::new();
        for &input in &inputs {
            if let ScenarioInput::Release(k) = input
                && held.remove(&k)
            {
                continue;
            }
            batch.push(input_of(input));
        }
        let before = got.len();
        rt.process(at, &mut batch, &mut interp, &mut |t, o| got.push((t, o)));
        for &input in &inputs {
            match input {
                ScenarioInput::Press(k) => {
                    down.insert(k);
                }
                ScenarioInput::Release(k) => {
                    down.remove(&k);
                }
                _ => {}
            }
        }
        // The rest of the batch is lost with the step (Rule 6.9), so the
        // keys down after it are held.
        if let Some(t) = reset_at(&got[before..])
            && after_reset == AfterReset::NewRun
        {
            held.clone_from(&down);
            new_run(&mut rt, &mut interp, t, &mut got);
        }
    }
    match interp.fault() {
        Some(f) => Err(f),
        None => Ok(got),
    }
}

/// Each shared state variable's offset among the words (and the end),
/// and the initial values as words.
pub fn state_words(program: &Program) -> (Vec<u32>, Vec<u32>) {
    let mut offsets = vec![0];
    let mut initial = Vec::new();
    for (v, t) in program.states.iter().zip(&program.state_types) {
        program.encode(v, *t, &mut initial);
        offsets.push(initial.len() as u32);
    }
    (offsets, initial)
}

/// The step time of a `reset` among `outputs`.
fn reset_at(outputs: &[(u64, Output)]) -> Option<u64> {
    outputs
        .iter()
        .find(|(_, o)| *o == Output::Reset)
        .map(|&(t, _)| t)
}

/// Whether the run ended with `end`, the last output.
fn ended(got: &[(u64, Output)], end: Output) -> bool {
    got.last().is_some_and(|(_, o)| *o == end)
}

/// Starts a new run at `t`, its timestamp 0 (Rules 5.18, 6.9).
fn new_run<'p>(
    rt: &mut Runtime<'_, Interp<'p>>,
    interp: &mut Interp<'p>,
    t: u64,
    got: &mut Vec<(u64, Output)>,
) {
    rt.restart();
    interp.restart();
    rt.process(t, &mut [], interp, &mut |t, o| got.push((t, o)));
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
