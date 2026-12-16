//! Host state, indicators, bootloader and reset (Rules 3.5, 4.24,
//! 4.25, 6.9).

mod double;

use double::{Double, On, Step};
use jobo_runtime::{
    ActivationSlot, ClaimSlot, HostEvent, HostLed, HostState, Input, Item, Key, KeyboardReport,
    Output, Runtime, Source, State, Time,
};

const A: u8 = 4;
const B: u8 = 5;

fn k(i: u16) -> Source {
    Source::Key(Key(i))
}

fn kb(keys: &[u8]) -> Output {
    let mut r = KeyboardReport::default();
    for &x in keys {
        r.keys[x as usize / 64] |= 1 << (x % 64);
    }
    Output::Keyboard(r)
}

fn caps(h: &HostState) -> bool {
    h.led(HostLed::Caps)
}

fn hold(item: Item) -> Vec<Step> {
    vec![
        Step::Claim(item),
        Step::Wait(vec![(On::ReleaseSelf, vec![])], None),
    ]
}

const CAPS_ON: Input = Input::Host(HostEvent::Led(HostLed::Caps, true));

/// Runs `rows` with `indicators` bindings; `restart_after` restarts the
/// run after that row.
fn run(
    d: &mut Double,
    indicators: &[fn(&HostState) -> bool],
    rows: &[(Time, Vec<Input>)],
    restart_after: Option<usize>,
) -> Vec<(Time, Output)> {
    d.indicators = indicators.to_vec();
    let mut acts = vec![ActivationSlot::default(); 8];
    let mut claims = [ClaimSlot::default(); 16];
    let mut deferred = vec![jobo_runtime::DeferredSlot::default(); 16];
    let mut rt = Runtime::new(
        indicators.len() as u16,
        &mut acts,
        &mut claims,
        &mut deferred,
        8,
        State::new(&[0], &[], &mut [], &mut [], &mut []),
    );
    let mut got = Vec::new();
    for (i, (t, batch)) in rows.iter().enumerate() {
        rt.process(*t, &mut batch.clone(), d, &mut |t, o| got.push((t, o)));
        if restart_after == Some(i) {
            rt.restart();
        }
    }
    got
}

#[test]
fn a_host_event_updates_host_state_before_delivery() {
    let watcher = vec![Step::Wait(
        vec![(
            On::Host(HostEvent::Led(HostLed::Caps, true)),
            vec![Step::Note],
        )],
        None,
    )];
    let mut d = Double::new(&[(k(0), watcher)]);
    let got = run(
        &mut d,
        &[caps],
        &[(0, vec![Input::Press(Key(0))]), (5, vec![CAPS_ON])],
        None,
    );
    assert!(
        d.notes[0].led(HostLed::Caps),
        "the activation saw `host.caps_lock` already on"
    );
    assert_eq!(got, [(5, Output::Indicator { index: 0, on: true })]);
}

#[test]
fn host_events_output_no_report() {
    let mut d = Double::new(&[]);
    let got = run(
        &mut d,
        &[],
        &[(5, vec![CAPS_ON, Input::Host(HostEvent::Suspend)])],
        None,
    );
    assert_eq!(got, []);
}

#[test]
fn indicators_after_reports_and_only_on_change() {
    let mut d = Double::new(&[(k(0), hold(Item::HostKey(A)))]);
    let got = run(
        &mut d,
        &[caps],
        &[
            (5, vec![CAPS_ON, Input::Press(Key(0))]),
            (6, vec![Input::Host(HostEvent::Led(HostLed::Num, true))]),
        ],
        None,
    );
    assert_eq!(
        got,
        [(5, kb(&[A])), (5, Output::Indicator { index: 0, on: true })]
    );
}

#[test]
fn indicators_in_index_order() {
    let mut d = Double::new(&[]);
    let got = run(&mut d, &[caps, caps], &[(5, vec![CAPS_ON])], None);
    assert_eq!(
        got,
        [
            (5, Output::Indicator { index: 0, on: true }),
            (5, Output::Indicator { index: 1, on: true })
        ]
    );
}

#[test]
fn bootloader_stops_the_step_and_ends_the_run() {
    // Review Focus 5.
    let mut d = Double::new(&[
        (k(0), vec![Step::Claim(Item::HostKey(A)), Step::Bootloader]),
        (k(1), hold(Item::HostKey(B))),
    ]);
    let got = run(
        &mut d,
        &[caps],
        &[
            (5, vec![CAPS_ON, Input::Press(Key(0)), Input::Press(Key(1))]),
            (10, vec![Input::Press(Key(1))]),
        ],
        None,
    );
    assert_eq!(got, [(5, kb(&[A])), (5, Output::Bootloader)]);
}

#[test]
fn a_reset_and_a_new_run() {
    let mut d = Double::new(&[
        (k(0), vec![Step::Claim(Item::HostKey(A)), Step::Reset]),
        (k(1), hold(Item::HostKey(B))),
    ]);
    let got = run(
        &mut d,
        &[caps],
        &[
            (5, vec![CAPS_ON, Input::Press(Key(0))]),
            (1, vec![Input::Press(Key(1))]),
        ],
        Some(0),
    );
    // The new run starts empty, at its own time 0: no `A`, Caps off.
    assert_eq!(got, [(5, kb(&[A])), (5, Output::Reset), (1, kb(&[B]))]);
}

fn flag(_: &HostState) -> bool {
    double::FLAG.load(std::sync::atomic::Ordering::SeqCst)
}

#[test]
fn bootloader_from_a_timer_outputs_no_indicator_change() {
    // Final review, Critical 1: the timer's timestamp is not finished.
    let script = vec![Step::Wait(
        vec![(On::After, vec![Step::SetFlag, Step::Bootloader])],
        Some(10),
    )];
    let mut d = Double::new(&[(k(0), script)]);
    d.indicators = vec![flag];
    let mut acts = vec![ActivationSlot::default(); 4];
    let mut claims = [ClaimSlot::default(); 4];
    let mut deferred = vec![jobo_runtime::DeferredSlot::default(); 16];
    let mut rt = Runtime::new(
        1,
        &mut acts,
        &mut claims,
        &mut deferred,
        8,
        State::new(&[0], &[], &mut [], &mut [], &mut []),
    );
    let mut got = Vec::new();
    rt.process(0, &mut [Input::Press(Key(0))], &mut d, &mut |t, o| {
        got.push((t, o))
    });
    rt.advance(100, &mut d, &mut |t, o| got.push((t, o)));
    assert_eq!(got, [(10, Output::Bootloader)]);
}
