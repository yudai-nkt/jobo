# A reset starts a new run — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** after `reset()`, `jobo run` and the conformance runner go on in a new run, as Rule 6.9 says, so that TV 6.33 passes.

**Architecture:**
- **The scenario driver models the keyboard.** `run_scenario` (`jobo-interp/src/scenario.rs`) stands for the hardware around the runtime. It already decides what reaches the runtime and when. It now also keeps the switches' state: which keys are down.
- **A reset ends one run and starts the next.** When the driver records `Output::Reset`, it restarts the runtime (`Runtime::restart`, which exists) and the interpreter (a new `Interp::restart`). Then it starts the new run at the reset's step time, as it starts the first run at 0.
- **Keys held through the reset are ignored until released** (Rule 4.16). Their release produces no input event.

**Tech Stack:** Rust (`jobo-interp`; the conformance case in `conformance/`).

**Spec:** `docs/spec/`.
- Rule 6.9, step 3: after `reset`, a new run starts. Shared state holds its initial values (Rule 3.6), and Rule 4.16 applies to keys that are still held.
- Rule 4.16: at the start of every run, a key whose switch is closed produces no input event until it has been seen open.
- Rule 5.18: the start of a run.
- Rule 6.12: a test block's scenario does **not** go on: "If the run ends earlier (Rule 6.9), the input events after that point are not processed." It also says vectors "about resets, link loss and power-on need a runner that simulates hardware".
- TV 6.33.

## Why this plan exists

The runtime sets `ended` at `reset`, and `process` then ignores every later input. So `run_scenario` stops at the reset. That is right for a test block (Rule 6.12). It is wrong for `jobo run` and the dynamic conformance cases, which simulate a keyboard: TV 6.33 expects `kb{A}` at 60, after the reset at 40.

## Decisions made while planning (for the owner's review)

- **`run_scenario` simulates hardware; no mode parameter yet.**
  - Its callers today are `jobo run`, the conformance runner and tests. All of them simulate a keyboard.
  - Test blocks (Rule 6.12) are a later item. When they come, they need a run that stops at the reset. That plan adds the choice, for example a parameter. Until then, a parameter would have no caller that passes the other value.
  - The doc comment of `run_scenario` says so.
  - Cost: none today.
- **The driver keeps the switch state**, not the runtime.
  - On a device, Rule 4.16 belongs to the input boundary, which milestone 2 leaves out.
  - The driver is the stand-in for that boundary. It sees every line, including lines it does not pass on.
- **Which keys count as held.**
  - The driver keeps `down`: the keys whose last line is a press. Every line updates it, including lines the runtime does not process.
  - **A reset during the batch at `t`.** The rest of that batch is lost, since the step stops at once (Rule 6.9, step 1). The held keys are `down` after the whole batch. So a key pressed at `t` after the reset is held at the new run's start.
  - **A reset from a timer before the batch at `t`.** The held keys are `down` before the batch. The batch is then processed in the new run.
  - An encoder step has no switch to hold, and a host event is not a key, so neither is tracked.
- **When the new run starts.**
  - The new run starts at the reset's step time. Its "timestamp 0" is that time, so times keep the scenario's scale, as TV 6.33's note says.
  - Starting it processes that timestamp with no input, as the first run's timestamp 0 is processed. So the bindings are evaluated again, and an indicator whose binding is true is output again (Rules 4.25, 5.18).
- **Timers before the batch.** The driver advances the runtime's timers to `t` itself (`Runtime::advance`, which is public) before it processes the batch. A reset there is caught before the batch is given to the old run. Only then does the driver call `process` for the batch.
- **`bootloader` is unchanged.** The run ends, and later lines are not processed.
- **No specification change.**

## Global Constraints

- `jobo-interp` is a compiler crate: no `format!`, `write!`, print macros or `to_string` outside tests. No threads, files or clocks.
- `jobo-runtime` is `no_std` without alloc. This plan does not change it.
- Conformance cases outside ch. 9 use no std names.

## Review Focus

1. A reset by a timer while a later batch waits: that batch is processed in the new run, not lost.
2. A key pressed in the same batch as the reset, after it: its later release produces nothing, and its next press works.
3. An activation id reused in the new run: the interpreter's frames of the old run must not leak into it.
4. Two resets in one scenario: the second also starts a new run, with its own held keys.
5. A deferred event of the old run is not replayed in the new run.

---

### Task 1: The scenario driver starts a new run after `reset`

**Files:**
- Modify: `crates/jobo-interp/src/scenario.rs` (`run_scenario`)
- Modify: `crates/jobo-interp/src/run.rs` (`Interp::restart`)
- Test: `crates/jobo-interp/tests/scenario.rs`

**Interfaces:**
- Produces: `Interp::restart(&mut self)`, which clears `frames` and `successors` and keeps `fault`. `run_scenario`'s signature does not change.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-interp/tests/scenario.rs`. Each builds its program with `program(keymap, rest)` and compares with `compare(&s, &got) == None`, unless the test says otherwise.

  - `a_reset_starts_a_new_run_with_initial_state`. Rest: `type Layer = Base | Nav; state layer: Layer = Base;` and ch. 6's `toggle`. Keymap: `K0 => toggle(Nav); K1 => reset(); K2 => match layer { Base => A; Nav => B; }; _ => C;`. Lines (TV 6.33):
    - `0ms press K0;`
    - `10ms release K0;`
    - `20ms press K2 expect kb{B};`
    - `30ms release K2 expect kb{};`
    - `40ms press K1 expect reset;`
    - `50ms release K1;`
    - `60ms press K2 expect kb{A};`
    - `70ms release K2 expect kb{};`
  - `a_key_held_through_a_reset_releases_silently`. Keymap: `K0 => A; K1 => reset(); _ => C;`. Lines:
    - `0ms press K0 expect kb{A};`
    - `10ms press K1 expect reset;`
    - `20ms release K0;`
    - `30ms press K0 expect kb{A};`
    - `40ms release K0 expect kb{};`
  - `a_key_pressed_after_the_reset_at_its_time_is_held`. Keymap: `K1 => reset(); K2 => B; _ => C;`. Lines:
    - `10ms press K1 expect reset;`
    - `10ms press K2;` (`K2` comes after `K1` at 10, by Rule 4.14.)
    - `20ms release K2;`
    - `30ms press K2 expect kb{B};`
  - `a_reset_by_a_timer_comes_before_a_later_batch`. Rest: `behavior later() involves await, system { match await { release(self) => (); after(100ms) => reset(); }; }`. Keymap: `K0 => later(); K2 => B; _ => C;`. Lines:
    - `0ms press K0;`
    - `150ms press K2 expect kb{B};` (with `reset` at 100 before it)
    - `160ms release K2 expect kb{};`
    - `200ms release K0;`

    Assert the whole output: `[(100, Reset), (150, kb{B}), (160, kb{})]`.
  - `the_old_runs_timers_and_deferrals_end_with_it`. Rest: ch. 5's simple `tap_or_hold`, with `involves await, t, h`. Keymap: `K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms); K1 => reset(); K2 => B; _ => C;`. Lines:
    - `0ms press K0;`
    - `50ms press K2;` (deferred)
    - `60ms press K1 expect reset;`
    - `300ms release K0;`
    - `310ms release K2;`

    Assert the whole output is `[(60, Reset)]`: no hold at 200, no replay of `K2`'s press, and nothing at the releases.
  - `two_resets_each_start_a_run`. Keymap: `K0 => A; K1 => reset(); _ => C;`. Lines:
    - `0ms press K1 expect reset;`
    - `10ms release K1;`
    - `20ms press K1 expect reset;`
    - `30ms press K0 expect kb{A};` (`K0` was up at the second reset, so it is not held)
    - `40ms release K1;` (held through the second reset: nothing)
    - `50ms release K0 expect kb{};`
  - `indicators_are_evaluated_again_in_the_new_run`. Use `timestamp_zero_is_always_processed`'s program (binding `!host.caps_lock`), with keymap `K1 => reset(); _ => C;`. Lines: `10ms press K1;`. Assert the whole output: `[(0, Indicator { index: 0, on: true }), (10, Reset), (10, Indicator { index: 0, on: true })]`.
  - `a_bootloader_still_ends_the_scenario`. Keymap: `K0 => A; K1 => bootloader(); _ => C;`. Lines: `0ms press K1 expect bootloader;`, `10ms press K0;`. Assert the whole output is `[(0, Bootloader)]`.

  If `rest` already declares the keymap in a helper's style, follow the existing tests of this file.

- [ ] **Step 2: Run the tests and see them fail**

  Run: `cargo test -p jobo-interp --test scenario`
  Expected: the first six fail. Each misses the outputs after the reset (for example `expected 60ms kb{A}, got nothing`), or the second indicator. `a_bootloader_still_ends_the_scenario` passes. It is a regression test, and it says so in a comment.

- [ ] **Step 3: Implement `Interp::restart` and the driver**
  - `Interp::restart(&mut self)`: clear `frames` and `successors`.
  - In `run_scenario`, for each batch at `t`:
    1. Advance the timers to `t` with `rt.advance(t, …)`.
    2. If it recorded a reset at `tr`: restart, with held keys = `down` before the batch. Start the new run at `tr` with `rt.process(tr, &mut [], …)`. Repeat from 1, since the new run's timers may reset as well.
    3. Filter the batch. Drop the release of a held key, and remove that key from the held set.
    4. Process the batch.
    5. Update `down` from the whole batch.
    6. If it recorded a reset: restart, with held keys = `down`. Start the new run at `t`.
  - If it recorded `bootloader`: stop processing lines.
  - The driver sees a reset as an `Output::Reset` recorded during the call.
  - Keep `down` and the held set as `[bool; 256]`-like arrays indexed by key. A `Key` is a `u16` index; use `Vec<bool>` sized from the largest key in the scenario, or a `BTreeSet<u16>`.
  - Update the doc comment of `run_scenario`:
    - it simulates the keyboard: a reset starts a new run (Rule 6.9), and keys held through it are ignored until released (Rule 4.16);
    - a test block (Rule 6.12) stops at the end of the run instead, and will need its own choice when test blocks come.

- [ ] **Step 4: Run the tests and see them pass**

  Run: `cargo test -p jobo-interp`
  Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/jobo-interp/src/scenario.rs crates/jobo-interp/src/run.rs crates/jobo-interp/tests/scenario.rs
git commit -m "fix(interp): a reset starts a new run (Rule 6.9)"
```

### Task 2: TV 6.33's conformance case

**Files:**
- Create: `conformance/ch06/tv-6-33.toml`, `conformance/ch06/tv-6-33.jobo`
- Modify: `conformance/pending.toml` (remove `"6.33"`)

- [ ] **Step 1: Write the case.**
  - The program is ch. 6's defaults, as in `tv-6-28.jobo`, with the keymap `K0 => toggle(Nav); K1 => reset(); K2 => match layer { Base => A; Nav => B; Sym => C; }; _ => nothing();`.
  - `follows_from = ["6.9", "4.16", "3.6"]`, `needs = ["6.7"]`.
  - The rows are TV 6.33's table: `reset` at 40, and nothing at 50.

- [ ] **Step 2: Run the conformance suite**

  Run: `cargo run -q -p jobo-cli -- conformance run` and `cargo run -q -p jobo-cli -- conformance drift`
  Expected: 244 passed, 0 failed, 19 skipped; 0 drifts.

- [ ] **Step 3: Run every check**

  Run: `cargo fmt --check`, `cargo clippy --workspace --all-targets`, the wasm32 and thumb clippy builds as CI runs them, and `cargo test --workspace`.
  Expected: all pass.

- [ ] **Step 4: Commit**

```bash
git add conformance/ch06/tv-6-33.toml conformance/ch06/tv-6-33.jobo conformance/pending.toml
git commit -m "test(conformance): TV 6.33, a reset restores state"
```
