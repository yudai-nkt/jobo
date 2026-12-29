//! The boundary: holding events for the delivery bound, the horizon,
//! batches of one timestamp and re-stamping (Rules 4.13, 4.14).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_boundary::{Boundary, EncoderState, Held, KeyState, events_per_scan, held_capacity};
use jobo_bytecode::{Debounce, EncoderSetting, KeySetting, Mode};
use jobo_runtime::{Dir, Encoder, HostEvent, HostLed, Input, Key, Time};

fn setting(press: Mode, release: Mode) -> KeySetting {
    let d = |mode| Debounce {
        mode,
        duration: 5000,
    };
    KeySetting {
        press: d(press),
        release: d(release),
    }
}

const EAGER: (Mode, Mode) = (Mode::Eager, Mode::Eager);

/// Storage for a boundary over `keys` and `encoders`.
struct Store {
    keys: Vec<KeyState>,
    encoders: Vec<EncoderState>,
    stamps: Vec<Time>,
    inputs: Vec<Input>,
}

impl Store {
    fn new(keys: &[(Mode, Mode)], encoders: usize, held: usize) -> Store {
        Store {
            keys: keys
                .iter()
                .map(|&(p, r)| KeyState::new(setting(p, r)))
                .collect(),
            encoders: (0..encoders)
                .map(|_| {
                    EncoderState::new(EncoderSetting {
                        resolution: 1,
                        reversed: false,
                    })
                })
                .collect(),
            stamps: vec![0; held],
            inputs: vec![Input::Press(Key(0)); held],
        }
    }

    fn boundary(&mut self, latency: Time, link: bool) -> Boundary<'_> {
        Boundary::new(
            latency,
            link,
            &mut self.keys,
            &mut self.encoders,
            Held {
                stamps: &mut self.stamps,
                inputs: &mut self.inputs,
            },
        )
    }
}

type Batches = Vec<(Time, Vec<Input>)>;

/// Releases at `now`: the horizon and the batches.
fn release(b: &mut Boundary<'_>, now: Time) -> (Option<Time>, Batches) {
    let mut got = Vec::new();
    let h = b.release(now, &mut |t, batch| got.push((t, batch.to_vec())));
    (h, got)
}

/// Scans at `now` with the keys in `closed` closed.
fn scan(b: &mut Boundary<'_>, now: Time, closed: &[u16]) {
    b.scan(now, &mut |k| closed.contains(&k));
}

fn press(k: u16) -> Input {
    Input::Press(Key(k))
}

fn release_of(k: u16) -> Input {
    Input::Release(Key(k))
}

#[test]
fn eager_keys_are_released_at_once() {
    let mut s = Store::new(&[EAGER, EAGER], 0, 64);
    let mut b = s.boundary(1000, false);
    scan(&mut b, 1000, &[]);
    assert_eq!(release(&mut b, 1000), (Some(1000), vec![]));
    scan(&mut b, 2000, &[0]);
    assert_eq!(
        release(&mut b, 2000),
        (Some(2000), vec![(2000, vec![press(0)])])
    );
}

#[test]
fn a_deferred_key_holds_the_others_back() {
    // TV 4.18's shape: K0's presses are deferred, K1 is eager.
    let mut s = Store::new(&[(Mode::Deferred, Mode::Eager), EAGER], 0, 64);
    let mut b = s.boundary(6000, false);
    scan(&mut b, 0, &[]);
    release(&mut b, 0);
    for t in (1000..=5000).step_by(1000) {
        let closed: &[u16] = if t >= 2000 { &[0, 1] } else { &[0] };
        scan(&mut b, t, closed);
        assert_eq!(release(&mut b, t), (Some(999), vec![]), "at {t}");
    }
    scan(&mut b, 6000, &[0, 1]);
    assert_eq!(
        release(&mut b, 6000),
        (
            Some(6000),
            vec![(1000, vec![press(0)]), (2000, vec![press(1)])]
        )
    );
}

#[test]
fn the_horizon_moves_on_after_a_glitch() {
    let mut s = Store::new(&[(Mode::Deferred, Mode::Eager)], 0, 64);
    let mut b = s.boundary(6000, false);
    scan(&mut b, 0, &[]);
    scan(&mut b, 1000, &[0]);
    assert_eq!(release(&mut b, 1000).0, Some(999));
    for t in (2000..=6000).step_by(1000) {
        scan(&mut b, t, &[]);
    }
    assert_eq!(release(&mut b, 6000), (Some(6000), vec![]));
}

#[test]
fn one_scan_gives_one_batch() {
    // TV 4.20's input: K0 opens and K1 closes before one scan.
    let mut s = Store::new(&[EAGER, EAGER], 0, 64);
    let mut b = s.boundary(1000, false);
    scan(&mut b, 0, &[]);
    scan(&mut b, 1000, &[0]);
    release(&mut b, 1000);
    scan(&mut b, 121000, &[1]);
    let (_, got) = release(&mut b, 121000);
    assert_eq!(got, [(121000, vec![release_of(0), press(1)])]);
}

#[test]
fn host_events_keep_their_order() {
    let mut s = Store::new(&[EAGER], 0, 64);
    let mut b = s.boundary(1000, false);
    scan(&mut b, 0, &[]);
    let on = HostEvent::Led(HostLed::Caps, true);
    let off = HostEvent::Led(HostLed::Caps, false);
    assert!(b.host(500, on));
    assert!(b.host(500, off));
    assert!(b.host(500, on));
    assert!(b.host(500, off));
    // A fifth in one scan waits for the next.
    assert!(!b.host(500, on));
    let (_, got) = release(&mut b, 500);
    assert_eq!(
        got,
        [(
            500,
            vec![
                Input::Host(on),
                Input::Host(off),
                Input::Host(on),
                Input::Host(off)
            ]
        )]
    );
    scan(&mut b, 1000, &[]);
    assert!(b.host(1000, on));
}

#[test]
fn late_arrivals_are_restamped() {
    // TVs 4.24, 4.37 and 4.38: a link, L = 10 ms.
    let mut s = Store::new(&[EAGER, EAGER], 0, 256);
    let mut b = s.boundary(10000, true);
    // TV 4.37: arriving exactly at 0 + L keeps its timestamp.
    assert!(b.arrive(10000, 0, press(0)));
    assert_eq!(release(&mut b, 10000), (Some(0), vec![(0, vec![press(0)])]));
    // 0.5 ms after 50 + L: late, re-stamped 60.5 − L.
    assert!(b.arrive(60500, 50000, release_of(0)));
    assert_eq!(
        release(&mut b, 60500),
        (Some(50500), vec![(50500, vec![release_of(0)])])
    );
    // TV 4.38: K0's press at 25 ms is processed; then RA's press,
    // stamped 0, arrives: it is re-stamped 1 µs after 25 ms.
    let mut s = Store::new(&[EAGER, EAGER], 0, 256);
    let mut b = s.boundary(10000, true);
    assert!(b.arrive(35000, 25000, press(1)));
    assert_eq!(release(&mut b, 35000).0, Some(25000));
    assert!(b.arrive(35000, 0, press(0)));
    assert_eq!(
        release(&mut b, 36001),
        (Some(26001), vec![(25001, vec![press(0)])])
    );
    // TV 4.38's other outcome: not yet processed, so re-stamped a − L.
    let mut s = Store::new(&[EAGER, EAGER], 0, 256);
    let mut b = s.boundary(10000, true);
    scan(&mut b, 0, &[]);
    scan(&mut b, 25000, &[0]);
    assert!(b.arrive(30000, 0, press(1)));
    let (_, got) = release(&mut b, 35000);
    assert_eq!(got, [(20000, vec![press(1)]), (25000, vec![press(0)])]);
    // Two late events at one time get consecutive timestamps.
    let mut s = Store::new(&[EAGER, EAGER], 0, 256);
    let mut b = s.boundary(10000, true);
    assert!(b.arrive(90000, 1000, release_of(0)));
    assert!(b.arrive(90000, 1000, release_of(1)));
    let (_, got) = release(&mut b, 90001);
    assert_eq!(
        got,
        [(80000, vec![release_of(0)]), (80001, vec![release_of(1)])]
    );
}

/// A fixed-seed generator for the timelines.
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

#[test]
fn released_times_only_grow() {
    let modes = [
        (Mode::Deferred, Mode::Eager),
        EAGER,
        (Mode::Eager, Mode::Deferred),
        (Mode::Deferred, Mode::Deferred),
    ];
    let latency = 6000;
    let cap = held_capacity(4, 1, latency, 1000, true);
    let mut s = Store::new(&modes, 1, cap);
    let mut b = s.boundary(latency, true);
    let mut rng = XorShift(0x2545_F491_4F6C_DD1D);
    let mut closed = [false; 4];
    let mut phase = 0u8;
    let mut last: Option<Time> = None;
    let mut horizon: Option<Time> = None;
    for tick in 0..10_000u64 {
        let now = tick * 1000;
        for c in closed.iter_mut() {
            if rng.below(8) == 0 {
                *c = !*c;
            }
        }
        b.scan(now, &mut |k| closed[k as usize]);
        for _ in 0..rng.below(3) {
            phase = (phase + if rng.below(2) == 0 { 1 } else { 3 }) % 4;
            let (a, bb) =
                [(false, false), (true, false), (true, true), (false, true)][phase as usize];
            b.phases(now, 0, a, bb);
        }
        if rng.below(10) == 0 {
            b.host(now, HostEvent::Suspend);
        }
        if rng.below(10) == 0 {
            let stamp = now.saturating_sub(rng.below(20_000));
            b.arrive(now, stamp, press(rng.below(4) as u16));
        }
        let h = b.release(now, &mut |t, _| {
            assert!(last.is_none_or(|l| t > l), "{t} after {last:?}");
            assert!(
                horizon.is_none_or(|h| t > h),
                "{t} at or before {horizon:?}"
            );
            last = Some(t);
        });
        if let (Some(old), Some(new)) = (horizon, h) {
            assert!(new >= old);
        }
        horizon = h.or(horizon);
    }
}

#[test]
fn a_full_store_delays_and_never_loses() {
    let keys = [EAGER; 4];
    let cap = held_capacity(4, 0, 1000, 1000, false);
    let mut s = Store::new(&keys, 0, cap - 1);
    let mut b = s.boundary(1000, false);
    // Host events fill the store between releases, so key changes find
    // it full and wait for later scans.
    let mut got: Vec<(Time, Input)> = Vec::new();
    let mut closed = [false; 4];
    let mut flips = 0;
    for tick in 0..400u64 {
        let now = tick * 1000;
        for _ in 0..6 {
            b.host(now, HostEvent::Resume);
        }
        if tick % 8 == 3 {
            closed.iter_mut().for_each(|c| *c = !*c);
            flips += 1;
        }
        b.scan(now, &mut |k| closed[k as usize]);
        if tick % 4 == 0 {
            b.release(now, &mut |t, batch| {
                got.extend(batch.iter().map(|&i| (t, i)))
            });
        }
    }
    b.release(1_000_000, &mut |t, batch| {
        got.extend(batch.iter().map(|&i| (t, i)))
    });
    let mut delayed = false;
    for k in 0..4u16 {
        let mine: Vec<(Time, Input)> = got
            .iter()
            .copied()
            .filter(|(_, i)| matches!(i, Input::Press(Key(x)) | Input::Release(Key(x)) if *x == k))
            .collect();
        assert_eq!(mine.len(), flips, "key {k}");
        for (n, (t, i)) in mine.iter().enumerate() {
            let want = if n % 2 == 0 { press(k) } else { release_of(k) };
            assert_eq!(*i, want, "key {k}, change {n}");
            delayed |= t % 8000 != 3000;
        }
    }
    assert!(delayed, "the store never filled");
}

#[test]
fn steps_beyond_the_budget_are_lost() {
    let mut s = Store::new(&[], 1, 64);
    let mut b = s.boundary(1000, false);
    scan(&mut b, 0, &[]);
    b.phases(0, 0, false, false);
    let cycle = [(true, false), (true, true), (false, true), (false, false)];
    scan(&mut b, 1000, &[]);
    for (a, bb) in cycle.iter().chain(cycle.iter()) {
        b.phases(1000, 0, *a, *bb);
    }
    let (_, got) = release(&mut b, 1000);
    assert_eq!(got, [(1000, vec![Input::Step(Encoder(0), Dir::Cw); 4])]);
}

#[test]
fn held_capacity_follows_the_budget() {
    // Per scan: each key once, four steps per encoder, four host events,
    // sixteen link events; over L / scan + 1 scans.
    assert_eq!(held_capacity(2, 1, 6000, 1000, false), (2 + 4 + 4) * 7);
    assert_eq!(held_capacity(2, 1, 6000, 1000, true), (2 + 4 + 4 + 16) * 7);
}

#[test]
fn a_full_store_never_stalls_a_deferred_key() {
    // Final review of plan 4: a deferred change confirmed when the store
    // is full of later events used to be taken back for good, holding
    // the horizon before it.
    let mut s = Store::new(&[(Mode::Deferred, Mode::Eager)], 0, 4);
    let mut b = s.boundary(6000, false);
    scan(&mut b, 0, &[]);
    release(&mut b, 0);
    for _ in 0..4 {
        b.host(1000, HostEvent::Suspend);
    }
    let mut got: Vec<(Time, Input)> = Vec::new();
    let mut horizon = None;
    for tick in 1..100u64 {
        let now = tick * 1000;
        scan(&mut b, now, &[0]);
        let (h, batches) = release(&mut b, now);
        horizon = h;
        for (t, batch) in batches {
            got.extend(batch.into_iter().map(|i| (t, i)));
        }
    }
    assert_eq!(horizon, Some(99000));
    let presses: Vec<_> = got.iter().filter(|(_, i)| *i == press(0)).collect();
    assert_eq!(presses.len(), 1, "{got:?}");
}

#[test]
fn the_events_of_one_scan() {
    // Each key one, four steps per encoder, four host events, sixteen
    // from a link; a step is a press and a release, and so may be one
    // from a link.
    assert_eq!(events_per_scan(6, 0, false), 10);
    assert_eq!(events_per_scan(2, 1, true), 2 + 2 * 4 + 4 + 2 * 16);
}

#[test]
fn the_held_capacity_is_the_events_of_the_scans_in_the_bound() {
    // 6 ms over 1 ms scans: seven scans.
    assert_eq!(held_capacity(6, 0, 6000, 1000, false), 7 * 10);
    assert_eq!(held_capacity(2, 1, 0, 1000, true), 26);
}
