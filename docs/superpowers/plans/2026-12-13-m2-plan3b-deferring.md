# Milestone 2, Plan 3b: Deferring and replay — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a behavior may wait with `match await deferring`, react to `full` and to `release(deferred s)`, and a program may declare its deferral capacity. `jobo run` gives the outputs Rules 5.5–5.8 and 5.13 define, including the hand-over of deferred events at a `become` (Rule 5.10, step 3), and the checks of Rule 5.13 and the warning `defer_without_timeout` are reported.

**Architecture:**
- The runtime keeps every deferred event in one caller-given slice, sized by the deferral capacity. An activation in a deferring wait defers what reaches it. Reaching the capacity gives it `full`. When it stops deferring, its events are replayed behind it, or handed to its successor first. A timer is due only when no activation ahead of it defers an event at or before its deadline (Rule 5.8).
- The IR's wait gains a `deferring` flag, a `Full` outcome and a `Deferred` subject. The program gains its deferral capacity.
- The front end stops gating deferring and `deferral_capacity`, lowers them, and adds Rule 5.13's two errors and Rule 7.20's warning.

**Tech Stack:** Rust (`jobo-runtime`, `jobo-ir`, `jobo-interp`, `jobo-sema`, `jobo-cli`), conformance files.

**Roadmap:** `docs/superpowers/plans/2026-12-12-milestone-2-roadmap.md`. Plan 3b of the three the owner chose on 2026-12-13.

**Spec:** `docs/spec/`, Rules 5.3 (`release(deferred s)`, `full`), 5.5–5.8, 5.9 (`full`'s event time), 5.10 (step 3), 5.13, 6.7 (scoped writes end before replay), 9.4, 10.11 (`deferral_capacity`), 7.20 (`defer_without_timeout`; ch. 7's catalog row for Rule 5.13). Design: `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md` §5.2.

## Why this plan exists

Plan 3a made `become` run for activations that defer nothing. Deferring is still gated (`Feature::Defer`, `Feature::DeferralCapacity`). The runtime has no deferred events, and `Runtime::is_due` is always true.

Nine skipped cases need only these rules: TVs 3.32, 5.10, 6.4, 6.13, 6.14, 7.1, 7.2, 7.8 and 7.50. Fifteen pending vectors do too: TVs 5.4, 5.5, 5.6, 5.8, 5.11, 5.12, 5.14, 5.15, 5.20, 5.21, 5.30, 6.27, 7.47, 8.31 and 8.32. TV 5.37 needs residents, which come later. In plan 3a, four cases used stand-ins without deferring (TVs 5.3, 5.13, 9.34, 9.35); they go back to the spec's behaviors.

## Decisions made while planning (for the owner's review)

- **One slice of deferred events for the whole run.**
  - `Runtime::new` takes `deferred: &mut [DeferredSlot]`, whose length is the deferral capacity *N* (Rule 5.13: "the largest number of events all activations together may defer").
  - A `DeferredSlot` holds the owner `ActId`, the `Event`, its timestamp, and `released: Option<u32>`.
  - The slots stay in the order the events were deferred.
- **Replay without allocation.**
  - When *A* stops deferring, its entries are tagged with a fresh replay number. Tagged entries no longer count against *N* (Rule 5.7: "they no longer count as deferred").
  - The runtime then repeatedly removes the first entry with that tag and delivers it. Removing comes before delivering, so an activation further back can defer the event again without the slice overflowing: every tagged entry was counted before.
  - The replay number, not the `ActId`, identifies a replay. An id can be reused by an activation that starts during the replay.
- **Where replayed events go** (Rules 5.5, 5.7, 5.10):
  - *A* reaches a wait that does not defer, or finishes: its events are delivered from the position just behind *A*. Finishing ends claims, then scoped writes, then replays (Rule 6.7). Then the event *A* was reacting to, if not taken, continues behind *A*: it is the rest of the ongoing `deliver`.
  - *A* becomes *Y*: plan 3a's hand-over gains the deferred events. *Y* receives the made-up release (`become tap`), then *A*'s deferred events in order, then the event *A* was reacting to. Each is delivered from *A*'s position.
  - Each event keeps its own timestamp as event time, and the step time stays *T*. Before each one, the due timers with an earlier deadline fire (Rule 5.8, through `catch_up`).
- **`full`** (Rule 5.13).
  - When *e* is about to join *A*'s events while *N* are counted, the runtime calls a new trait method instead, `Behaviors::full(&mut self, act, r) -> Ending`. Its event time is *e*'s timestamp (Rule 5.9).
  - The resulting ending is applied like any other, which lets the events through.
  - Then *e* goes on:
    - if *A* became *Y* and had not reacted to *e*, it is handed to *Y*;
    - otherwise it continues behind *A*.
  - An ending that stays in a deferring wait after `full` breaks Rule 5.13's contract, which the front end checks. The runtime panics with a message naming Rule 5.13.
- **Due timers** (Rule 5.8). `is_due(X)` is false when an activation ahead of *X* in the queue has a counted entry with a timestamp at or before *X*'s deadline. `advance_dyn` and `expire` already ask it. `catch_up` asks it too.
- **`release(deferred s)`.** The behavior side asks `Reaction::deferred_press(source) -> bool`: whether this activation has a counted deferred press of `source`. The IR's `Subject::Deferred(Option<Pattern>)` matches a release when that holds and the pattern matches. `press(deferred …)` is not an event a wait can list (Rule 5.3). If the front end does not reject it already, Task 4 makes it a type error.
- **`Ending::Wait` gains `deferring: bool`**, and the slot keeps it.
- **The deferral capacity.**
  - `main`'s field `deferral_capacity` (Rule 10.11) is no longer left out. It is a compile-time `Int` of at least 1, and anything else is `type_mismatch` or a new `bad_capacity` row. Check first whether `BadCapacity` already fits: it exists for hardware capacities.
  - Without the field, the capacity is 16 (Rule 9.4).
  - `jobo_ir::Program` gains `deferral_capacity: u32`. The CLI and the scenario runner size the slice from it.
- **Rule 5.13's static checks are new diagnostics.**
  - `MissingFull`, code `missing_full`: a deferring wait without a `full` outcome. It is reported at the wait.
  - `FullCycle`, code `full_cycle`: the reaction to `full` reaches a deferring wait of the same behavior, or following `full` outcomes from behavior to behavior leads back to one already passed. It is reported at the `full` outcome.
  - How the chain is followed:
    - It is a graph over behavior declarations. There is an edge from *B* to *C* when a path from one of *B*'s `full` outcomes reaches `become` or `become tap` with a target that may be *C*.
    - The target may be *C* when it is a call of *C*, or a parameter of *B* that some call of *B* in the program passes *C* (a call, or a parameter passing it on, followed to a fixed point).
    - These are "the behaviors passed as arguments" of Rule 5.13, gathered over the whole program (ch. 7's scope for that row).
    - Cost if wrong: a cycle only through a constant holding a behavior is missed. Constants holding behaviors follow `Fx::consts` in effects, and Task 4 extends the walk to them if it is cheap.
- **`defer_without_timeout`** (Rule 7.20): a warning at a deferring wait with no `after` outcome.
- **No residents.** Rule 5.6's resident check and TV 5.37 wait for residents.

## Global Constraints

- Compiler crates (`jobo-sema`, `jobo-ir`, `jobo-interp`): no `format!`, `write!`, print macros or `to_string` outside tests. No threads, files or clocks. They build for `wasm32-unknown-unknown`.
- `jobo-runtime` is `#![no_std]` without an allocator. It builds for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`. Its storage comes from the caller as slices.
- A generic helper called with several closures takes `&mut dyn FnMut`.
- Diagnostics are data: one `DiagKind` and one renderer, `push_str` only.
- Spec changes are committed before their implementation.
- Each commit ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Stage by path.
- New conformance cases use no names from `std` (`docs/spec/README.md`). A case that needs a ch. 5 behavior declares it, as the vector's setup gives it.

## Review Focus

1. **A replayed event deferred again by an activation further back** (Rule 5.7). It must stay there, count against *N* again, and the slice must not overflow. TV 5.4 (two rolled tap-holds) exercises this.
2. **`full` after *A* has already reacted to *e*.** If *A* then becomes *Y*, *Y* must not receive *e* again. Instead, *e* continues behind *A*.
3. **Timers behind a pending activation.** A key pressed during a tap-hold's term: its activation's timer must not fire while the tap-hold defers an event at or before the deadline, even though the step time passed it. It fires during the replay, before the first later event (TV 5.21's shape; Rule 5.8).
4. **A release whose press is still deferred.** In TV 5.21, the release of a key whose press *A* deferred is deferred too. Both are replayed in order, and the press starts the activation that the release then reaches.
5. **Scoped writes and replay order.** In TV 6.27, `become tap` ends the scoped write. Then the made-up press and release go out, then the deferred press, which reaches the keymap after the write has ended.

---

### Task 1: The runtime defers, replays and says `full`

**Files:**
- Create: `crates/jobo-runtime/src/defer.rs` (the slice and its operations), `crates/jobo-runtime/tests/defer.rs`
- Modify: `crates/jobo-runtime/src/{lib.rs,behaviors.rs,queue.rs,run.rs}`, `tests/double/mod.rs`, every test harness that calls `Runtime::new` (add an empty or sized deferred slice)

**Interfaces:**
- Produces:
  - `pub struct DeferredSlot` (`Default + Copy`);
  - `Runtime::new(indicators, activations, claims, deferred: &mut [DeferredSlot], state)`;
  - `Ending::Wait { timeout: Option<Time>, deferring: bool }`;
  - `Behaviors::full(&mut self, act: ActId, r: &mut Reaction<'_, '_, Self::Value>) -> Ending`;
  - `Reaction::deferred_press(&self, s: Source) -> bool`.

- [ ] **Step 1: Extend the double.**
  - `Step::Wait` takes a third field `deferring: bool`. Existing uses pass `false`.
  - `On::Full`, offered through `full`.
  - `On::ReleaseDeferred`: matches a release when `r.deferred_press(s)` is true.
- [ ] **Step 2: Write the failing tests in `tests/defer.rs`.** Each one lists its scripts, inputs and expected outputs:
  - `a_deferring_wait_keeps_events_until_it_stops`:
    - K0 waits deferring for `ReleaseSelf` → claim A then finish, or `After(200)` → `Become S` (S holds B until release). K1 holds C.
    - Inputs: 0 press K0, 50 press K1, 100 release K0.
    - Expected: `100 kb{A}`, `100 kb{A, C}`, `100 kb{C}`. K0 claims A and finishes, which ends A after K1's replayed press claims C.
  - `replayed_events_keep_their_timestamps`: as above, with K1's script doing `NoteTime`. `times == [50]`.
  - `stopping_by_becoming_hands_the_deferred_events_to_the_successor`:
    - The `After(200)` branch becomes S, which takes `PressOther { take: true }` and claims C.
    - Inputs: 0 press K0, 50 press K1, 300 release K0.
    - Expected: at 200, `kb{C}` with no K1 activation (`starts == [0, 0]`).
  - `full_when_the_capacity_is_reached`:
    - Capacity 2. K0 defers, `On::Full` → `Become S` (S holds LCtrl, mods bit). K1, K2 and K3 hold B, C and D.
    - Inputs: presses at 0, 10, 20, 30.
    - Expected at 30: `kb{LCtrl}`, `+B`, `+C`, `+D`, which is TV 5.15. The full reaction's `NoteTime` gives 30.
  - `full_after_reacting_does_not_hand_the_event_again`:
    - K0's deferring wait reacts to `PressOther { take: false }` (no step, stays deferring). Then `full` → `Become S`, where S records what it is offered.
    - Capacity 1.
    - The event is not offered to S; it starts its own activation behind.
  - `a_timer_behind_a_deferring_activation_waits`:
    - K1 starts first, waiting `After(30)` → claim B. Then K0 defers, and a press of K2 at 20 is deferred. K0 decides at 100.
    - Expected: K1's timer fires at 100 (step time), with event time 30, before K2's replayed press.
    - Also check the counter case: with no event deferred at or before 30, the timer fires at 30.
  - `a_replayed_event_deferred_again_stays_there`, with capacity 2:
    - K0 and K1 are tap-holds: they wait deferring for `ReleaseSelf`, which taps A (or B), or for `After(200)`, which becomes a hold.
    - K2 holds C.
    - Inputs: 0 press K0, 10 press K1, 20 press K2, 50 release K0.
    - At 50, K0 taps A and replays. K1's press starts K1's activation, which then defers K2's replayed press again.
    - Expected at 50: `kb{A}`, `kb{}`, and nothing for C until K1 decides.
    - No panic. K2's press counts as deferred once, by K1.
  - `release_deferred_matches_only_deferred_presses`: K0 waits deferring on `ReleaseDeferred` → claim A. A release of K1 whose press K0 deferred matches; a release of K2 pressed before K0 does not.
  - `finishing_ends_scoped_writes_before_the_replay`: K0 makes a scoped write, defers K1's press, then finishes. The keymap reads the variable when K1 starts (`keymap_reads`) and sees the base value.
- [ ] **Step 3:** Run `cargo test -p jobo-runtime --test defer`. Expected: it fails to compile (no `DeferredSlot`, no `full`, no `deferring`).
- [ ] **Step 4: Implement**, following "Decisions" above:
  - `defer.rs`: `Deferred { slots, len, next_tag }` with `push`, `count` (untagged only), `release_all(owner) -> u32`, `take_first(tag) -> Option<(Event, Time)>`, `has_press(owner, source)`, and `earliest_ahead(...)` for `is_due`.
  - `queue.rs`: step 2 of Rule 5.5 in `deliver`, `full`, and the replay in `ended_with`; the hand-over takes the deferred events.
  - `run.rs`: `is_due`.
  - Check whether a slot of `deferred` must be cleared on `restart`.
- [ ] **Step 5:** Run `cargo test -p jobo-runtime`, then `cargo clippy -p jobo-runtime --target thumbv7em-none-eabihf -- -D warnings`. Expected: all pass; clean.
- [ ] **Step 6:** Commit `feat(runtime): deferring, replay and \`full\` (Rules 5.5–5.8, 5.13)`.

### Task 2: IR and interpreter

**Files:**
- Modify: `crates/jobo-ir/src/{cfg.rs,lib.rs}`, `crates/jobo-interp/src/{run.rs,scenario.rs}`, `crates/jobo-cli/src/run.rs`, `crates/jobo-interp/tests/common/run.rs`

**Interfaces:**
- Consumes: Task 1's interface.
- Produces:
  - `Term::Wait { outcomes, timeout, deferring: bool }`;
  - `Outcome::Full`;
  - `Subject::Deferred(Option<Pattern>)`;
  - `Program::deferral_capacity: u32` (16 by default).

- [ ] **Step 1:** Add the IR variants and field. `Program`'s `Default` gives 16.
- [ ] **Step 2:** Make the interpreter return `Ending::Wait { deferring }` from the wait it stops at.
  - `full` runs the wait's `Full` arm.
  - `offer` matches `Subject::Deferred` with `r.deferred_press(s)`.
  - The scenario runner, the CLI's `run` and the test harness size the deferred slice from `program.deferral_capacity`.
- [ ] **Step 3:** Run `cargo build --workspace && cargo test -p jobo-interp`. Expected: all pass (no program defers yet).
- [ ] **Step 4:** Commit `feat: the IR and the interpreter defer (Rules 5.6, 5.13)`.

### Task 3: Lowering and the gate

**Files:**
- Modify: `crates/jobo-sema/src/{features.rs,lower/behavior.rs,assembly.rs,lower/mod.rs}`, `src/diag/render.rs`
- Test: `crates/jobo-interp/tests/behaviors.rs`, `crates/jobo-sema/tests/features.rs`

- [ ] **Step 1: Write failing interpreter tests**, written in Jobo:
  - `a_tap_hold_defers_a_key_pressed_during_its_term`: ch. 5's `tap_or_hold` (with `| full`), `K1 => B`. Press K0 at 0, K1 at 50, release K0 at 100. Expected `100 kb{A}`, `100 kb{}`, `100 kb{B}`.
  - `a_permissive_hold`: TV 5.6's program and table.
  - `the_deferral_capacity_comes_from_main`: TV 5.15's program with `deferral_capacity: 2` in `main`.
- [ ] **Step 2:** Run them. Expected: `left_out` at the deferring wait.
- [ ] **Step 3: Implement.**
  - The gate stops reporting `deferring`, `full`, `release(deferred …)` and `deferral_capacity`. Drop `Feature::Defer` and `Feature::DeferralCapacity`, and their render lines, if nothing else uses them.
  - The lowering sets `deferring`, lowers `full` and `release(deferred p)`, and reads `main`'s `deferral_capacity` into `Program`.
  - Update `features.rs`'s tests: the deferring and `full` cases move to passing.
  - `loader.rs`'s left-out example needs another construct of a later step, such as a resident.
- [ ] **Step 4:** Run `cargo test -p jobo-interp -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat: deferring waits, \`full\` and \`deferral_capacity\` run`.

### Task 4: Rule 5.13's checks and `defer_without_timeout`

**Files:**
- Create: `crates/jobo-sema/src/defer.rs`
- Modify: `src/lib.rs` (or the pass list), `src/diag/{mod.rs,render.rs}`
- Test: `crates/jobo-sema/tests/defer.rs`

- [ ] **Step 1: Write the failing tests:**
  - `a_deferring_wait_needs_full`: `behavior b() { match await deferring { release(self) => (); after(1ms) => (); }; }` gives `missing_full` at line 1.
  - `full_back_to_the_same_behavior_is_a_cycle`: TV 5.30's `th2` gives `full_cycle` at the `full` outcome's line.
  - `full_to_another_tap_hold_is_no_cycle`: `full => become tap_or_hold(…)`, with ch. 5's `tap_or_hold` declared, gives no diagnostic.
  - `full_through_a_parameter_is_followed_by_value`: `behavior h(next n: Behavior) { match await deferring { full => become n; after(1ms) => (); }; }`, and a keymap entry `h(next: h(next: A))`. This gives no diagnostic: following `full` goes `h(next: h(next: A))` → `h(next: A)` → `A` and stops (see the review note in Step 3).
  - `full_reaching_a_deferring_wait_of_the_same_behavior`: `full => match await deferring { … }` in the same body gives `full_cycle`.
  - `deferring_without_a_timeout_warns`: TV 7.47's program gives exactly one warning, `defer_without_timeout`.
  - `press_deferred_is_not_a_wait_event`: `press(deferred _)` gives an error. Keep whatever code the front end already gives, and add one if it gives none.
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test defer`. Expected: failures.
- [ ] **Step 3:** Implement the checks in `defer.rs`, with the graph described under "Decisions".
  - Review note for the parameter case: `h(next: h(next: A))` is finite. Following `full` goes `h` → `h` → `A` and stops. The cycle exists only at the level of declarations.
  - Rule 5.13 says the checks are made "once the behaviors passed as arguments are known". So the check follows behavior values, not declarations: a node is a behavior value built in the program (a call with its arguments), followed to a fixed depth bounded by the nesting of the values written.
  - So `full_through_a_parameter_is_followed_by_value` expects no diagnostic, while TV 5.30's `th2`, which builds `th2()` again, is a cycle. Settle the details when writing the check:
    - Prefer the value-level check.
    - Record the choice as a ruling.
    - If the value-level check turns out to need more than the program's written calls, stop and ask.
- [ ] **Step 4:** Run `cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(sema): Rule 5.13's checks and \`defer_without_timeout\``.

### Task 5: Conformance

**Files:**
- Modify: `conformance/implemented.toml`, `conformance/pending.toml`, and the cases of TVs 5.3, 5.13, 9.34 and 9.35 (back to the spec's behaviors)
- Create: cases for TVs 5.4, 5.5, 5.6, 5.8, 5.11, 5.12, 5.14, 5.15, 5.20, 5.21, 5.30, 6.27, 7.47, 8.31 and 8.32

- [ ] **Step 1:** Add `"5.6"`, `"5.7"`, `"5.8"`, `"5.13"` and `"9.4"` to `implemented.toml`, with a comment naming plan 3b.
- [ ] **Step 2:** Write the fifteen cases from the vectors' setups and tables.
  - Each case that uses ch. 5's `tap_or_hold`, `permissive` or `combo2` declares it as in ch. 5's Examples.
  - Restore the four stand-ins to the behaviors the spec gives.
  - Remove the fifteen ids from `pending.toml`.
- [ ] **Step 3:** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: `0 drifts`.
- [ ] **Step 4:** Run `cargo run -q -p jobo-cli -- conformance run`. Expected: `total 208 0 22`, that is 184 + the 9 skipped cases + the 15 new ones.
  - A failing case is a finding: fix the code it points to, not the case.
  - A case that needs something outside this plan goes back to pending with a ruling.
- [ ] **Step 5:** Run the full checks: fmt, workspace clippy, wasm32 and thumb clippy, `cargo test --workspace`. Expected: clean.
- [ ] **Step 6:** Commit `test(conformance): deferring cases run; TVs 5.4–5.6, 5.8, 5.11, 5.12, 5.14, 5.15, 5.20, 5.21, 5.30, 6.27, 7.47, 8.31, 8.32 added`.
