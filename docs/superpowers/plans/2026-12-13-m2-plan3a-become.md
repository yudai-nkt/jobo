# Milestone 2, Plan 3a: `become` — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a behavior may `become y` and `become tap y`, and `jobo run` gives the outputs Rule 5.10 defines, for activations that defer nothing. `become` in a function, keymap or block is an error (Rule 6.5), and Rule 5.17's `after_become` check runs again.

**Architecture:**
- The IR gains `Term::Become { tap, target }`: `become` ends a behavior's code, so it is a terminator, like `Finish`.
- The runtime does the hand-over. A reaction that ends in `become` returns `Ending::Become { tap }`; the runtime ends the activation's claims and scoped writes, asks the behavior side for the new behavior (`Behaviors::successor`), starts it in the same slot with the events Rule 5.10 gives it, and fires overdue timers during the hand-over (Rule 5.8).
- The front end stops gating `become`, checks where it may stand (Rule 6.5), and lowers it.

**Tech Stack:** Rust (workspace crates `jobo-runtime`, `jobo-ir`, `jobo-interp`, `jobo-sema`), conformance files.

**Roadmap:** `docs/superpowers/plans/2026-12-12-milestone-2-roadmap.md`, plan 3+ (the owner chose three plans on 2026-12-13: 3a `become`, 3b deferring and replay, 3c function values and the library).

**Spec:** `docs/spec/`, Rules 5.10, 5.17, 6.5, 6.7 (scoped writes end at a become), 5.8 (timers during a hand-over), 5.9 (event time); ch. 7's error catalog. Design: `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md` §5.2 (the runtime decides every order).

## Why this plan exists

`become` is parsed, typed and checked, but the gate (`features.rs`) reports it as `left_out`, so nothing past the checks exists:
- the IR has no `become`; the lowering never sees one;
- the runtime has no hand-over: an activation either waits or finishes, and its slot does not remember its input source or its press time;
- Rule 6.5's ban on `become` outside behaviors has no check (the old `tap_in_function` went with #52);
- Rule 5.17's `after_become` check exists, but its tests went with #56, since the gate stopped every `become` before it.

Ten skipped cases need only Rule 5.10 (TVs 5.34, 5.38, 5.39, 6.5, 6.18, 6.19, 6.24, 7.25, 7.42, 11.19), and seven pending vectors too (TVs 5.3, 5.13, 5.16, 5.17, 8.33, 9.34, 9.35).

## Decisions made while planning (for the owner's review)

- **`become` is a terminator in the IR.** `Term::Become { tap: bool, target: Expr }`. The interpreter evaluates the target, drops the frame, keeps the value as the activation's successor, and returns `Ending::Become { tap }`.
- **The runtime does the hand-over; the behavior value stays on the behavior side.**
  - `Ending` stays `Copy` and is not generic: `Ending::Become { tap: bool }` carries no behavior.
  - The runtime then calls a new trait method, `fn successor(&mut self, act: ActId) -> Self::Behavior`, and starts that behavior with the existing `start`. This keeps every order decision in the runtime (design §5.2) and needs no new kind of start.
  - Cost if wrong: the trait gains a method that 3b could fold into another.
- **An activation slot remembers its source and its most recent press.** `ActivationSlot` gains `source: Option<Source>` (set when the slot is created for a press) and `pressed: Time`. `pressed` is set at the start, and again when the activation reacts to a press of its own source and takes it (a tap dance's latest tap, Rule 5.10's "most recent press").
- **The hand-over, for an activation that deferred nothing** (deferred events come with 3b), at step time *T*:
  1. End the activation's claims as one change, then its scoped writes (Rules 5.10, 6.7). The slot stays live, with the same `ActId`.
  2. `become`: the successor starts with `Press(source)` at event time `pressed`. `become tap`: it starts with `Press(source)` at the reaction's event time, and `Release(source)` at that time is the first event handed to it (corrected after the final review: Rule 5.10 says "at the event time of the current reaction", not the step time).
  3. Then the event the activation was reacting to is handed to it, unless the activation took it, it is the start press itself, or (for `become tap`) it is `Release(source)`. A timer reaction hands nothing.
  4. Each handed event is delivered from the activation's position with `deliver(e, i, …)`, so if the successor lets it pass, it goes on behind (Rule 5.5).
  5. Before each handed event and at the end, every live timer with a deadline before *T* fires, earliest first, with its deadline as event time and *T* as step time (Rule 5.8).
  6. A successor that ends in `become` again repeats the hand-over from step 1, keeping the events not yet handed.
- **`deliver` stops at a become.** When the activation at position *i* becomes another behavior while reacting to *e*, the hand-over delivers *e* on from *i* (step 3); the outer walk stops (Rule 5.5, step 3).
- **A resident activation cannot become yet.** Residents are left out of milestone 2. A slot without a source that returns `Ending::Become` panics with a message naming the missing feature.
- **`become` outside a behavior.** A new `DiagKind::BecomeOutsideBehavior`, with the existing code `effect_not_allowed_here`. Message: "only a behavior can `become` another behavior (Rule 6.5)". It is reported for a `become` anywhere in a function, the keymap, a base or layer block, a binding or a constant. Ch. 7's catalog row "an effect where none may occur" is widened to "an effect, or a `become`, where none may occur" (Task 1), since `become` is not an effect (ch. 6).
- **Wording left over from #52 is fixed** (Task 1). These places still describe a behavior being tapped with `tap`:
  - Rules 5.14 and 7.16: "through `become` and `tap`", "only by `become` and `tap`";
  - Rule 6.5;
  - the ch. 5 negative example and the Follows-from text near TV 5.34;
  - ch. 7's catalog rows for `after_become` and `full` chains;
  - ch. 11's line 367.

  Each becomes "`become` (with or without `tap`)", or names `become tap`. The decision histories in ch. 5 and ch. 9 stay as written.
- **New cases do not use the library** (README, #29). The cases for TVs 5.3, 5.17 and 8.33 declare their own tap-hold stand-in, as TV 5.34's case does.
- **A cycle of `become` without a wait is not checked.** For example, `behavior a() { become b(); }` with `behavior b() { become a(); }` loops in one reaction. Rule 5.17 does not forbid it, so "every reaction ends" does not hold. This plan does not settle that. After the owner's approval of this plan, an issue records it; the runtime here loops as the program says.

## Global Constraints

- Compiler crates (`jobo-sema`, `jobo-ir`, `jobo-interp`): no `format!`, `write!`, print macros or `to_string` outside tests; no threads, files or clocks; they build for `wasm32-unknown-unknown`.
- `jobo-runtime` is `#![no_std]` without an allocator; no recursion whose depth the program does not bound, other than through `deliver` as today; builds for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`.
- Generic helpers called with several closures take `&mut dyn FnMut`.
- Diagnostics are data: a `DiagKind` and one renderer, `push_str` only.
- Spec changes are committed before their implementation (separate commits).
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; stage by path.

## Review Focus

1. **`become` while reacting to another key's press.** For `press(other _) => become y;`, the press is handed on: *y* first, then behind it. If *y* waits for that press it reacts; otherwise the press starts a new activation behind. TV 5.17 at 500 is this case.
2. **`become tap` at the key's own release.** The real release is not handed on, since the made-up one stands for it. A behavior tapped this way must finish and release its claim at *T* (TV 6.24).
3. **A successor whose term already ran out.** For `after(d)` in a successor started at the original press, the deadline is `pressed + d`, which can be before *T*. That timer fires during the hand-over, before the handed event (Rule 5.8), never after it.
4. **A become during `start`.** A behavior whose code becomes another before its first wait does so while reacting to its own press. That press is not handed again.
5. **Two activations, one becoming.** Activation positions do not shift during a delivery: `compact` runs only between steps, as today.

---

### Task 1: Specification fixes

**Files:**
- Modify: `docs/spec/05-behavior-semantics.md`, `06-effects.md`, `07-types-and-static-analysis.md`, `11-concrete-syntax.md`

- [ ] **Step 1:** Edit each place listed under "Wording left over from #52", and ch. 7's catalog row for Rule 6.5 ("an effect, or a `become`, where none may occur").
- [ ] **Step 2:** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: `0 drifts`.
- [ ] **Step 3:** Commit `spec: wording of \`become tap\` left over from #52; \`become\` outside a behavior`.

### Task 2: The runtime's hand-over

**Files:**
- Modify: `crates/jobo-runtime/src/behaviors.rs`, `src/queue.rs`, `src/run.rs`
- Modify: `crates/jobo-runtime/tests/double/mod.rs`
- Create: `crates/jobo-runtime/tests/become.rs`

**Interfaces:**
- Produces:
  - `Ending::Become { tap: bool }`;
  - `Behaviors::successor(&mut self, act: ActId) -> Self::Behavior`;
  - `ActivationSlot { source: Option<Source>, pressed: Time, .. }`.

- [ ] **Step 1: Extend the double.**
  - `Step::Become { tap: bool, to: Source }`: `to` is the script key of the successor.
  - `Step::NoteTime`: records `r.event_time()` into `times: Vec<Time>`.
  - `successor` returns the stored `to`.
  - `start` no longer asserts that the first event is `Press(b)`. It asserts only that the first event is a press, and keeps that press's source as the frame's own.
- [ ] **Step 2: Write the failing tests in `tests/become.rs`.** Each builds scripts and asserts the outputs, and `times` where named:
  - `become_ends_claims_then_starts_the_successor_at_the_original_press`: K0 claims A, waits; on `PressOther` it becomes script S, which claims B and waits for `ReleaseSelf`. At 0 press K0, at 50 press K1. Expected: `kb{A}` at 0; at 50 `kb{}`, then `kb{B}`. S's `NoteTime` gives 0.
  - `the_event_reacted_to_is_handed_on`: K0's successor waits for `PressOther { take: true }` and claims C. K1's press at 50 is taken by it, so no activation starts for K1 (`starts.len() == 1` plus the successor's start).
  - `an_event_the_successor_lets_pass_continues_behind`: the successor does not wait for K1's press, so K1's own activation starts (its script claims B).
  - `become_tap_gives_a_press_and_a_release_now`: on `ReleaseSelf` at 100, K0 does `become tap` to a successor that claims A and waits for `ReleaseSelf`. Expected at 100: `kb{A}`, `kb{}`; `NoteTime` gives 100; the real release is not handed again (the successor sees exactly one release).
  - `an_overdue_successor_timer_fires_during_the_hand_over`: K0 becomes, at 300, a successor that waits with timeout 200 and claims B in its `After` branch. The deadline 200 is before 300, so `kb{B}` comes at 300, before the handed event (K1's press, which claims C): `[(300, kb{B}), (300, kb{B, C})]`. The timer's `NoteTime` gives 200.
  - `a_successor_that_becomes_at_once_hands_over_again`: S becomes T at its start. T starts from the same press time, and the event is handed to T once.
  - `become_at_start_does_not_hand_the_press_again`: K0's script becomes S at once, and S waits for `PressSelf`. S does not receive K0's press.
  - `become_ends_scoped_writes`: K0 does a scoped write of variable 0 and becomes S. S's `NoteState(0)` sees the base value.
- [ ] **Step 3:** Run `cargo test -p jobo-runtime --test become`. Expected: compile errors (no `Step::Become`, no `Ending::Become`), then failures.
- [ ] **Step 4: Implement the hand-over** as "The hand-over" above:
  - `queue.rs`: `ActivationSlot` fields; `push` takes the source and time; `ended_with` takes the reaction's context, `enum Reacted { Start, Event { e: Event, took: bool }, Timer }`, and `b`. A `fn hand_over(&mut self, i: usize, tap: bool, pending: Option<Event>, at: Time, b: &mut B, out: &mut dyn FnMut(Time, Output))` loops while the successor's ending is `Become`.
  - `run.rs`: `expire` takes the step time apart from the deadline. `catch_up(&mut self, at, b, out)` fires live timers with a deadline before `at`.
  - `deliver` returns after a hand-over.
- [ ] **Step 5:** Run `cargo test -p jobo-runtime`. Expected: all pass, the existing tests unchanged.
- [ ] **Step 6:** Run `cargo clippy -p jobo-runtime --target thumbv7em-none-eabihf -- -D warnings`. Expected: clean.
- [ ] **Step 7:** Commit `feat(runtime): the hand-over of \`become\` (Rule 5.10)`.

### Task 3: IR, interpreter and lowering

**Files:**
- Modify: `crates/jobo-ir/src/cfg.rs`, `crates/jobo-interp/src/run.rs`, `crates/jobo-sema/src/lower/behavior.rs`, `crates/jobo-sema/src/features.rs`, `crates/jobo-sema/src/diag/render.rs`
- Test: `crates/jobo-interp/tests/behaviors.rs`, `crates/jobo-sema/tests/features.rs`

**Interfaces:**
- Consumes: Task 2's `Ending::Become`, `Behaviors::successor`.
- Produces: `jobo_ir::Term::Become { tap: bool, target: Expr }`.

- [ ] **Step 1: Write the failing interpreter tests**, through `go(keymap, rest, rows)`:
  - `become_starts_the_new_behavior_from_the_press`: `behavior b() { match await { press(other _) => become B; }; }` on K0, and `_ => C`. Press K0 at 0, press K1 at 50, release K0 at 60. Expected: `[(50, kb(0,&[B])), (50, kb(0,&[B, C])), (60, kb(0,&[C]))]`. `B`'s hold claims at the hand-over; K1's press passes it and starts K1's activation; K0's release ends only `B`.
  - `become_tap_of_an_item_taps_it`: `release(self) => become tap A;`. Release at 100 gives `kb{A}`, then `kb{}`, both at 100.
  - `become_tap_of_a_declared_behavior`: the tapped behavior claims A and waits for `release(self)`. It finishes at the made-up release.
  - `a_bootloader_successor_ends_the_run`: `release(self) => become bootloader();`.
- [ ] **Step 2:** Change `features.rs`: `Stmt::Become` is no longer reported, and `Feature::Become` and its render line go. Change `become_tap_is_left_out_until_become` to `become_tap_passes_the_gate`, which expects no diagnostic.
- [ ] **Step 3:** Run `cargo test -p jobo-interp --test behaviors`. Expected: the four tests fail (`not run` gap, or no IR term).
- [ ] **Step 4: Implement.**
  - `cfg.rs`: `Term::Become`.
  - `lower/behavior.rs`: `Stmt::Become { tap, target }` seals `Term::Become { tap, target: lx.at(target, Some(&Ty::Behavior)) }` and opens a new block, like `return`.
  - `interp/run.rs`:
    - `Term::Become` evaluates the target to a `BehaviorValue`, stores it in `successors: HashMap<u16, BehaviorValue>`, removes the frame, and returns `Ending::Become { tap }`.
    - `successor` removes and returns it. A missing one records `Fault::NotBehavior` and returns the finishing stand-in `keymap` uses.
- [ ] **Step 5:** Run `cargo test -p jobo-interp && cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 6:** Commit `feat: \`become\` and \`become tap\` run (Rule 5.10)`.

### Task 4: Rule 6.5 and Rule 5.17's checks

**Files:**
- Modify: `crates/jobo-sema/src/control.rs` (or the effects pass, wherever declarations are visited by kind), `src/diag/mod.rs`, `src/diag/render.rs`
- Test: `crates/jobo-sema/tests/control.rs`

- [ ] **Step 1: Write the failing tests.**
  - `become_in_a_function_is_an_error`: `fn f() { become B; }` gives one `effect_not_allowed_here` at `become`, with the message "only a behavior can `become` another behavior (Rule 6.5)".
  - `become_in_a_keymap_branch_is_an_error`: `keymap keys { K0 => become A; _ => B; }` gives the same, at that line.
  - `a_statement_after_become_is_an_error`: `behavior b() { become B; tap A; }` gives `after_become` at `tap A`.
  - `a_statement_after_become_tap_is_an_error`: the same with `become tap B;`.
  - `a_statement_after_an_if_that_becomes_is_allowed`: `behavior b(c: Bool) { if c { become B; }; tap A; }` gives no diagnostic.
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test control`. Expected: the first two fail; the `after_become` tests pass, since the check exists (they restore #56's removed coverage).
- [ ] **Step 3:** Implement `DiagKind::BecomeOutsideBehavior`, mapped to `Code::EffectNotAllowedHere`, reported by walking every declaration other than a behavior.
- [ ] **Step 4:** Run `cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(sema): \`become\` only in a behavior (Rule 6.5)`.

### Task 5: Conformance

**Files:**
- Modify: `conformance/implemented.toml`, `conformance/pending.toml`
- Create: cases for TVs 5.3, 5.13, 5.16, 5.17, 8.33, 9.34, 9.35 (`conformance/ch05/tv-5-03.{toml,jobo}`, …)

- [ ] **Step 1:** Add `"5.10"` to `implemented.toml`, with a comment naming plan 3a.
- [ ] **Step 2:** Write the seven cases from the vectors' tables and setups.
  - TVs 5.3, 5.17 and 8.33 declare a local tap-hold stand-in without deferring, as TV 5.34's case does. No new case imports `std`.
  - Remove the seven from `pending.toml`.
- [ ] **Step 3:** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: `0 drifts`.
- [ ] **Step 4:** Run `cargo run -q -p jobo-cli -- conformance run`. Expected: `total 184 0 31`. That is 167 passed before, plus the ten skipped cases above, plus the seven new ones.
  - A case that fails is a finding: fix the code it points to, not the case.
  - A case that still needs deferring is moved back to pending with a ruling.
- [ ] **Step 5:** Run the full checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and the wasm32 and thumb clippy lines of CI. Expected: all clean.
- [ ] **Step 6:** Commit `test(conformance): \`become\` cases run; TVs 5.3, 5.13, 5.16, 5.17, 8.33, 9.34, 9.35 added`.
