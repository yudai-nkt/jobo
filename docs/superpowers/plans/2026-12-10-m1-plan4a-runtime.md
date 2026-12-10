# Milestone 1, Plan 4a: Runtime (Step 1) — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new crate, `jobo-runtime` (`no_std`, no `alloc`), runs the
semantics of chapters 3 and 5 that step 1 of
`docs/implementation/order.md` needs. It takes timestamped input events
and outputs committed report changes, indicator changes, and
`bootloader`/`reset`. Behaviors are supplied through a trait; this plan
tests the runtime with a data-described test double.

**Architecture:**
- **Storage.** The runtime owns no memory. The caller passes slices for
  activations and claims, sized from the program's bounds (Rule 7.27).
- **Behaviors.** The runtime is generic over a `Behaviors`
  implementation. It never matches outcomes: it offers each event to
  each waiting activation, front to back, and the behavior side says
  whether it reacted.
- **Order.** Everything about order is the runtime's: batches of
  same-timestamp inputs (Rule 4.14), steps and timers (Rule 5.4),
  delivery along the queue (Rule 5.5), claims and reports (Rules
  3.13–3.16), and indicators at the end of each timestamp (Rule 4.25).

**Tech Stack:** Rust (workspace, edition 2024), no dependencies. Tests
use `std`.

**Spec:** `docs/spec/`, Rules 3.4, 3.5, 3.9, 3.13–3.16, 4.14, 4.24,
4.25 (evaluation and output), 5.1–5.5, 5.9, 5.12, 5.14, 5.18, 6.9.
Design: `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`
§4.2, §5.2, §5.3.

## Decisions this plan makes (owner-approved in discussion)

- **Plan 4 is split.** 4a is step 1 and is this plan. 4b adds deferring
  and replay (Rules 5.6–5.8, 5.13), `become` and `tap` (Rules 5.10,
  5.11), shared state and scoped writes (Rules 3.6, 6.7), claim-change
  events (Rule 5.15) and output mappings (Rule 5.16). **Before 4b, 4a
  and plan 5 onward are reviewed as a whole.**
- **Storage is passed in as slices** (`&mut [ActivationSlot]`,
  `&mut [ClaimSlot]`). Running out of a slice is a bug of the caller's
  bounds, and the runtime panics with a message naming the slice.
- **Behaviors are a type parameter** (`Runtime<B: Behaviors>`). Each
  binary has one implementation, so nothing is duplicated.
- **The runtime orders same-timestamp inputs** (Rule 4.14). The caller
  gives one batch per timestamp, in arrival order, and the runtime sorts
  it stably:
  1. host events;
  2. releases, by key declaration index;
  3. encoder steps, by encoder index;
  4. presses, by key declaration index.

  The input boundary (later) handles Rule 4.13 only. Design §5.2 and
  §5.3 are reconciled to say so.
- **The behavior side matches outcomes.** `offer` returns whether the
  activation was waiting for the event, with the reaction if so. Guards
  are the behavior side's affair. The interface therefore has no
  guard-evaluation method (design §5.2 is updated).
- **A test double described by data** (`tests/double/`) interprets small
  scripts: claim, end and tap items; waits with outcomes and a timeout;
  finish; bootloader. It stays as the runtime's own unit tests after
  plan 5.

- **Keys held at the start of a run** (Rule 4.16) are the input
  boundary's affair: such a key produces no input event, so the runtime
  never sees it.

### How 4b will fit (written down now, not implemented)

- **Deferral.** Each activation slot gets a range in a caller-given
  `&mut [DeferredSlot]`. The deferral capacity (Rule 5.13) bounds the
  total.
- **Delivery position.** Delivery (Rule 5.5) is a function
  `deliver(event, from: QueuePos)`, so replay (Rule 5.7) can start
  "just behind" an activation. 4a always calls it with the front.
- **Pending activations.** An activation in a deferring wait makes the
  timers behind it not due (Rule 5.8). `Step` selection keeps "is due"
  as a separate predicate, which is always true in 4a.
- **Endings.** `Ending` gains `Become(BehaviorRef)` and
  `Tap(BehaviorRef)`, and `Reaction` gains shared-state writes. Report
  computation takes an optional mapping hook (Rule 5.16).

## Global Constraints

- `jobo-runtime` is `#![no_std]` and uses no `alloc`. It does not format
  (copy `jobo-syntax`'s `clippy.toml`). It has no clocks or threads.
- CI builds it for `wasm32-unknown-unknown` and for
  `thumbv7em-none-eabihf` (add both to `rust-toolchain.toml`). CLAUDE.md
  lists it among the crates linked into firmware.
- Time is `u64` microseconds of semantic time (Rule 7.9).
- Never `grep`/`rg`; use LSP, ast-grep, Python or awk. Stage files by
  path. Clean room per `CLAUDE.md`: Jobo's scheduling comes from ch. 5
  and nothing else.

## Review Focus

1. **One timestamp, in order.** At one timestamp, the inputs come first,
   then the timers, by queue position (Rule 5.4). A timer set during
   that timestamp with `after(0ms)` expires in the same timestamp. The
   indicators are evaluated once, after all of these.
2. **An encoder step's halves stay together.** The press and the release
   of `e.cw` are consecutive, with no event or timer between them
   (Rule 3.9).
3. **A release after its activation finished.** It has no effect on that
   activation, but it still passes along the queue to activations that
   wait for any release (Rules 3.9, 5.5).
4. **Reused activation ids.** After an activation finishes, its id can
   be reused, and the behavior side sees `start` for the new one. A
   finished activation is never offered anything again.
5. **`bootloader` in the middle of a batch.** The rest of the batch and
   all its timers are dropped. That timestamp's indicator changes are
   not output, and later calls output nothing (Rule 6.9).

Each has a test in its task.

---

### Task 1: The crate, its events, and the order of a batch (Rules 3.4, 4.14)

**Files:**
- Create `crates/jobo-runtime/` (`Cargo.toml`, `clippy.toml`,
  `src/lib.rs`, `src/event.rs`, `src/order.rs`) and `tests/order.rs`.
- Modify the workspace `Cargo.toml`, `rust-toolchain.toml`, CI (the
  wasm32 step and a new thumbv7em step), `CLAUDE.md`, and design §5.2
  and §5.3.

**Interfaces (produced):**
- `pub type Time = u64;`
- `pub struct Key(pub u16)`, by declaration index.
- `pub struct Encoder(pub u16)`; `pub enum Dir { Cw, Ccw }`.
- `pub enum Source { Key(Key), Step(Encoder, Dir) }` with
  `index(&self, keys: u16) -> u16`: keys first, then `cw` and `ccw` of
  each encoder.
- `pub enum HostLed { Num, Caps, Scroll, Compose, Kana }`;
  `pub enum HostEvent { Led(HostLed, bool), Suspend, Resume }`.
- `pub enum Input { Press(Key), Release(Key), Step(Encoder, Dir), Host(HostEvent) }`.
- `pub fn order(batch: &mut [Input])`: a stable insertion sort by the
  four groups of Rule 4.14.

- [ ] **Step 1:** Tests in `tests/order.rs`:
  - `[Press(K1), Release(K0), Host(Suspend), Step(E0, Cw), Press(K0)]`
    orders to
    `[Host(Suspend), Release(K0), Step(E0, Cw), Press(K0), Press(K1)]`;
  - two host events keep their order;
  - two steps of one encoder keep their order;
  - releases are ordered by key index, whatever the arrival order.
- [ ] **Step 2:** Run `cargo test -p jobo-runtime`. Expected: FAIL (the
  crate is missing).
- [ ] **Step 3:** Implement. Then
  `cargo build -p jobo-runtime --target thumbv7em-none-eabihf`, and the
  same for wasm32.
- [ ] **Step 4:** Run. Expected: PASS; workspace green.
- [ ] **Step 5:** Commit `feat(runtime): the crate, input events and the order of a batch (Rules 3.4, 4.14)`.

### Task 2: Claims and reports (Rules 3.13–3.16)

**Files:** Create `src/claims.rs` and `tests/claims.rs`.

**Interfaces:**
- `pub enum Item { HostKey(u8), Modifier(u8), Consumer(u16), Intent { key: Option<u8>, add: u8, suppress: u8 } }`.
  Modifiers are bits 0–7 in Rule 7.3's order.
- `pub struct ActId(pub u16)`.
- `pub struct ClaimSlot`, holding the item, the owner and a sequence
  number (Rule 3.13's "more recently begun").
- `pub struct KeyboardReport { pub mods: u8, pub keys: [u64; 4] }` and
  `pub struct ConsumerReport(pub [u64; N])`. Size `N` from the number of
  built-in consumer controls in `jobo-sema`'s `builtins.rs`, and write
  that count in a comment.
- `pub enum Output { Keyboard(KeyboardReport), Consumer(ConsumerReport), Indicator { index: u16, on: bool }, Bootloader, Reset }`.
- `pub(crate) struct Claims<'s>`, with:
  - `begin(owner, item, at, out)`;
  - `end(owner, item, at, out)`, which ends the most recently begun;
  - `end_all(owner, at, out)`, as one claim change;
  - `tap(owner, item, at, out)`.

  `out: &mut dyn FnMut(Time, Output)` is a local helper, compiled once.

- [ ] **Step 1:** Tests, each driving `Claims` directly through a
  test-only constructor:
  - claiming `A` outputs `kb{A}`; ending it outputs `kb{}`;
  - two claims of `A` by two activations: ending one outputs nothing;
  - modifiers follow the most recently begun mention. Claim `LShift`,
    then an intent with key `A` that suppresses `LShift`, and `LShift` is
    out of the report; end the intent and it is back (Rule 3.14);
  - claiming `A` while `A` is reported outputs `kb{}` then `kb{A}` at
    the same timestamp, but a modifier does not (Rule 3.16);
  - a tap outputs `kb{A}` then `kb{}`, but nothing when another claim
    holds `A` (Rule 3.15);
  - when both reports change, the keyboard report comes first;
  - `end_all` is one claim change: one keyboard output for several keys;
  - a full claims slice panics with "claims".
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(runtime): claims and reports (Rules 3.13–3.16)`.

### Task 3: The queue and delivery (Rules 3.9, 5.1, 5.2, 5.5, 5.12, 5.14)

**Files:** Create `src/queue.rs`, `src/behaviors.rs`,
`tests/double/mod.rs` and `tests/queue.rs`.

**Interfaces:**
- `pub trait Behaviors`:
  - `type Behavior: Copy;` (a reference to a behavior, from the keymap);
  - `fn keymap(&mut self, source: Source) -> Self::Behavior;` (Rule 3.9);
  - `fn start(&mut self, act: ActId, b: Self::Behavior, first: &Event, r: &mut Reaction) -> Ending;`
    (the press that started it is its first event);
  - `fn offer(&mut self, act: ActId, e: &Event, r: &mut Reaction) -> Offer;`
  - `fn timeout(&mut self, act: ActId, r: &mut Reaction) -> Ending;`
  - `fn indicator(&mut self, index: u16, host: &HostState) -> bool;`
- `pub enum Event { Press(Source), Release(Source), Host(HostEvent) }`.
- `pub enum Offer { NotWaiting, Reacted { took: bool, ending: Ending } }`.
  `took` is meaningful only for a press (Rule 5.5).
- `pub enum Ending { Wait { timeout: Option<Time> }, Finish, Bootloader, Reset }`.
  The timeout is a duration, and the runtime adds the event time (Rule
  5.9).
- `pub struct Reaction<'r>` with `claim(Item)`, `end(Item)`, `tap(Item)`
  and `event_time() -> Time`. Its claim changes are applied in order, at
  the step time.
- `pub struct ActivationSlot`: id, source, timer deadline, live. Ids come
  from a free list over the slice.
- `pub struct Runtime<'s, B: Behaviors>`. Its constructor is
  `Runtime::new(keys: u16, encoders: u16, indicators: u16, activations: &'s mut [ActivationSlot], claims: &'s mut [ClaimSlot])`.
- Delivery is `fn deliver(&mut self, e: Event, from: usize, at: Time, b: &mut B, out)`,
  which follows Rule 5.5, steps 1 and 3.

- [ ] **Step 1:** Build the test double. A `Script` is a list of
  `Claim(Item)`, `End(Item)`, `Tap(Item)`, `Wait(Vec<(On, Script)>, Option<Time>)`,
  `Finish` and `Bootloader`. `On` is one of:
  - `PressSelf`, `ReleaseSelf`;
  - `PressOther { take: bool }`, `ReleaseOther`;
  - `Press(Source)`, `Release(Source)`;
  - `Host(HostEvent)`;
  - `After` (the wait's timeout branch).

  The double maps sources to scripts (the keymap) and keeps one program
  counter per `ActId`.
- [ ] **Step 2:** Tests, through `Runtime::process`, whose shape Task 4
  produces. Task 3 may add it with timers not yet implemented:
  - a key whose script is "claim `A`, wait `ReleaseSelf`, finish"
    outputs `kb{A}` then `kb{}`;
  - an encoder step's behavior gets its press and release at one
    timestamp (Review Focus 2);
  - a press taken by an earlier activation (`PressOther { take: true }`)
    starts no activation, and the keymap is not called;
  - a press not taken passes, starts a new activation at the back, and
    that activation reacts to the press first;
  - a release after its activation finished passes to an activation
    waiting `ReleaseOther` (Review Focus 3);
  - finishing ends the remaining claims as one change;
  - ids are reused after finishing (Review Focus 4);
  - a full activation slice panics with "activations".
- [ ] **Step 3:** Run. Expected: FAIL.
- [ ] **Step 4:** Implement.
- [ ] **Step 5:** Run. Expected: PASS.
- [ ] **Step 6:** Commit `feat(runtime): the activation queue and delivery (Rules 3.9, 5.1, 5.2, 5.5, 5.12)`.

### Task 4: Steps and timers (Rules 5.3, 5.4, 5.9)

**Files:** Create `src/run.rs` and `tests/steps.rs`.

**Interfaces:**
- `pub fn process(&mut self, at: Time, batch: &mut [Input], b: &mut B, out: &mut impl FnMut(Time, Output))`
  does the following, in order:
  1. it advances to `at` (below);
  2. it orders the batch (Task 1);
  3. it delivers each input; an encoder step is a press and a release
     of `e.d`;
  4. it expires the timers due at `at`, by queue position, until none is
     left;
  5. it finishes the timestamp (Task 5's indicators).
- `pub fn advance(&mut self, to: Time, b, out)` expires every timer with
  a deadline before `to`, one timestamp at a time, finishing each.
  `process` and `advance` assert that time does not go back.
- `pub struct Step` is internal. Choosing the next timer goes through
  `is_due`, which is always true in 4a (4b, Rule 5.8).

- [ ] **Step 1:** Tests:
  - a tap-hold-like script: claim on `After` 200 ms, or a tap on
    `ReleaseSelf`. A press at 0 and a release at 100 give `kb{A}` and
    `kb{}` at 100; a press at 0 with `advance(250)` gives `kb{LShift}`
    at 200;
  - an input and a timer at the same timestamp: the input first;
  - two timers at one timestamp, in queue order;
  - a timer set with `after(0ms)` during a timestamp expires in it
    (Review Focus 1);
  - a timeout counts from the event time of the reaction that reached
    the wait (Rule 5.9);
  - `process` at an earlier time panics.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(runtime): steps and timers (Rules 5.3, 5.4, 5.9)`.

### Task 5: Host state, indicators, bootloader and reset (Rules 3.5, 4.24, 4.25, 5.18, 6.9)

**Files:** Create `src/host.rs` and `tests/host.rs`.

**Interfaces:**
- `pub struct HostState { pub leds: u8 /* Rule 4.24's LEDs, by HostLed */, pub suspended: bool }`.
  It starts all false, and a host event updates it **before** it is
  delivered.
- Finishing a timestamp evaluates every indicator, through
  `Behaviors::indicator`, in index order. Each one whose value differs
  from the last one output is output as `Output::Indicator`, after that
  timestamp's report changes. Every indicator starts off.
- `Ending::Bootloader` and `Ending::Reset`:
  - the step stops at once, and the rest of the batch and the timers are
    dropped;
  - the runtime outputs `Bootloader` or `Reset` at the step time;
  - that timestamp's indicators are not evaluated;
  - the run ends, and later calls output nothing.

  After `Reset`, `pub fn restart(&mut self)` begins a new run: the queue,
  claims and indicators are emptied, and the host state is cleared. The
  caller restarts; the runtime does not do it itself.

- [ ] **Step 1:** Tests:
  - `led(Caps, on)` sets `host.caps_lock` before any activation sees the
    event, and an indicator bound to it turns on at that timestamp;
  - host events alone output no report (Rule 3.5);
  - an indicator change comes after the report changes of its
    timestamp, and only when the value changes;
  - indicators change in index order;
  - `bootloader` mid-batch (Review Focus 5);
  - `reset`, then `restart`, gives a run that starts empty.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run. Expected: PASS; workspace green; both target
  builds pass.
- [ ] **Step 5:** Commit `feat(runtime): host state, indicators, bootloader and reset (Rules 4.24, 4.25, 6.9)`.
