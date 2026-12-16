# Milestone 4, Plan 4: Input Boundary — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a `no_std` input boundary turns raw switch readings, encoder phases and host events into the timestamped, ordered batches the runtime takes (Rules 4.11–4.16), configured from the program's bytecode.

**Architecture:**
- **The bytecode carries what the boundary needs.** A new Hardware section holds the scan period, the delivery bound *L*, each key's debounce settings and each encoder's resolution and reversal. Sema already has them for `main`'s hardware; lowering copies them into `ir::Program::hardware`. Pins and indicators join the section in plan 6, with the MCU description.
- **A new crate, `jobo-boundary`** (`#![no_std]`, no allocator, never panics), holds three parts:
  - per-key debounce, with Rule 4.16's keys held at the start of a run;
  - per-encoder decoding of phases into steps (Rule 4.15);
  - the boundary: it holds stamped events until nothing earlier can still arrive, re-stamps late ones, and hands the runtime one batch per timestamp, in timestamp order (Rule 4.13). The runtime orders each batch (Rule 4.14), as it does today.
- **The caller drives it.** Each tick, the firmware (plan 6) gives the scan's readings and the host events that arrived, then calls `release`. That hands over the batches and returns the *horizon*: the latest timestamp at which nothing more can arrive. The firmware then advances the runtime's timers to just past the horizon. Host tests drive it the same way.

**Tech Stack:** Rust; `jobo-sema`, `jobo-ir`, `jobo-bytecode`, the new `jobo-boundary`, `jobo-runtime`, `jobo-scenario` (tests only); CI.

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md), §4.3, §5.4, §5.8, §7 (cited as "design §n"); `docs/spec/04-hardware-layer.md` Rules 4.9, 4.11–4.16 and TVs 4.18–4.25, 4.37, 4.38; `docs/implementation/bytecode-format.md`.

## Decisions made while planning (for the owner's review)

- **The Hardware section is split across plans 4 and 6.** Plan 4 writes the timing facts the boundary reads; plan 6 adds pins and indicators, together with the `nRF52840` description that names them. The format version goes to 4 now and to 5 in plan 6.
  - Splitting lets plan 4's end-to-end tests start the boundary from real bytecode, and takes some work off plan 6, the riskiest plan.
- **Deferred debounce samples the switch once, a debounce duration after its first change; the specification changes to say so** (decided with the owner, 2026-12-16; ch. 4's Concepts and its Decisions, committed before the code).
  - A key's change is first seen at scan time *s*. Its timestamp is *s* (Rule 4.12). At the first scan at or after *s* + *d*:
    - if the switch still reads changed, the change is accepted with timestamp *s*;
    - otherwise it was noise and is dropped.
  - Readings in between are not looked at: by the contract, the contacts may still bounce then (Rule 4.12).
  - The old definition ("stayed in its new state for the debounce duration") restarts the wait on every bounce. It would confirm as late as *s* + 2*d*, past the least *L* (scan period + the longest deferred duration, TV 4.18), so a change that keeps the contract would arrive late (Rule 4.13). Raising the least *L* to 2*d* instead was rejected: it doubles the latency for little gain.
- **Eager debounce** accepts a change at the scan that first sees it, then ignores the switch for *d*.
- **Keys held at the start (Rule 4.16).** The first scan of a run takes each key's reading as its state. A key that reads closed is *silent*: its release is still debounced, but produces no event, and after that the key behaves normally. A bounce while such a key is let go therefore cannot produce a press.
- **Encoder decoding.**
  - The phases (*A*, *B*) move round the cycle 00 → 10 → 11 → 01 → 00 when turning clockwise, so *A* leads. `reversed` swaps the directions.
  - Each valid change adds ±1 to a counter. At +*r* (the resolution), a clockwise step is made and *r* is subtracted; −*r* makes a counter-clockwise step in the same way. Turning back and forth within a detent therefore makes no step.
  - A jump of two positions takes the new position, leaves the counter as it was and makes no step (TV 4.23).
- **The horizon.**
  - At physical time *now*, nothing with a timestamp at or before *H* can still arrive, where *H* is the least of:
    - *now*;
    - 1 µs before the first change still waiting in deferred debounce;
    - *now* − *L*, when events can come over a link.
  - Every batch with a timestamp at or before *H* is released. The caller then advances the runtime's timers to *H* + 1 µs, so timers wait for *L* as Rule 4.13 says.
  - Without a link, a keyboard with eager debounce has *H* = *now*: no wait.
- **Late events and re-stamping (Rule 4.13)** apply only to events that arrive from elsewhere already stamped, which means a link.
  - `arrive(now, stamp, input)` is late if *now* > *stamp* + *L*, or if *stamp* is at or before what was already released.
  - A late event's new timestamp is the later of *now* − *L* and 1 µs after the latest timestamp released or re-stamped. Late events are therefore re-stamped one at a time, in the order they are given.
  - The caller gives one link's events in their original order. Split keyboards are a non-goal (design §2), so `arrive` exists for the rule's unit tests (TVs 4.24, 4.37, 4.38) and for later.
- **Held events are bounded, and the boundary never refuses a release.**
  - The holding storage is sized by `held_capacity`, from the keys, the encoders, *L*, the scan period and whether there is a link. It assumes a per-scan budget:
    - each key changes at most once per scan;
    - each encoder makes at most `STEPS_PER_SCAN = 4` steps; further steps in that scan are lost, which Rule 4.15 allows beyond the reported speed;
    - at most `HOST_PER_SCAN = 4` host events;
    - at most `ARRIVALS_PER_SCAN = 16` link events.
  - Held events span at most *L* plus one scan, so the capacity is the budget times (⌈*L* / scan period⌉ + 1).
  - If the storage is still full, a key's change is not taken: the key keeps its state and the change is seen again at the next scan. `host` and `arrive` return `false`, and the caller gives the event again at its next scan. Nothing panics and no release is lost.
- **No wake-up time is computed.** The firmware scans every scan period (design §5.5), which is never longer than *L*. Idle scanning (Rule 4.17) is out of scope, so a next-wake API would have no user yet.
- **Conformance is unchanged.** Scenario lines stay at the layer boundary (design §5.8). Ch. 4's dynamic TVs 4.18–4.25 run as host tests through bytecode → boundary → runtime (Task 4). Their conformance cases stay pending until after the MVP, when their input form is designed (design §5.8).

## Global Constraints

- **Compiler crates** (`jobo-sema`, `jobo-ir`, `jobo-scenario`): no `format!`, `write!`, print macros or `to_string` outside tests; no code-generating macros; generic helpers with many closures take `&mut dyn FnMut`; they build for `wasm32-unknown-unknown`.
- **`jobo-boundary`, `jobo-bytecode`, `jobo-runtime`, `jobo-interp`:**
  - `#![no_std]`, no allocator; storage comes from the caller as slices;
  - `jobo-boundary` and `jobo-bytecode` never panic, whatever their input;
  - they build for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`.
  - `jobo-boundary` gets `clippy.toml` copied from `jobo-runtime`, `[lints] workspace = true`, and the license fields of the workspace.
- **Time** is `jobo_runtime::Time`, µs. Durations in the bytecode are two words, low then high.
- **Conformance** stays 267 passed, 0 failed, 19 skipped.
- **After every task, these pass:**
  - `cargo test --workspace`;
  - `cargo clippy --workspace --all-targets -- -D warnings`, and CI's wasm32 and thumbv7em clippy steps (with `jobo-boundary` added in Task 2);
  - `cargo run -q -p jobo-cli -- conformance drift` and `… conformance run`.
- **No `grep`, `rg` or similar:** use the LSP, `ast-grep` or Python to search.

## Review Focus

1. **A key held at the start bounces when let go.** It reads closed, open, closed, open across scans within its eager release duration. It must produce no event at all (Task 2, `a_held_key_bouncing_on_release_stays_silent`).
2. **A deferred-debounce glitch shorter than *d*.** It must produce nothing, and must not hold the horizon back after its sample (Task 2, `a_glitch_is_dropped`; Task 3, `the_horizon_moves_on_after_a_glitch`).
3. **Time never goes back.** Over many mixed timelines (scans, deferred keys, host events and late arrivals), every released timestamp is greater than the last released one and greater than the last horizon. Driving a real runtime with them never hits its "time went back" panic (Task 3, `released_times_only_grow`; Task 4 runs the runtime).
4. **Full holding storage.** With storage one short of `held_capacity`, or with more host events in a scan than the budget, nothing panics. Every key change is still released, later (Task 3, `a_full_store_delays_and_never_loses`).
5. **Damaged Hardware sections.** These include a bad mode word, a resolution of 3, and counts that differ from Info. The reader gives `None`, and `jobo-scenario`'s garbled test still never panics (Task 1, `a_bad_hardware_section_is_refused`; the garbled test runs over the new section unchanged).

---

### Task 1: The Hardware section

**Files:**
- Modify: `crates/jobo-bytecode/src/format.rs` (section 12, `VERSION = 4`, `SECTIONS = 12`; the types below), `crates/jobo-bytecode/src/lib.rs`
- Modify: `crates/jobo-ir/src/lib.rs` (`Program::hardware`), `crates/jobo-ir/src/bytecode.rs` (write and read back)
- Modify: `crates/jobo-sema/src/assembly.rs` (give `main`'s hardware declaration), `crates/jobo-sema/src/lib.rs`, `crates/jobo-sema/src/lower/mod.rs` (fill `hardware`), `crates/jobo-sema/src/hardware/wiring.rs` (drop the `dead_code` expectations this makes stale)
- Modify: `docs/implementation/bytecode-format.md`
- Test: `crates/jobo-sema/tests/hardware.rs`, `crates/jobo-ir/tests/bytecode.rs`, `crates/jobo-bytecode/tests/header.rs` (and a new `hardware.rs` there)

**Interfaces:**
- Produces (jobo-bytecode):
  - `pub enum Mode { Eager, Deferred }`;
  - `pub struct Debounce { pub mode: Mode, pub duration: u64 }`;
  - `pub struct KeySetting { pub press: Debounce, pub release: Debounce }`;
  - `pub struct EncoderSetting { pub resolution: u8, pub reversed: bool }`;
  - `pub struct Timing { pub scan_period: u64, pub latency: u64 }`.
  - All of them `Debug, Clone, Copy, PartialEq, Eq`.
- Produces (jobo-bytecode), on `Bytecode`:
  - `fn timing(&self) -> Option<Timing>`;
  - `fn key_setting(&self, k: u32) -> Option<KeySetting>`;
  - `fn encoder_setting(&self, e: u32) -> Option<EncoderSetting>`.
  - Each gives `None` when:
    - the section's key or encoder count differs from Info's;
    - a mode word is not 0 (eager) or 1 (deferred);
    - a resolution is not 1, 2 or 4;
    - a reversal word is not 0 or 1;
    - the scan period is 0;
    - the index is out of range.
- Section layout: `scan_period (2 words), latency (2), nkeys, per key [press mode, press duration (2), release mode, release duration (2)], nencoders, per encoder [resolution, reversed]`.
- Produces (jobo-ir): `pub struct Hardware { pub timing: Timing, pub keys: Vec<KeySetting>, pub encoders: Vec<EncoderSetting> }`, `Default`, and `Program::hardware: Hardware`.
  - `to_bytecode` writes the section as it is; `from_bytecode` reads it back.
  - A `Program` whose `hardware` counts differ from `keys`/`encoders`, as hand-built test programs have, still encodes. Its section then reads as `None`. The scenario driver does not read the section.
- Produces (jobo-sema): lowering fills `hardware` from `main`'s hardware declaration.
  - `scan_period` is the MCU's.
  - `latency` is the declared `latency`, or else `least_latency`.
  - Each key's setting is its own `debounce`, or else the declaration's default.
  - The encoders come in declaration order.
  - `assembly::check` returns `main`'s hardware `DeclId`, and `lower::lower` and `lower::lower_tests` take it.

- [ ] **Step 0: Commit the specification change on its own** (`docs/spec/04-hardware-layer.md`: the definition of deferred debounce in Concepts, and a dated entry in Decisions): `docs(spec): deferred debounce reads the switch once`.
- [ ] **Step 1: Write the failing tests.**
  - `jobo-sema`, `the_hardware_reaches_the_ir`:
    - setup: two keys, `K1` with `debounce: debounce(press: deferred(5ms), release: eager(3ms))`; the default `debounce(press: eager(5ms), release: eager(5ms))`; one encoder with `resolution: 2, reversed: true`; no `latency`;
    - expect `keys[0]` eager 5000 / eager 5000, `keys[1]` deferred 5000 / eager 3000;
    - expect `encoders == [EncoderSetting { resolution: 2, reversed: true }]`;
    - expect `timing == Timing { scan_period: 1000, latency: 6000 }`;
    - with `latency: 20ms` added, `timing.latency == 20000`.
  - `jobo-ir`, `hardware_round_trips`: that program's `from_bytecode(to_bytecode(p))` equals `p`.
  - `jobo-bytecode`, `a_bad_hardware_section_is_refused`: from a good bytecode, change one word at a time and reseal. Each case reads as `None` from its accessor:
    - a press-mode word set to 2;
    - a resolution set to 3;
    - the key count set to one more than Info's;
    - the scan period set to 0.
  - `jobo-bytecode`, header test: `VERSION == 4` and `SECTIONS == 12`.
- [ ] **Step 2: Run them; they fail** (no `hardware` field or accessors yet).
- [ ] **Step 3: Implement** the types, the section and its writer and reader, the lowering, and the `assembly` return value.
- [ ] **Step 4: Run the task's tests, then the whole suite and the checks of Global Constraints; all pass.** The garbled test (`jobo-scenario/tests/garbled.rs`) now also damages the new section and must still pass.
- [ ] **Step 5: Document section 12, `VERSION = 4`, in `bytecode-format.md`; commit** `feat: the hardware's timing in the bytecode (Rules 4.11, 4.13, 4.15)`.

### Task 2: `jobo-boundary`: keys and encoders

**Files:**
- Create: `crates/jobo-boundary/Cargo.toml`, `crates/jobo-boundary/clippy.toml`, `crates/jobo-boundary/src/lib.rs`, `src/key.rs`, `src/encoder.rs`
- Modify: `Cargo.toml` (workspace member), `.github/workflows/ci.yml` (add `-p jobo-boundary` to the wasm32 and thumbv7em steps), `CLAUDE.md` (the boundary is linked into every firmware, with the runtime, interpreter and reader)
- Test: `crates/jobo-boundary/tests/key.rs`, `crates/jobo-boundary/tests/encoder.rs`

**Interfaces:**
- Consumes: `jobo_bytecode::{KeySetting, Debounce, Mode, EncoderSetting}`, `jobo_runtime::{Time, Dir}`.
- Produces:
  - `pub struct KeyState` (`Clone, Copy`), with `pub fn new(setting: KeySetting) -> KeyState` and `pub fn read(&mut self, now: Time, closed: bool) -> Option<Change>`.
  - `pub enum Change { Press(Time), Release(Time) }`: the accepted change and its timestamp.
  - `pub fn pending(&self) -> Option<Time>`: the first-seen time of a change waiting in deferred debounce.
  - `pub fn undo(&mut self)`: takes back the change the last `read` gave, so that it is seen again. Task 3 uses it when the storage is full.
  - `pub struct EncoderState` (`Clone, Copy`), with `pub fn new(setting: EncoderSetting) -> EncoderState` and `pub fn read(&mut self, a: bool, b: bool) -> Option<Dir>`.
  - The first `read` of each only takes the initial state and gives `None`.

- [ ] **Step 1: Write the failing tests.** Scans are every 1000 µs, with *d* = 5000 unless named.
  - `eager_press_is_stamped_when_first_seen`: closed at 3000 gives `Press(3000)`. Readings that flip at 4000 and 7000 (within *d*) give nothing. Open at 9000 gives `Release(9000)`.
  - `deferred_press_keeps_its_first_time`: the setting has a deferred press; closed at 3000, then open at 4000, then closed from 5000 on. The scan at 8000 gives `Press(3000)`, and `pending()` was `Some(3000)` until then.
  - `a_glitch_is_dropped`: deferred press; closed at 3000 only, open from 4000 on. The scan at 8000 gives nothing, and `pending()` is `None` after it.
  - `a_key_held_at_the_start_is_silent_until_released` (TV 4.25's shape): closed at the first scan. Nothing comes until a release has been accepted; the next press after that gives `Press`.
  - `a_held_key_bouncing_on_release_stays_silent`: closed at the start, then open, closed, open at 1000, 2000, 3000, then open on. No change is given at all.
  - `undo_gives_the_change_again`: `read` gives `Press(3000)`; `undo()`; the `read` at 4000, still closed, gives `Press(4000)`.
  - Encoder, resolution 4, starting at 00:
    - 10, 11, 01, 00 gives `Some(Cw)` on the fourth read only;
    - the reverse order gives `Ccw`;
    - `reversed: true` swaps them;
    - 10, 00 (there and back) gives nothing.
  - Encoder, `a_jump_is_ignored` (TV 4.23): 00 then 11 gives nothing, and the next valid change counts from 11.
  - Encoder, resolution 1: each valid change is a step.
- [ ] **Step 2: Run them; they fail** (the crate does not exist).
- [ ] **Step 3: Create the crate and implement** `KeyState` and `EncoderState` as the decisions above say.
- [ ] **Step 4: Run them and the checks of Global Constraints; all pass.**
- [ ] **Step 5: Commit** `feat(boundary): debounce, keys held at the start and encoder steps (Rules 4.11, 4.12, 4.15, 4.16)`.

### Task 3: The boundary: holding, horizon, re-stamping

**Files:**
- Create: `crates/jobo-boundary/src/boundary.rs`
- Modify: `crates/jobo-boundary/src/lib.rs`
- Test: `crates/jobo-boundary/tests/boundary.rs`

**Interfaces:**
- Consumes: Task 2's states, plus `jobo_runtime::{Input, Key, Encoder, HostEvent, Time}` and `jobo_bytecode::Bytecode`.
- Produces:
  - `pub const STEPS_PER_SCAN: usize = 4`, `HOST_PER_SCAN: usize = 4`, `ARRIVALS_PER_SCAN: usize = 16`.
  - `pub fn held_capacity(keys: u16, encoders: u16, latency: Time, scan_period: Time, link: bool) -> usize`: the budget times (⌈*L* / scan⌉ + 1).
  - `pub struct Held` (`Clone, Copy, Default`): an input and its timestamp; storage only.
  - `pub struct Boundary<'s>`, with:
    - `pub fn new(latency: Time, link: bool, keys: &'s mut [KeyState], encoders: &'s mut [EncoderState], held: &'s mut [Held]) -> Boundary<'s>`;
    - `pub fn from_bytecode(code: &Bytecode, link: bool, keys, encoders, held) -> Option<Boundary<'s>>`, which fills the states from the Hardware section. It gives `None` if the section is unreadable, or if a slice is shorter than the counts or than `held_capacity`.
    - `pub fn scan(&mut self, now: Time, closed: &mut dyn FnMut(u16) -> bool)`: reads every key once, in declaration order, and starts a new per-scan budget.
    - `pub fn phases(&mut self, now: Time, encoder: u16, a: bool, b: bool)`: may be called several times per scan; each step is stamped `now`.
    - `pub fn host(&mut self, now: Time, event: HostEvent) -> bool`.
    - `pub fn arrive(&mut self, now: Time, stamp: Time, input: Input) -> bool`.
    - `pub fn release(&mut self, now: Time, sink: &mut dyn FnMut(Time, &mut [Input])) -> Time`: hands every held batch with a timestamp at or before the horizon, earliest first, each in arrival order, and returns the horizon. The horizon never decreases.
  - Held events stay sorted by timestamp (stable), so a batch is a contiguous slice of the stored inputs.
  - Calls with a `now` less than an earlier call's are ignored (`false` where a value is returned).

- [ ] **Step 1: Write the failing tests.** Each collects `(Time, Vec<Input>)` from `release`.
  - `eager_keys_are_released_at_once`: eager keys; K0 closes at the scan at 2000. `release(2000)` returns 2000 and gives `[(2000, [Press K0])]`.
  - `a_deferred_key_holds_the_others_back` (TV 4.18's shape): K0 has a deferred press of 5000 and K1 is eager.
    - K0 closes at 1000 and K1 closes at 2000.
    - Every release from 1000 to 5000 gives nothing: the horizon is 999.
    - `release(6000)` gives `(1000, [Press K0])` then `(2000, [Press K1])`.
  - `the_horizon_moves_on_after_a_glitch`: after K0's deferred glitch is dropped at 6000, `release(6000)` returns 6000.
  - `one_scan_gives_one_batch` (TV 4.20's input): K0 opens and K1 closes in the scan at 121000. That gives one batch at 121000 holding both. The runtime orders it.
  - `host_events_keep_their_order`: two host events at one `now` arrive in one batch, in the order given. A fifth host event in one scan returns `false`.
  - `late_arrivals_are_restamped` (TVs 4.24, 4.37, 4.38, with *L* = 10000 and `link: true`):
    - stamp 0 arriving at 10000 keeps 0;
    - stamp 50000 arriving at 60500 becomes 50500;
    - after 25000 has been released, stamp 0 arriving at 30000 becomes 25001;
    - two late events given at one `now` get consecutive stamps.
  - `released_times_only_grow`: a fixed-seed generator (an xorshift written in the test) drives 10 000 random ticks over 4 keys with mixed modes, 1 encoder, host events and `arrive`. Every released timestamp is greater than the previous batch's, and greater than the horizon returned before it.
  - `a_full_store_delays_and_never_loses`:
    - the storage is `held_capacity − 1` long, built with `new` (which does not check);
    - a timeline gives more changes than fit;
    - nothing panics;
    - every key's releases and presses alternate, starting with a press;
    - the count of presses equals the count of closings that lasted longer than *d*.
  - `from_bytecode_reads_the_settings`: a compiled program with a deferred key and an encoder; the boundary built from its bytecode behaves like one built by hand.
- [ ] **Step 2: Run them; they fail.**
- [ ] **Step 3: Implement** `Boundary` and `held_capacity`.
- [ ] **Step 4: Run them and the checks of Global Constraints; all pass.**
- [ ] **Step 5: Commit** `feat(boundary): hold events for the delivery bound and re-stamp late ones (Rules 4.13, 4.14)`.

### Task 4: From switches to outputs

**Files:**
- Modify: `crates/jobo-scenario/Cargo.toml` (`jobo-boundary` as a dev-dependency)
- Create: `crates/jobo-scenario/tests/boundary.rs` (the TVs), with a helper in `crates/jobo-scenario/tests/common/` that drives bytecode → boundary → runtime
- Modify: `docs/superpowers/plans/2026-12-15-milestone-4-roadmap.md` (the Hardware section split between plans 4 and 6), `docs/superpowers/specs/2026-12-15-milestone-4-device-design.md` (§5.4, a dated note on the shape: the horizon and the caller's tick)

**Interfaces:**
- Consumes: Tasks 1–3, `jobo_scenario::Buffers::run`, `jobo_runtime::Runtime::{process, advance}`.
- Produces (tests only): `fn physical(src: &str, timeline: &[(Time, Physical)], until: Time) -> Vec<(Time, Output)>`.
  - It compiles `src` and starts the boundary from the bytecode.
  - Every 1000 µs it scans. Keys read closed between their `Close` and `Open` times. Host events and encoder phase readings are given at their times.
  - Each batch goes to `process(t, batch)`. After each `release` it calls `advance(horizon + 1)`.
  - `enum Physical { Close(u16), Open(u16), Phases(u16, bool, bool), Host(HostEvent) }`.
  - A key's close and open at times that are not whole milliseconds are seen at the next scan.

- [ ] **Step 1: Write the failing tests**, each from its TV's table, on the Virtual MCU (1 ms scans):
  - `tv_4_18_deferred_debounce_keeps_the_timestamp`: deferred presses 5 ms, eager releases; outputs `kb{A}` and `kb{}` both at 198000.
  - `tv_4_19_a_timeout_waits_for_the_delivery_bound`: `kb{LShift}` at 200000, `kb{}` at 300000.
  - `tv_4_20_a_roll_within_one_scan_reads_as_release_first`: `kb{A}`, `kb{}`, `kb{B}`, all at 121000, then `kb{}` at 180000. `K1` is declared first.
  - `tv_4_21_same_timestamp_order`: TV 4.21's outputs, in its order, at 10000.
  - `tv_4_22_two_steps_in_one_scan`: resolution 1, and two clockwise changes read in the scan at 20000. Two `cc{VolumeUp}, cc{}` pairs at 20000.
  - `tv_4_23_missed_changes_never_reverse`: one detent read fully, then a jump of two. Only `cc{VolumeUp}, cc{}`.
  - `tv_4_25_a_key_held_at_the_start`: TV 4.25's outputs exactly; nothing from K0 before 100000.
- [ ] **Step 2: Run them; they fail** (no helper yet).
- [ ] **Step 3: Write the helper.**
- [ ] **Step 4: Run them and the checks of Global Constraints; all pass. Conformance is unchanged: 267 / 0 / 19.**
- [ ] **Step 5: Update the roadmap and the design note; commit** `test: chapter 4's input vectors through the boundary`, then `docs: plan 4's boundary in the roadmap and the design`.
