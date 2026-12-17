# Milestone 4, Plan 5a: Loops That Cannot Spin, and the Burst — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** every step of a run ends, and the compiler writes into the bytecode the largest burst of report changes one timestamp can commit, which plan 5b's delivery uses to size the output backlog (Rules 4.23, 5.17, 7.23).

**Architecture:**
- **A loop that can go round with no time passing is an error (#101).** The IR finds, per construction of a behavior, a cycle of its blocks that waits only for timeouts that can all be zero. Sema reports it at the construction, as `zero_timeout_loop`.
- **The burst is an upper bound computed from the lowered program**, alongside plan 3's bounds:
  - the input events one timestamp can have, from the input boundary's per-scan budget;
  - the reactions they and the timers can cause;
  - the report changes one reaction can commit, following its timeouts and its hand-overs.
- **The bytecode carries it.** The Info section gains the longest hand-over chain and the burst. Plan 5b reads the burst to size the backlog.

**Tech Stack:** Rust; `jobo-ir`, `jobo-sema`, `jobo-bytecode`, `jobo-boundary`, `jobo-scenario`, `jobo-conformance`; conformance cases.

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md) §5.3, §6.6 (cited as "design §n"); `docs/spec/` Rules 4.12–4.15, 4.23, 5.8, 5.9, 5.10, 5.17, 7.20, 7.23; issues #101 and #104; `docs/implementation/bytecode-format.md`.

## Decisions made while planning (for the owner's review)

- **Plan 5 is split** into 5a (this plan: the compiler's side) and 5b (delivery: the `no_std` crate, the host settings in the Hardware section, the delivery vectors). Each is about a day; the roadmap's row 5 becomes two.
- **#101, decided with the owner (the first option).** A loop not bounded at compile time that can go round with a total timeout of zero is an error.
  - Rule 5.17 gains the restriction. Rule 7.20's table gains the row; its scope is one loop, per use for its arguments.
  - Rule 7.23 keeps `sustained_overproduction` for *n* / *d* > *R*; the *d* = 0 case it named is now the error.
  - New TV 7.65.
- **#104, decided with the owner.** Timers catching up (Rule 5.8) can commit any number of iterations of a timer-paced loop at one step time (Rule 5.9).
  - The burst counts catch-up too, except the second and later iterations of a loop not bounded at compile time.
  - What a catch-up commits beyond that can fill the backlog, and Rule 4.23's resynchronization applies.
  - Rules 7.23 and 4.23 get a sentence each; no semantics change.
- **How the zero-timeout check reads durations (Claude's call).**
  - A timeout's duration is evaluated from constants and from the arguments of each construction of the behavior, as plan 3's claims analysis evaluates `for` bounds.
  - A duration it cannot evaluate counts as zero, which the rule states: "a duration not known at compile time counts as zero". So `after(d)` in a timer-paced loop, with `d` read from shared state, is an error; the standard library's `track_typing(idle: 150ms)` is accepted.
  - The check is path-based like Rule 7.23's *d*: every branch of an `if` or `match` is a possible path, whatever the values.
  - It is reported at each construction whose arguments make the loop spin. A construction in a library, or a behavior value written as a constant, is reported at `main` (as `become_cycle` is).
  - A behavior never constructed is not reported. It never runs.
- **The burst (Claude's call on the bound; Rule 7.23 leaves its precision to the implementation).**
  - Let:
    - *S* = `keys + 2 × encoders`, the activations;
    - *E* = `jobo_boundary::events_per_scan(keys, encoders, link)`, the input events one timestamp can have:
      - each key one, Rule 4.14;
      - `STEPS_PER_SCAN` per encoder;
      - `HOST_PER_SCAN`;
      - `ARRIVALS_PER_SCAN` with a link;
    - *N*, the deferral capacity: replayed events;
    - *H*, the longest chain of hand-overs (`become` or `become tap`) in one reaction;
    - *Q*, the claims per activation (plan 3).
  - The reactions of one timestamp are at most *T* = (*E* + *N*) · *S* + *S*: each event offered to every activation, and each activation's timer.
  - A reaction commits at most *M* = (1 + 2*H*) · (*G* + *Q*) report changes:
    - its own code;
    - each hand-over's successor, which may react to a release made up by `become tap` (Rule 5.10);
    - each ending releasing what it held.
  - *G*, the report changes on one *run* of a behavior's code, is the longest path through its blocks, where:
    - a block counts each `claim` and `end` once and each `tap` twice, including those of the functions it calls and of `for` loops, multiplied out as plan 3 does;
    - a run starts at the behavior's entry or at any wait outcome's block;
    - a run continues through statements and through timeouts of any duration, since catch-up fires them in the same step;
    - a run stops at the other outcomes of a wait, which need an event.
    - Each strongly connected component of blocks counts once, the sum of its blocks. This is the "first iteration" of #104, and keeps the computation polynomial.
  - **burst** = *T* · *M*, saturating at `u32::MAX` (Task 3). This grows with the square of the keys: about 1,900 for Nape (6 keys, *M* ≈ 12), about 25,000 for 36 keys.
- **A linear burst for programs whose reactions to other events do not repeat (decided with the owner; Task 4).**
  - Runs fall in three classes by where they start:
    - *own*: the entry, and outcomes whose subject is the activation's own source;
    - *timer*: the timeout's block;
    - *other*: every other outcome (other sources, a source pattern, deferred releases, host events, `full`).
  - A program is **quiet** when no behavior has a block that commits a report change inside a cycle of its blocks that passes an *other* outcome's edge. Plain keys, tap-hold, combos (`absorb` claims once, after its loop), layers and timer-paced repeats are quiet. A loop that taps on every press of another key is not.
  - Then, per timestamp:
    - each event has at most one *own* reaction (one activation per source, Rule 5.14);
    - each activation has at most one *timer* reaction (catch-up is inside its run);
    - an activation commits in *other* runs only by ending: by `become`, which leads along the acyclic hand-over graph at most *H* + 1 times, or after a `take`, of which the whole timestamp has at most *E* + *N*, since a taken press goes to no one else.
  - With *M*ₓ = (1 + 2*H*) · (*G*ₓ + *Q*) for each class, **burst** = (*E* + *N*) · *M*_own + *S* · *M*_timer + (*S* + *E* + *N*) · (1 + *H*) · *M*_other.
  - A program that is not quiet keeps Task 3's bound.
  - *Revised while executing (2026-12-17):* this formula missed straight-line code that waits for other keys' presses twice and taps after each. It is quiet, yet one activation commits in two *other* runs at one timestamp. Task 4 bounds instead each activation's walk through the condensation of its whole block graph:
    - **burst** = (*E* + *N*) · *M*_own + (*S* + *E* + *N*) · (1 + 2*H*) · (*L* + *Q*), where *L* is the longest walk from the entry;
    - the smaller of this and Task 3's bound is written;
    - six keys with two tap-holds give 348, and 36 keys 888.
  - Estimates with every *M*ₓ ≈ 12, *H* = 1: about 1,200 for Nape and about 3,300 for 36 keys, against 1,900 and 25,000. Plan 5b decides how compactly the backlog stores one change. A tighter bound can come after the MVP.
- **Format change.**
  - The Info section gains `chain` (*H*) and `burst`, making 13 words.
  - `VERSION` stays 0 (it is 0 until the first release).
  - `Program` gains `chain`, kept like `handovers`, so the IR round-trips.
- **The conformance suite checks the bound.** After each dynamic case, the runner counts the report changes the run committed at each timestamp. A case whose largest count passes the bytecode's `burst` fails, as a run that passes plan 3's sizes faults.

## Global Constraints

- **Compiler crates** (`jobo-ir`, `jobo-sema`, `jobo-interp`, `jobo-scenario`):
  - no `format!`, `write!`, print macros or `to_string` outside tests;
  - no code-generating macros;
  - generic helpers called with many closures take `&mut dyn FnMut`;
  - they build for `wasm32-unknown-unknown` (CLAUDE.md).
- **`jobo-boundary`, `jobo-bytecode`, `jobo-runtime`, `jobo-interp`:**
  - `#![no_std]`, no allocator, never panic;
  - they build for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`.
- **`jobo-ir` may depend on `jobo-boundary`** (for the per-scan budget), a `no_std` crate with no dependency on the compiler.
- **Conformance** goes from 267 passed, 0 failed, 19 skipped to 268, 0, 19: TV 7.65 is added. No other case changes its verdict or output, and no dynamic case passes its burst.
- **After every task, these pass:**
  - `cargo test --workspace`;
  - `cargo clippy --workspace --all-targets -- -D warnings`, and the wasm32 and thumbv7em clippy steps of CI;
  - `cargo fmt --check`;
  - `cargo run -q -p jobo-cli -- conformance drift` and `… conformance run`.
- **No `grep`, `rg` or similar:** use the LSP, `sg` or Python to search.

## Review Focus

1. **A zero duration passed through a library behavior's parameter to another behavior.** The inner construction's argument is a parameter, unknown there, so it counts as zero. The error must land at `main`, not panic and not be missed (Task 1, test `a_duration_passed_through_a_library_counts_as_zero`).
2. **The standard library's `track_typing` with a constant idle time** must stay accepted. Its loop goes round through `after(d)` on one branch (Task 1, test `track_typing_with_a_constant_idle_is_accepted`).
3. **A guarded timeout, `after(0us) if c`.** The guard may be false, but the path counts: an error, like any other branch (Task 1, test `a_guarded_zero_timeout_is_an_error`).
4. **Catch-up of straight-line timeouts behind a deferring wait.** `tap A; after(10ms); tap B; after(10ms); tap C` stalled behind a pending tap-hold commits its taps at one step time. They must fit the burst (Task 3, test `a_caught_up_chain_fits_the_burst`).
5. **A `become tap` chain whose successors are output items.** Each made-up release is a report change. The burst must cover TV 5.43's shape run at one timestamp (Task 3, test `tap_chains_fit_the_burst`).

---

### Task 1: The specification, and loops that cannot spin (#101, #104)

**Files:**
- Modify: `docs/spec/05-behavior-semantics.md` (Rule 5.17), `docs/spec/07-types-and-static-analysis.md` (Rules 7.20, 7.23, TV 7.65, Decisions), `docs/spec/04-hardware-layer.md` (Rule 4.23's Consequences)
- Create: `conformance/ch07/tv-7-65.jobo`, `conformance/ch07/tv-7-65.toml`
- Modify: `crates/jobo-ir/src/bounds.rs` (per-site arguments, durations), `crates/jobo-ir/src/lib.rs`
- Create: `crates/jobo-ir/src/spin.rs`, `crates/jobo-sema/src/spin.rs`
- Modify: `crates/jobo-sema/src/structures.rs` (call the check), `crates/jobo-sema/src/diag/mod.rs`, `crates/jobo-sema/src/diag/render.rs`, `crates/jobo-sema/src/lib.rs`
- Test: `crates/jobo-ir/tests/spin.rs`, `crates/jobo-sema/tests/spin.rs`

**Interfaces:**
- Produces: `jobo_ir::spinning(p: &Program) -> Vec<Spin>`; `pub enum Spin { Site(u32), Constant }`; `DiagKind::ZeroTimeoutLoop` with code `zero_timeout_loop`.
- Produces (crate-private, `bounds.rs`): `fn constructions(p) -> Vec<(Option<u32>, u32, Vec<Option<i64>>)>`, giving each construction's site (`None` for a value in a constant), the behavior, and its known arguments. Integers are as `int_of` gives them; durations are in µs. `made_with` is rebuilt on it.

- [ ] **Step 0: Commit the specification change** `spec: a loop cannot go round with no time passing, and the burst leaves out catch-up (#101, #104)`.
  - **Rule 5.17** gains a bullet after the first: a loop not bounded at compile time cannot go round with a total timeout of zero. On every path through its body back to its start that waits only for timeouts, the timeouts add up to more than zero.
    - A duration counts as zero unless it is known at compile time, from constants and the arguments of the behavior's use.
    - Its *Reading* gains "never goes round without time passing".
  - **Rule 7.20's table** gains the row: "a loop not bounded at compile time that can go round with a total timeout of zero | error | one loop, per use for its arguments | 5.17".
  - **Rule 7.23:**
    - "If *n* > 0 and *d* is zero, or *n* / *d* exceeds" becomes "If *n* > 0 and *n* / *d* exceeds", noting that *d* > 0 by Rule 5.17.
    - The burst paragraph gains the catch-up of #104. The burst includes the timers that catch up (Rule 5.8), except the second and later iterations of a loop not bounded at compile time. What such a loop commits beyond that is counted like sustained overproduction.
  - **Rule 4.23's Consequences:** a timer-paced loop catching up after a long deferral can fill the queue, as sustained overproduction can (Rule 5.8).
  - **TV 7.65**, static:
    - `zero()` from #101 is an **error** at its use in the keymap.
    - `repeat(k)` with `after(1ms)` in the same program is accepted (it draws only Rule 7.23's warning, which this implementation does not report yet).
    - Follows from Rules 5.17, 7.20.
  - **Ch. 7 Decisions:** a dated entry for both, naming the rejected alternatives of #101 and #104.
- [ ] **Step 1: Write the failing tests.**
  - `crates/jobo-ir/tests/spin.rs`, on hand-built IR:
    - `a_zero_timeout_loop_spins`: a behavior whose block 1 waits with `after(0)` and goes back to block 1, constructed at site 0 by the keymap → `spinning == [Spin::Site(0)]`;
    - `a_positive_timeout_does_not_spin`: the same with `1000` µs → empty;
    - `an_input_outcome_does_not_count`: the same with `after(0)` going out, and the loop going round only through `release(self)` → empty;
    - `an_unknown_duration_counts_as_zero`: `after(Local(0))`, the parameter, constructed with an argument read from shared state → `[Spin::Site(0)]`;
    - `the_arguments_of_each_use_count`: the parameter given `0` at site 0 and `5000` at site 1 → `[Spin::Site(0)]`;
    - `a_constant_value_is_reported_without_a_site`: the behavior made only inside a state's initial value → `[Spin::Constant]`.
  - `crates/jobo-sema/tests/spin.rs`, from source, with `found` as in `tests/handover.rs`:
    - `tv_7_65_zero_spins` → `[(line of "K0 => zero()", "zero_timeout_loop")]`;
    - `a_guarded_zero_timeout_is_an_error`;
    - `track_typing_with_a_constant_idle_is_accepted` (imports `std.tap_hold.track_typing`, `idle: 150ms`);
    - `a_duration_passed_through_a_library_counts_as_zero`: a user behavior constructs `track_typing(idle: d)` with its own parameter `d` → the error at that construction;
    - `a_zero_timeout_in_straight_line_code_is_accepted`: `match await { release(self) => (); after(0us) => (); }` with no loop → no finding.
- [ ] **Step 2: Run them; they fail** (`cargo test -p jobo-ir --test spin`, `cargo test -p jobo-sema --test spin`). Expected: unresolved `spinning`, `Spin`, and no `zero_timeout_loop` finding.
- [ ] **Step 3: Implement.**
  - `bounds.rs`:
    - `constructions` walks every expression as `made_with` does, and records each `ExprKind::Behavior { id, site, args }` with `Some(site)`, and each `Value::Behavior` in a constant with `None`.
    - An argument is known when `int_of` gives it, or when `duration_of` does.
    - `duration_of(e, env) -> Option<i64>` evaluates `Const(Value::Duration)`, `Local` from `env`, and `+`, `-` of durations, and `*` by an integer. It saturates at 0 and at `i64::MAX`.
  - `spin.rs` in `jobo-ir`, for each construction and its behavior with those arguments:
    - build the graph of its blocks: `Goto`, both branches of `If`, every arm of `Match`, and the timeout's edge of a `Wait` when `duration_of` gives `None` or `Some(0)`;
    - a cycle means the loop can spin. `Become`, `Finish`, `Bootloader` and `Reset` have no edges.
    - Every loop already passes a wait (Rule 5.17's first item), so any cycle goes through a zero timeout.
    - The result is sorted and without duplicates.
  - `spin.rs` in `jobo-sema`: reports `ZeroTimeoutLoop` at the span of each `Spin::Site` from the `sites` table, or at `fallback` for a library site and for `Spin::Constant`, each span once. It is called from `structures::check` after the hand-over check, and a finding makes the check fail, as `become_cycle` does.
  - The render: "this loop can go round with no time passing: every path back through it waits only for timeouts that can all be zero (Rule 5.17)", naming the behavior.
- [ ] **Step 4: Add the conformance case** `tv-7-65` with `//~ error` on the keymap line, and run the tests, `conformance drift` and `conformance run`. Expected: tests pass; drift 0; 268 / 0 / 19.
- [ ] **Step 5: Commit** `feat: a loop that can go round with no time passing is an error (Rule 5.17, #101)`.

### Task 2: The longest chain of hand-overs

**Files:**
- Modify: `crates/jobo-sema/src/handover.rs`, `crates/jobo-sema/src/structures.rs`, `crates/jobo-ir/src/lib.rs` (`Program::chain`), `crates/jobo-ir/src/bytecode.rs`, `crates/jobo-bytecode/src/format.rs` (`Info::chain`), `docs/implementation/bytecode-format.md`
- Test: `crates/jobo-sema/tests/handover.rs`, `crates/jobo-ir/tests/bytecode.rs`, `crates/jobo-bytecode/tests/header.rs`

**Interfaces:**
- Produces: `Program::chain: u32`, the most hand-overs (`become` or `become tap`) on one chain within a reaction; `Info::chain` (Info word 11; `burst` is word 12, written by Task 3, 0 until then). `handover::check` returns `Option<(u32, u32)>`: (`handovers`, `chain`).

- [ ] **Step 1: Write the failing tests.**
  - In `tests/handover.rs`, `fn chain(src) -> u32` like `handovers`:
    - `plain_becomes_count_in_the_chain`: `a` becomes `b` becomes `c` (no taps) → `chain == 2`, `handovers == 0`;
    - `a_chain_starts_anywhere`: the first hand-over after a `take`, then two more → 3;
    - `no_hand_over_is_a_chain_of_0` → 0.
  - In `tests/bytecode.rs`, `info_carries_the_bounds` also sets `p.chain = 3` and reads `info.chain == 3`.
  - The IR round trip keeps `chain`.
- [ ] **Step 2: Run them; they fail.** Expected: no field `chain`.
- [ ] **Step 3: Implement.**
  - `handover.rs` computes the longest path in the same acyclic graph, counting every edge, with the "first hand-over from anywhere" step that `handovers` has.
  - The Info section has 13 words: Task 2 writes `chain` and a 0 for `burst`. `Bytecode::info` reads 13 words.
  - `bytecode-format.md`'s Info table gains both words.
- [ ] **Step 4: Run** the workspace tests and conformance. Expected: pass; 268 / 0 / 19.
- [ ] **Step 5: Commit** `feat: the longest chain of hand-overs in the bytecode`.

### Task 3: The burst

**Files:**
- Modify: `crates/jobo-boundary/src/boundary.rs` (`events_per_scan`, used by `held_capacity`), `crates/jobo-boundary/src/lib.rs`
- Modify: `crates/jobo-ir/Cargo.toml` (depends on `jobo-boundary`), `crates/jobo-ir/src/bounds.rs` (`Bounds::burst`), `crates/jobo-ir/src/bytecode.rs` (Info word 12), `crates/jobo-bytecode/src/format.rs` (`Info::burst`)
- Modify: `crates/jobo-scenario/src/scenario.rs` (`largest_burst`), `crates/jobo-conformance/src/run.rs`
- Test: `crates/jobo-boundary/tests/boundary.rs`, `crates/jobo-ir/tests/bounds.rs`, `crates/jobo-scenario/tests/burst.rs`

**Interfaces:**
- Consumes: `Program::chain` (Task 2); `Bounds::claims` (plan 3).
- Produces:
  - `jobo_boundary::events_per_scan(keys: u16, encoders: u16, link: bool) -> usize`;
  - `Bounds { burst: u32, .. }`;
  - `Info::burst`;
  - `jobo_scenario::largest_burst(outputs: &[(u64, Output)]) -> u32`, the most keyboard and consumer outputs at one time (indicators are not report changes).

- [ ] **Step 1: Write the failing tests.**
  - `jobo-boundary`:
    - `events_per_scan(6, 0, false) == 10`;
    - `events_per_scan(2, 1, true) == 2 + 4 + 4 + 16`;
    - `held_capacity` is unchanged for the existing cases.
  - `jobo-ir/tests/bounds.rs`, on hand-built IR with one key, no encoder, `deferral_capacity = 0`, `chain = 0`:
    - *E* = 5, *S* = 1, *T* = 6;
    - `a_word_is_one_run`: `tap H; tap E; tap L; tap L; tap O;` → *G* = 10, *Q* = 2 (plan 3's claims: 1 + the tap's instant), so `burst == 6 × (10 + 2)`;
    - `timeouts_continue_a_run`: `tap A; wait after(10ms) → tap B` → *G* = 4;
    - `an_input_outcome_starts_a_new_run`: `tap A; wait release(self) → tap B; tap C` → *G* = 4 (the longer run);
    - `a_loop_counts_once`: a loop of `tap A; wait after(10ms)` → *G* = 2;
    - `the_chain_multiplies`: `chain = 2` → `burst == 6 × 5 × (G + Q)`;
    - `the_burst_saturates`: 255 keys, `deferral_capacity = u32::MAX` → `u32::MAX`.
  - `jobo-scenario/tests/burst.rs`, each compiling source, running a scenario, and asserting `largest_burst(&got) <= info.burst`:
    - `tv_4_44_word_fits_the_burst`: TV 4.44's `word()`;
    - `tap_chains_fit_the_burst`: TV 5.43's program, every key pressed at one timestamp;
    - `a_caught_up_chain_fits_the_burst`: Review Focus 4. K0 is `tap_or_hold` with `term: 500ms`; K1 is a behavior `tap A; after(10ms); tap B; after(10ms); tap C`. Press K0 at 0, press K1 at 1, release K0 at 100. Assert that at least 6 changes come at 100, which shows the catch-up happened.
- [ ] **Step 2: Run them; they fail.** Expected: unresolved `events_per_scan`, `burst`, `largest_burst`.
- [ ] **Step 3: Implement.**
  - `bounds.rs` adds a `changes_of` beside `claims_of`: `Claim` and `End` count 1, `Tap` 2, in functions and `for` loops as `claims_of` multiplies. It returns `ForBound` where `claims_of` would.
  - *G*: per behavior and per known argument set (`made_with`):
    - the condensation of the block graph, with edges `Goto`, `If`, `Match` and every `Wait` timeout;
    - each component's weight is the sum of its blocks' changes;
    - the longest weighted path from the component of the entry or of any wait outcome's block.
  - `burst` as the decisions above say, with `link = p.halves > 0`.
  - `to_bytecode` writes it as Info word 12, `u32::MAX` when `bounds` fails, as `claims` does.
  - The conformance runner reads `info.burst` from the case's bytecode and fails a dynamic case whose `largest_burst` passes it. The message names both numbers.
- [ ] **Step 4: Run** everything. Expected: pass; drift 0; 268 / 0 / 19, no case failing on its burst.
- [ ] **Step 5: Commit** `feat: the burst of report changes one timestamp can commit (Rule 7.23)`.

### Task 4: The linear burst of quiet programs

**Files:**
- Modify: `crates/jobo-ir/src/bounds.rs`
- Test: `crates/jobo-ir/tests/bounds.rs`, `crates/jobo-scenario/tests/burst.rs`

**Interfaces:**
- Consumes: Task 3's `changes_of`, the block graph and its condensation.
- Produces: `Bounds::burst` as the decisions' formula for quiet programs. The signature is unchanged.

- [ ] **Step 1: Write the failing tests** (hand-built IR, one key and `deferral_capacity = 0` as in Task 3 unless said; *E* = 5, *S* = 1):
  - `a_quiet_program_is_linear`: 36 keys, each a behavior `match await { release(self) => tap A; press(other _) => become B_item; }`; assert `burst` equals the formula with *G*_own = 2, *G*_other = 0, *G*_timer = 0, *H* = 1. Assert also that it is less than a tenth of Task 3's for the same program.
  - `tapping_on_other_presses_is_not_quiet`: `loop { match await { press(other _) => tap A; release(self) => return; }; }` → Task 3's bound.
  - `a_timer_paced_repeat_is_quiet`: TV 7.35's `repeat` → the linear formula.
  - `a_claim_after_a_loop_is_quiet`: the shape of `absorb` (TV 9.34's), a `take` loop then `claim x` → the linear formula.
  - `jobo-scenario/tests/burst.rs`: `combo_presses_fit_the_burst`: TV 9.34's program, K0 and K1 pressed at one timestamp, `largest_burst <= info.burst`.
- [ ] **Step 2: Run them; they fail.** Expected: the quiet cases give Task 3's larger number.
- [ ] **Step 3: Implement.**
  - Classify each run start, and compute *G* per class as Task 3 computes *G*.
  - Quietness, per behavior and argument set: in the full block graph (every `Wait` outcome's edge included), some component with a cycle contains a block with changes and an edge from an *other* outcome. A `Match` or `If` edge does not count as *other*.
  - Compute `burst` by the quiet formula when every behavior is quiet, else Task 3's.
  - Saturate as before.
- [ ] **Step 4: Run** everything. Expected: pass; drift 0; 268 / 0 / 19, no case failing on its burst.
- [ ] **Step 5: Commit** `feat: a linear burst for programs whose reactions to other events do not repeat`.

### Task 5: Documents

**Files:**
- Modify: `docs/superpowers/plans/2026-12-15-milestone-4-roadmap.md` (row 5 split into 5a and 5b; a note dated 2026-12-16), `docs/superpowers/specs/2026-12-15-milestone-4-device-design.md` (§6.6: a dated note on the bound, the zero-timeout error and #104), `docs/implementation/bytecode-format.md` (how the burst is computed, in a few lines)

- [ ] **Step 1: Edit** the three documents as listed.
- [ ] **Step 2: Run** `conformance drift`. Expected: 0.
- [ ] **Step 3: Commit** `docs: plan 5a's burst in the roadmap and the design`.
