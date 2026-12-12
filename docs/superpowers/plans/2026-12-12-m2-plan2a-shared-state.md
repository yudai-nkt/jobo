# Milestone 2, Plan 2a: Shared State and Scoped Writes — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a program may declare shared state, read it (in behaviors, in functions with `involves reads`, in the keymap and in indicator bindings), write it plainly and with `scoped x := v`, and `jobo run` gives the outputs Rules 3.6 and 6.7 define.

**Architecture:** The runtime owns shared state (design §5.2), decided by the owner on 2026-12-12:
- `jobo-runtime` stays generic over the value type. It gets the behavior side's value type through `Behaviors::Value`.
- It keeps each variable's base value and the live scoped writes, in storage the caller gives.
- It works out what a variable reads, and ends an activation's scoped writes after its claims when it finishes.

The IR gains state reads and writes. The interpreter forwards them to the runtime through `Act`, and through a read-only `View` for the keymap and bindings. The front end stops rejecting `state` and `scoped … :=`, and names, types, checks the effects of, and lowers them.

**Tech Stack:** Rust (workspace crates `jobo-runtime`, `jobo-ir`, `jobo-interp`, `jobo-sema`, `jobo-cli`, conformance files).

**Roadmap:** `docs/superpowers/plans/2026-12-12-milestone-2-roadmap.md`. Its plan 2 is split into 2a (this plan) and 2b (layers: layer blocks, chains, scoped adds, Rule 8.10).

**Spec:**
- `docs/spec/`: Rules 3.6, 3.8, 5.3 (guards read), 6.1–6.5, 6.7 (except what needs `become`), 6.9 (reset restores state), 7.7 (coercion sites), 7.18 and 7.27.
- `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`: §5.2 ("The runtime owns … shared state and host state").

## Why this plan exists

Layers are shared state: `momentary(l)` is a scoped write and a wait for the release. Today the front end parses `state` and `scoped`, but the gate rejects both, names bind a state to `Entity::Error`, no pass types or checks the effects of reads and writes, and neither the IR nor the runtime has any state. Twelve cases already wait on Rule 3.6, and nine pending vectors need only Rules 3.6 and 6.7.

## Decisions made while planning (for the owner's review)

- **Values stay the behavior side's.** A state variable may be a record, an `Int` or an `Option` (Rule 7.18), so it does not fit a word. The no-alloc runtime therefore stores `B::Value`, which it only clones. Union for scoped adds, which needs to look inside a value, is 2b's, and will be asked of the behavior side.
- **Storage is the caller's, as for claims.** It consists of:
  - the initial values (`&[V]`, also used by `restart`);
  - the base values (`&mut [V]`);
  - the scoped-write slots (`&mut [ScopedSlot<V>]`). Rule 7.27 bounds these at one per variable per activation.

  The scenario runner sizes the slots as `ACTIVATIONS × variables`. A full slice panics, like the activation slice.
- **A scoped write belongs to the activation for now.** Rule 6.7 says "the behavior that executed it". These differ only once `become` replaces the behavior inside an activation (tap-hold), and then `become` ends the writes. So the slots are keyed by `ActId`.
- **The order of an ending is the runtime's.** On `Ending::Finish`, the runtime first ends the activation's claims, then its scoped writes, all at once (Rule 6.7). Deferred events (tap-hold) will go after that, in the same place.
- **Initial values are compile-time values.** A `state` initializer is evaluated like a `const` initializer (`eval.rs`), at its declared type, which makes it a coercion site (Rule 7.7). The IR carries `Program::states: Vec<Value>`. An initializer that is not a compile-time value gets the existing `not_compile_time` error. The specification only says "an initial value", and every vector writes a literal. Cost if wrong: a later revision that allows run-time initializers would need an init function in the IR.
- **Reading state where the language gives it is no effect.** In the keymap and in bindings, a state read is marked like a host read (`Op::read`) and is allowed (Rules 3.8, 6.5). Elsewhere it is `reads`, and a plain or scoped write is `writes`. The place of an assignment is not a read. `base_value(x)` reads like `x`.
- **New diagnostics:**
  - `NotState { what: StateUse }`, code `not_state`. It covers a `scoped` place, or the argument of `base_value`, that is not a state variable. `StateUse` is `Scoped` or `BaseValue`.
  - `CompileTimeState`, code `compile_time_state`: a state whose type is or contains `Behavior` or a function type (Rule 7.18).
- **`base_value` is a built-in function,** like `size` (`Vocab::BaseValue`).
- **State in imported modules is not lowered.** The standard library declares none, and user modules come later. A library unit that declares state is reported as `Feature::Imported`, through the existing path.
- **The keymap and the bindings read state through `View`,** which the interpreter implements for `jobo_runtime::State<'_, Value>`. A behavior reads it through `Act`, because its `Reaction` already holds the state mutably. A read with neither is `Fault::NoState`.

## Global Constraints

- **Clean room (CLAUDE.md):**
  - Never read the source of QMK, TMK, Vial or kanata.
  - Never read ChibiOS at all.
  - Subagents are told the same.
- **Search tools:** never use `grep`, `rg` or `egrep`. Use Python, awk or ast-grep.
- **Compiler crates** (`jobo-diag`, `jobo-syntax`, `jobo-sema`, `jobo-ir`, `jobo-interp`):
  - no `format!`, `write!`, print macros or `to_string` (tests may format);
  - no threads, files or clocks;
  - they build for `wasm32-unknown-unknown`.
- **`jobo-runtime`:**
  - `#![no_std]`, no allocator;
  - storage comes as slices;
  - it builds for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`.
- **Generics compiled once (CLAUDE.md):**
  - `Runtime` is already generic over `B`, and stays so; one `B` per build.
  - The interpreter uses `dyn` (`Act`, `View`), not generics.
- **Diagnostics are data:** a span and a typed kind. Their text is made in `diag/render.rs`, with `push_str` only.
- **Git:**
  - Stage files by path; never `git add -A`.
  - Never commit the repository-root `README.md`.
  - Never merge PRs.
- **Before each commit,** run the checks and read their output. Never chain a commit after the checks with `;`.
- **Checks:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo clippy -p jobo-diag -p jobo-syntax -p jobo-sema -p jobo-ir -p jobo-interp -p jobo-runtime --target wasm32-unknown-unknown -- -D warnings`
  - `cargo build -p jobo-runtime --target thumbv7em-none-eabihf`
  - `cargo fmt --check`
  - `cargo run -p jobo-conformance` (from Task 6 on)
- **Commit messages** end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Overlapping scoped writes, released out of order** (A holds `Nav`, B holds `Sym`, A is released first). The variable reads B's write, then the base value. No saved value is ever restored. Test: `runtime/tests/state.rs::out_of_order_release_reads_the_latest_live`.
2. **A plain write while a scoped write is live** changes only the base value, which shows once the scoped write ends (TV 6.25). Test: `runtime/tests/state.rs::a_plain_write_under_a_scoped_one_shows_later`.
3. **A second scoped write by the same activation** replaces its first, and becomes the latest, ahead of others made in between (Rule 6.7, second sentence). Test: `runtime/tests/state.rs::a_second_scoped_write_replaces_and_is_latest`.
4. **The place of `x := v` is not a read.** A behavior that only writes needs `writes`, not `reads`; the reverse holds for one that only reads. Test: `sema/tests/effects.rs::an_assignment_place_is_not_a_read`.
5. **`reset` restores every variable to its initial value and drops every scoped write** (Rule 6.9; TV 6.33 states it, but its case needs other rules). Test: `runtime/tests/state.rs::restart_restores_initial_values`.

---

### Task 1: The runtime holds shared state

**Files:**
- Create: `crates/jobo-runtime/src/state.rs`, `crates/jobo-runtime/tests/state.rs`
- Modify:
  - `crates/jobo-runtime/src/lib.rs`, `behaviors.rs`, `queue.rs`, `run.rs`;
  - `crates/jobo-runtime/tests/double/mod.rs` and the other runtime tests (constructor and trait changes);
  - `crates/jobo-interp/src/run.rs` and `scenario.rs`, `crates/jobo-interp/tests/common/run.rs`. These are minimal: `type Value = jobo_ir::Value`, and empty state.

**Interfaces:**
- Produces, in `jobo_runtime`:

  ```rust
  pub struct ScopedSlot<V> { /* Option<{ owner: ActId, var: u32, seq: u64, value: V }> */ }
  impl<V> Default for ScopedSlot<V>;          // no `V: Default` bound
  impl<V: Clone> Clone for ScopedSlot<V>;

  pub struct State<'s, V> { /* initial, base, scoped, next seq */ }
  impl<'s, V: Clone> State<'s, V> {
      /// Copies `initial` into `base`; panics if their lengths differ.
      pub fn new(initial: &'s [V], base: &'s mut [V], scoped: &'s mut [ScopedSlot<V>]) -> Self;
      /// The latest live scoped write of `var`, else its base value (Rule 6.7).
      pub fn read(&self, var: u32) -> &V;
      pub fn base(&self, var: u32) -> &V;
      pub(crate) fn write(&mut self, var: u32, v: V);
      /// Replaces `owner`'s own scoped write of `var`, if any, with a new latest one.
      pub(crate) fn scoped(&mut self, owner: ActId, var: u32, v: V);
      pub(crate) fn end(&mut self, owner: ActId);
      pub(crate) fn clear(&mut self);          // base := initial, no scoped write
  }
  ```

- `Behaviors` gains `type Value: Clone;`. Its methods change:
  - `keymap(&mut self, source: Source, host: &HostState, state: &State<'_, Self::Value>)`;
  - `indicator(&mut self, index: u16, host: &HostState, state: &State<'_, Self::Value>) -> bool`;
  - `start`, `offer` and `timeout` take `&mut Reaction<'_, '_, Self::Value>`.
- `Reaction<'r, 's, V>` gains:
  - the field `state: &'r mut State<'s, V>`;
  - `pub fn read(&self, var: u32) -> &V` and `pub fn base(&self, var: u32) -> &V`;
  - `pub fn write(&mut self, var: u32, v: V)` and `pub fn scoped(&mut self, var: u32, v: V)`. The owner of a scoped write is the reaction's `owner`.
- `Runtime::new(indicators, activations, claims, state: State<'s, B::Value>)`.
- On `Ending::Finish`, `ended_with` calls `claims.end_all`, then `state.end(id)`. `restart` calls `state.clear()`.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-runtime/tests/state.rs`. Extend the double with:
  - `Step::Write(u32, u8)` and `Step::Scoped(u32, u8)`;
  - `Step::NoteState(u32)`, which records `r.read(var)` into `Double::state_notes`.

  Each test uses `type Value = u8`, 2 variables with initial values `[0, 0]`, and 8 activation slots × 2 scoped slots.
  - `out_of_order_release_reads_the_latest_live`: K0's script is `Scoped(0, 1)` then a wait for its release; K1's is `Scoped(0, 2)` then the same wait; K2's is `NoteState(0)`. Rows: press K0, press K1, release K0, press K2, release K1, press K2. `state_notes == [2, 0]`.
  - `a_plain_write_under_a_scoped_one_shows_later`: K0 is `Scoped(0, 1)` and a wait; K1 is `Write(0, 2)`; K2 is `NoteState(0)`. Rows: press K0, press K1, press K2, release K0, press K2. Notes `[1, 2]`.
  - `a_second_scoped_write_replaces_and_is_latest`: K0 is `Scoped(0,1)`, a wait for `PressOther`, `Scoped(0,3)`, a wait for its release. K1 is `Scoped(0,2)` and a wait for its release. Rows: press K0, press K1, press K2 (K0 rewrites; K2 notes), release K1, press K3, release K0, press K3. K2 and K3 are `NoteState(0)`. Notes `[3, 3, 0]`.
  - `finishing_ends_scoped_writes_after_claims`: K0 is `Claim(A)`, `Scoped(0, 1)`, a wait for its release. An indicator binding reads `state.read(0) == 1`. Releasing K0 gives `kb{}` first, then `ind(0, off)` at the same timestamp.
  - `restart_restores_initial_values`: write `Write(1, 5)` and a live `Scoped(0, 1)`, call `restart`, then note both variables: `[0, 0]`.
  - `the_keymap_sees_state`: the double's keymap notes `state.read(0)` on each call. After `Write(0, 4)` by one key, the next press's keymap call sees `4`.

- [ ] **Step 2: Run them to see them fail.** Run `cargo test -p jobo-runtime --test state`. Expected: compile errors (`State`, `ScopedSlot` and `Behaviors::Value` do not exist).

- [ ] **Step 3: Implement** `state.rs` and the interface changes above.
  - `read` takes the slot of `var` with the highest `seq`.
  - `scoped` with a full slice panics with "the scoped-write slice is full: the program's bound is too small".
  - Update the double, the other runtime tests, and the interpreter's `Interp` (`type Value = jobo_ir::Value`; ignore `state` for now). Update `run_scenario` and `tests/common/run.rs`: pass `State::new(&[], &mut [], &mut [])`.

- [ ] **Step 4: Run the checks.** Run `cargo test --workspace`, both clippy runs, the thumbv7em build, and `cargo fmt --check`. Expected: all pass, and conformance is unchanged (122 passed / 0 failed / 51 skipped).

- [ ] **Step 5: Commit:** `feat(runtime): shared state and scoped writes, owned by the runtime`.

### Task 2: The IR and the interpreter read and write state

**Files:**
- Modify:
  - `crates/jobo-ir/src/lib.rs`, `expr.rs`, `cfg.rs`;
  - `crates/jobo-interp/src/eval.rs`, `run.rs`, `scenario.rs`, `fault.rs`;
  - `crates/jobo-cli/src/run.rs` (fault text);
  - `crates/jobo-interp/tests/common/run.rs`.
- Test: `crates/jobo-interp/tests/state.rs` (new), with hand-built IR.

**Interfaces:**
- Consumes: Task 1's `State`, `Reaction::{read, base, write, scoped}`, `Behaviors::Value`.
- Produces:
  - `ir::Program::states: Vec<Value>` (initial values, by variable) and `ir::Symbols::states: Vec<String>`;
  - `ir::Expr::State(u32)` and `ir::Expr::BaseValue(u32)`;
  - `ir::Stmt::Write(u32, Expr)` and `ir::Stmt::Scoped(u32, Expr)`;
  - `Act` gains `fn read(&self, var: u32) -> Value`, `fn base(&self, var: u32) -> Value`, `fn write(&mut self, var: u32, v: Value)` and `fn scoped(&mut self, var: u32, v: Value)`;
  - `pub(crate) trait View { fn read(&self, var: u32) -> Value; fn base(&self, var: u32) -> Value; }`, implemented for `jobo_runtime::State<'_, Value>`;
  - `Env` gains `view: Option<&'a dyn View>`, and `call_with` takes it after `act`;
  - `Fault::NoState`, "state was read where no state is given".

- [ ] **Step 1: Write the failing tests** in `crates/jobo-interp/tests/state.rs`. Build `ir::Program`s by hand, with `states: vec![Value::Bool(false)]`:
  - `a_behavior_writes_and_the_keymap_reads`: K0 runs `Write(0, true)` and finishes. The keymap is `if State(0) { Hold(B) } else { Hold(A) }`. Rows: press/release K0, press/release K1, which gives `kb{B}`, `kb{}`.
  - `a_scoped_write_ends_with_its_activation`: K0 runs `Scoped(0, true)` and waits for its release. Rows: press K0, press/release K1 (`kb{B}`…), release K0, press K1 (`kb{A}`).
  - `a_binding_reads_state`: `bindings[0]` is `State(0)`. A behavior that writes `true` turns the indicator on at the end of the timestamp.
  - `a_function_called_by_a_behavior_writes`: the behavior calls a function whose body is `Block([Write(0, true)], None)`. The effect is the same as the first test.
  - `base_value_ignores_live_scoped_writes`: under a live `Scoped(0, true)`, another key notes `BaseValue(0)` through a binding or keymap, and sees `false`.
  - In `faults.rs`: `reading_state_without_state_is_a_fault`. `jobo_interp::call` on a function whose body is `State(0)` gives `Err(Fault::NoState)`.

- [ ] **Step 2: Run them to see them fail.** Run `cargo test -p jobo-interp --test state --test faults`. Expected: compile errors (no `states`, `Expr::State` or `Stmt::Write`).

- [ ] **Step 3: Implement.**
  - `Env::eval` evaluates `Expr::State` and `Expr::BaseValue` through `act`, else `view`, else `Fault::NoState`.
  - `Env::stmt` performs `Write` and `Scoped` through `act`, else `Fault::NoReaction`.
  - `Acting` forwards the new methods to its `Reaction`.
  - `Interp::keymap` and `Interp::indicator` pass `Some(state)` as `view`.
  - `run_scenario` and the test helper build `State::new(&program.states, &mut base, &mut scoped)`, with `base = program.states.clone()` and `ACTIVATIONS * program.states.len()` scoped slots.
  - Add the CLI text for `NoState`, beside `NotItem` and `NoReaction`.

- [ ] **Step 4: Run the checks.** Expected: all pass; conformance unchanged.

- [ ] **Step 5: Commit:** `feat: state reads and writes in the IR, run by the interpreter on the runtime`.

### Task 3: The front end names and types state

**Files:**
- Modify:
  - `crates/jobo-sema/src/features.rs`, `names/mod.rs`, `names/scope.rs`, `builtins.rs`;
  - `types/decls.rs`, `infer/expr.rs`, `infer/stmt.rs`;
  - `diag/mod.rs`, `diag/render.rs`;
  - `program.rs` (`decl_ty` for a state), if needed.
- Test: `crates/jobo-sema/tests/names.rs`, `infer.rs`, `types.rs`, `features.rs`.

**Interfaces:**
- Produces:
  - `Entity::State(DeclId)`;
  - `Vocab::BaseValue` (`"base_value"`);
  - `DiagKind::NotState { what: StateUse }` with `pub enum StateUse { Scoped, BaseValue }`, code `not_state`;
  - `DiagKind::CompileTimeState`, code `compile_time_state`;
  - `p.decl_ty(d)` gives `DeclTy::Value(t)` for a state, `t` being its written type.

- [ ] **Step 1: Write the failing tests:**
  - `features.rs`: `state_and_scoped_writes_are_not_left_out`. A program with `state lower: Bool = false;` and a behavior with `scoped lower := true;` has no `left_out`. `scoped_add_is_still_left_out`: `scoped s |= #{A}` is `left_out` at the place.
  - `names.rs`: `a_state_can_be_assigned`. `x := true;` for a state `x` gives no `assign_to_immutable`. `a_scoped_place_must_be_a_state`: `var v = 1; scoped v := 2;` gives `not_state`. `base_value_of_a_local_is_an_error`: `base_value(v)` gives `not_state`.
  - `infer.rs`:
    - `a_state_reads_as_its_type`: `let y: Int = lower;` with `lower: Bool` gives `type_mismatch`.
    - `a_state_initializer_is_a_coercion_site`: `state k: KeyIntent = A;` is accepted.
    - `a_scoped_value_is_a_coercion_site`.
    - `base_value_has_the_state_type`.
  - `types.rs`: `a_state_cannot_hold_a_behavior`. `state b: Behavior = A;` gives `compile_time_state` (Rule 7.18). A record field of type `Behavior` gives the same.

- [ ] **Step 2: Run them to see them fail.** Run `cargo test -p jobo-sema --test features --test names --test infer --test types`. Expected: the new tests fail (`left_out`, `unknown_name`, or a missing code).

- [ ] **Step 3: Implement.**
  - The gate:
    - stops reporting `DeclKind::State`;
    - walks its type and value;
    - walks a `Stmt::Scoped` whose `op` is `:=`;
    - still reports `Feature::ScopedAdd` for `|=`.
  - Names bind `Entity::State`. `scope.rs`'s assignment check allows a state.
  - The `scoped` place and the `base_value` argument must be a bare name of a state; otherwise `NotState`.
  - Types lower the state's written type and check Rule 7.18.
  - Inference:
    - types a state name by its declared type;
    - makes the initializer, the right side of an assignment to a state and a scoped value coercion sites of that type;
    - types `base_value(x)` as `x`'s type.
  - Render:
    - `not_state`: "`scoped` writes only a shared state variable (Rule 6.7)" and "`base_value` reads only a shared state variable (Rule 6.7)";
    - `compile_time_state`: "shared state cannot hold a behavior or a function (Rule 7.18)".

- [ ] **Step 4: Run the checks.** Expected: all pass.
  - The lowering now meets state names it cannot lower. Any accepted program that reaches it must still give `left_out` (`NotRun`), never panic. Verify this with a `features.rs` test, `a_state_program_is_not_run_yet`, which Task 5 deletes.
  - Conformance: some static 3.6 cases may change verdict, and are not yet run (3.6 is not in `implemented.toml`).

- [ ] **Step 5: Commit:** `feat(sema): shared state is named and typed; scoped writes accepted`.

### Task 4: Effects of reads and writes

**Files:**
- Modify: `crates/jobo-sema/src/effects.rs`.
- Test: `crates/jobo-sema/tests/effects.rs`.

**Interfaces:**
- Consumes: `Entity::State`, `Vocab::BaseValue`.
- Produces: `perform` records:
  - a state read as `READS` with `read: true`;
  - an assignment to a state, and a scoped write, as `WRITES` with `read: false`;
  - `base_value(x)` as `READS` with `read: true`.

- [ ] **Step 1: Write the failing tests:**
  - `tv_6_2_a_pure_function_calls_one_that_reads`: the program of TV 6.2 gives `effect_not_listed` at the call in `pick`.
  - `tv_6_3_a_behavior_writes_without_saying_so`: gives `effect_not_listed`.
  - `an_assignment_place_is_not_a_read`: `behavior w() involves writes { x := true; }` gives no error. `behavior r() involves reads { if x { }; }` gives no error. `behavior w2() involves reads { x := true; }` gives an error for `writes`.
  - `the_keymap_and_bindings_read_state_freely`: `keymap keys(src) = match lower { true => A; false => B; };` and `bind Ind = lower;` give no error (Rule 6.5).
  - `a_keymap_cannot_write`: a keymap that calls a `writes` function gives `effect_not_allowed_here`.
  - `a_guard_may_read_state`: `match await { press(self) if lower => (); };` gives no error.
  - `a_scoped_write_is_writes`.

- [ ] **Step 2: Run them to see them fail.** Run `cargo test -p jobo-sema --test effects`. Expected: TV 6.2/6.3 and `a_scoped_write_is_writes` fail (no error is found).

- [ ] **Step 3: Implement in `perform`.** For `Stmt::Assign` whose place is a state, record `WRITES`, and do not record the place's name as a read: skip the place span when the walk reaches it. Do the same for `Stmt::Scoped`. A `Name` expression whose entity is `Entity::State`, and a `base_value` call, record `READS` with `read: true`.

- [ ] **Step 4: Run the checks.** Expected: all pass.

- [ ] **Step 5: Commit:** `feat(sema): reading and writing state are effects`.

### Task 5: Initial values and the lowering

**Files:**
- Modify:
  - `crates/jobo-sema/src/eval.rs` (initial values);
  - `lower/mod.rs` (the state index, `program.states`, `symbols.states`);
  - `lower/expr.rs` (names, `Assign`, `Scoped`, `base_value`);
  - `lower/reach.rs`, if a library unit's state needs `Imported`.
- Test: `crates/jobo-interp/tests/state.rs` (from source), `crates/jobo-sema/tests/features.rs`, `eval.rs`.

**Interfaces:**
- Consumes: Task 2's IR, and Tasks 3–4.
- Produces: `consts` also holds each state's initial value, keyed by its item. The lowering numbers states in declaration order.

- [ ] **Step 1: Write the failing tests:**
  - `eval.rs`: `a_state_initializer_must_be_compile_time`. `state x: Bool = host.caps_lock;` gives `not_compile_time`.
  - `interp/tests/state.rs`, compiled from source with `common::program`:
    - `tv_3_1_one_key_two_outputs_by_state`: the first example of ch. 3, with the rows of TV 3.1.
    - `a_scoped_write_in_source_ends_on_release`: TV 4.34's `hold_lower` and binding.
    - `lock_reads_the_base_value`: TV 6.26's shape.
  - `features.rs`: delete `a_state_program_is_not_run_yet`. Add `a_state_program_is_lowered`: `analysis.ir.is_some()` and `ir.states == [Value::Bool(false)]`.

- [ ] **Step 2: Run them to see them fail.** Expected: `left_out` from the lowering; `ir` is `None`.

- [ ] **Step 3: Implement.**
  - `eval.rs` evaluates each `state` initializer as a `const`, at its declared type.
  - The lowering maps a name of `Entity::State(d)` to `Expr::State(n)`.
  - It lowers an `Assign` whose place is a state to `Stmt::Write(n, value)`, a `Scoped` to `Stmt::Scoped(n, value)`, and `base_value(x)` to `Expr::BaseValue(n)`. Each value is lowered `at` the state's type.
  - It fills `program.states` and `symbols.states`.

- [ ] **Step 4: Run the checks.** Expected: all pass.

- [ ] **Step 5: Commit:** `feat: shared state runs end to end`.

### Task 6: Conformance

**Files:**
- Modify: `conformance/implemented.toml` (add `"3.6"` and `"6.7"`, with a comment), `conformance/pending.toml`.
- Create: case files (`.toml` and `.jobo`) for TVs 3.1, 3.3, 3.9, 6.22, 6.23, 6.24, 6.25, 6.26 and 6.28, following `conformance/README.md`. The ch. 6 cases declare the chapter's `type Layer`, `state layer` and the behaviors the vector names (`momentary`, `toggle`, `lock`), as the chapter's setup states them. A case whose vector names a library behavior that needs deferring stays pending, with a line in the README.

- [ ] **Step 1: Add the case files and the two rules.** Then run `cargo run -p jobo-conformance`.

- [ ] **Step 2: Read the result.** Expected:
  - 0 failed and 0 drifts;
  - the twelve existing cases whose `needs` is within `["3.6"]` or `["3.6", "6.7"]` now run and pass (TVs 3.26, 4.32, 4.34, 4.35, 6.3, 6.6, 6.8, 7.12, 7.17, 7.27, 7.45, 11.7);
  - the nine new cases pass.

  A case that fails is a finding: fix the code, not the case. Change a case only where it does not say what its vector says, and record that as a ruling.

- [ ] **Step 3: Run the checks, then commit:** `test(conformance): shared state cases run; TVs 3.1, 3.3, 3.9, 6.22–6.26, 6.28 added`.
