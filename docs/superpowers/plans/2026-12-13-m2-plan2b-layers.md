# Milestone 2, Plan 2b: Layers — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a program may declare layer blocks, read a layer set through a layer chain in its keymap, and hold layers with `scoped x |= s`. `jobo run` gives the outputs Rules 8.6–8.9 define, and the three errors of Rule 8.10 are reported. The `unused_layer` warning is not part of this plan.

**Architecture:**
- The runtime keeps live scoped adds beside the scoped writes it already owns (plan 2a). A read is then the union of two things: the latest live scoped write, or else the base value; and every live scoped add of the variable. The runtime cannot look inside a value, so the caller gives it the union as a function pointer.
- The IR gains `Stmt::ScopedAdd`. A layer chain needs no new IR: the lowering expands it into the nested `match` of Rule 8.7, using `in`, `Expr::State` and `Pattern::Some`.
- The front end stops gating layer blocks, chains and `|=`. It then names, types, checks the effects of and lowers them, and adds Rule 8.10's errors.

**Tech Stack:** Rust (workspace crates `jobo-runtime`, `jobo-ir`, `jobo-interp`, `jobo-sema`, `jobo-cli`, conformance files).

**Roadmap:** `docs/superpowers/plans/2026-12-12-milestone-2-roadmap.md`, plan 2b.

**Spec:**
- `docs/spec/`:
  - Rules 8.1, 8.4–8.10, except Rule 8.10's `unused_layer`;
  - Rules 6.5 (blocks are pure), 6.7 (as 8.8 extends it), 7.15 and 7.27;
  - Rule 9.2 (`noop`, TV 9.2).
- `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md` §5.2: the runtime owns shared state.

## Why this plan exists

Plan 2a made shared state and scoped writes run. What layers still need is all front end and one runtime operation:
- Layer blocks, chains and `scoped |=` are parsed, but the gate (`features.rs`) rejects all three.
- Base blocks are checked as `Place::Keymap`, which exempts state reads. So a base block that reads state is accepted, where TV 8.21 says it is an error.
- The runtime has no scoped add.

Twenty-six pending vectors (nine static, sixteen dynamic, and TV 9.2) need only Rules 8.6–8.10 on top of what is implemented.

## Decisions made while planning (for the owner's review)

- **The union is the caller's, given as a function pointer.** `State::new` takes a further `union: fn(&mut V, &V)`. The runtime calls it only to compute a read.
  - *What needs a union.* A layer variable is a set. Its base value, its latest scoped write and each owner's scoped add are kept apart, so that `end(owner)` can drop exactly that owner's part. A read joins them: the base or the latest write, then the union of every live add. The runtime is generic over the value type `V`: the interpreter uses `jobo_ir::Value`, a firmware may use a `u32` holding the set as bits. So the runtime cannot join two values itself. The caller must say how.
  - *The usual way, a trait.* In Rust, "every `V` can do this" is normally a trait: `jobo-runtime` would declare `trait Union { fn union_with(&mut self, other: &Self); }`, and `State<V: Union>` would call it. Each value type then implements the trait once.
  - *Why the trait is awkward here.* Rust's orphan rule allows `impl Trait for Type` only in the crate that declares the trait or the crate that declares the type. The trait would be in `jobo-runtime` and `Value` is in `jobo-ir`; the interpreter, `jobo-interp`, is neither. There are three ways round it, and none is free:
    - `jobo-runtime` depends on `jobo-ir` and writes the impl. Ruled out by the design (§5.1): the runtime is `no_std` and goes into every firmware, and `jobo-ir` is the compiler's `std` data.
    - `jobo-ir` depends on `jobo-runtime` and writes the impl. Possible, and nothing forbids it. But the compiler's data model would then be shaped by the runtime's interface, and the two crates, unrelated today, would have to change together.
    - `jobo-interp` wraps the value in its own type (`struct RtValue(Value)`, a "newtype") and implements the trait for that. Possible, but every value passed in or out of `State` is wrapped and unwrapped.
  - *The way chosen, a function pointer.* `fn(&mut V, &V)` is the type of a plain function: an address, nothing more. The caller passes the join as an ordinary argument: the interpreter passes `|a, b| a.union_with(b)`, using `Value::union_with` defined in `jobo-ir` itself; a firmware passes `|a, b| *a |= *b`. (A closure that captures nothing converts to a `fn` pointer.) This adds no dependency between crates, and it fits the runtime's constraints:
    - no generics: `State<V>` gets no second type parameter. With one, each different closure would compile a separate copy of `State` (monomorphization), against CLAUDE.md's rule on code size;
    - no `dyn`: no trait object and no vtable;
    - no allocator: unlike a `Box<dyn Fn>`, it needs no heap, so the runtime stays `no_std` without `alloc`.
  - *What it costs.* The call is indirect, once per live add on each read, which is negligible. The function cannot capture surroundings; a union needs none. Each `State` holds one more pointer (4 bytes on the device).
  - Cost if wrong: one argument to replace by a trait later.
- **A read returns a value, not a reference.** `State::read`, `Reaction::read` and `View::read` give `V`, because a union is a new value. The interpreter cloned every read already.
- **A scoped add and a scoped write are separate slots.**
  - `ScopedSlot` gains a kind, `Write` or `Add`.
  - A behavior may hold one of each per variable: Rule 8.8 says "at most one scoped add per variable", and Rule 6.7 says one scoped write.
  - So the scenario runner sizes the slots at `ACTIVATIONS × variables × 2`.
  - Rule 7.27 counts only scoped writes. It is read here as covering scoped adds through Rule 8.8. This needs no specification change: Rule 8.8 bounds them the same way.
- **Adds have no sequence.** A union does not depend on order. A second add by the same owner and variable replaces the first, and an add ends with its owner. Both happen in `State::end`, together with the owner's scoped writes, after its claims (Rule 8.8, fourth paragraph).
- **One entity for both kinds of block.** `Entity::Base(DeclId)` is renamed `Entity::Block(DeclId)`. Whether it is a base or a layer block, and so whether its result is `Behavior` or `Option<Behavior>`, is read from the declaration. Every pass that matches `DeclKind::Base` matches `DeclKind::Layer` beside it:
  - names, types, inference, patterns (exhaustiveness);
  - effects, `activation.rs` (Rule 5.14);
  - the lowering, `modules.rs`.
- **Blocks are pure functions, without the keymap's reads (TV 8.21).**
  - `Fx::pure` gains `reads_given: bool`. It is true for the keymap declaration and bindings, which read state and host state as their arguments (Rules 3.8, 4.25). It is false for base and layer blocks.
  - In a block, a state read is reported as `EffectNotAllowedHere { effect: Reads, place: Place::Block }`.
  - This applies to host state too. Rule 8.1 says state reaches a block "only if the keymap passes it", and host state is given to the keymap the same way (Rule 6.5).
  - Cost if wrong: an existing case whose base block reads `host` now fails, and the conformance run shows it.
- **A chain's layer names are resolved in the layer type, by inference.**
  - The names pass resolves the chain's head, entry expressions and `over`, but not the entry names.
  - Inference reads the head's type `Set<T>` and looks each entry name up among `T`'s variants. It records the variant's index by the name's span in `layers: HashMap<Span, u32>` of its results. The lowering reads that map.
  - This is "resolved in *T*, needs no qualification" (Rule 8.7). A variant of another type is reported as not a layer (TV 8.11), not as an ambiguous variant.
- **A chain lowers to Rule 8.7's nested `match`,** with no new IR. Entry *i* becomes:

  `Match(If(Binary(In, Const(Variant(t, vᵢ, [])), State(s)), eᵢ, Const(None)), [Some(Bind(slot)) => Local(slot), Wild => Rᵢ₊₁])`

  Each entry has a fresh local slot. `eᵢ` is lowered `at` `Option<Behavior>`, and `over` `at` `Behavior`.
- **New diagnostics:**
  - `StateUse::Chain`, under the existing `not_state`: a chain head that is not a shared state variable.
  - `NotSet { site: SetSite, found: TypeDesc }`, code `not_set`, with `pub enum SetSite { ScopedAdd, Chain }`. It covers:
    - a scoped add to a state that is not of a `Set` type (TV 8.17);
    - a chain over a state that is not of type `Set<T>` with `T` an enumeration whose variants carry no values (TV 8.13).
  - `NotALayer { set: TypeDesc }`, code `not_a_layer`: a chain entry name that is not a variant of the element type (TV 8.11). `set` is the head's type.
  - `DuplicateLayer { first: Span }`, code `duplicate_layer`: the second entry of one layer in one chain (TV 8.12).
  - `ChainOutsideKeymap`, code `chain_outside_keymap`: a chain outside a keymap declaration (Rule 8.7).
  - `Place::Block`, rendered "a base or layer block".
- **`Feature::LayerBlock`, `Feature::LayerChain` and `Feature::ScopedAdd` are removed.** Nothing is gated any more.
- **Dynamic cases replace the ch. 8 program's `K8`.** `K8 => tap_or_hold(…)` calls a library behavior that defers, so the library unit is not lowered (`Imported`), and no case using that program could run. The cases whose rows never touch `K8` write `K8 => I;` instead, with a comment.
- **These vectors stay pending:**
  - TVs 8.31, 8.32, 8.33 and 8.46 need deferring, `become` or a tap of a behavior. They come with tap-hold.
  - TVs 8.14 and 8.15 need `unused_layer` and `@expect`.
  - TVs 8.18, 8.36, 8.37 and 8.44 need Rule 8.11.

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
- **Generics compiled once:** the interpreter uses `dyn` (`Act`, `View`); the union is a `fn` pointer.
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
  - `cargo run -q -p jobo-cli -- conformance run` and `… conformance drift`
- **Commit messages** end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A scoped write and scoped adds of one set at once.** The value is the union of the latest scoped write (or the base value) and every live add. Ending the write leaves the adds, and the reverse holds too. Test: `runtime/tests/state.rs::a_scoped_write_and_adds_union`.
2. **One owner, two variables, or one variable, both kinds.** A second add replaces only the same owner's add of the same variable. It never touches that owner's scoped write, or its add of another variable. Test: `runtime/tests/state.rs::a_second_add_replaces_only_its_own`.
3. **A block that reads host state** is an error, like one that reads shared state; the keymap declaration itself still may. Test: `sema/tests/effects.rs::a_block_reading_host_state_is_an_error`.
4. **Rule 5.14 and the behaviors the keymap can start** see through layer blocks and chain entries. A behavior reachable only from a layer block is checked as one in a base block. Test: `sema/tests/activation.rs::lingering_is_checked_through_layer_blocks`, or the file that holds the Rule 5.14 tests.
5. **A chain whose entry is a behavior, not an option** (TV 8.42) never falls through. The lowering must coerce `eᵢ` to `Some` before the `match`, not after. Test: `interp/tests/layers.rs::an_entry_that_is_a_behavior_hides_the_rest`.

---

### Task 1: The runtime holds scoped adds

**Files:**
- Modify:
  - `crates/jobo-runtime/src/state.rs`, `behaviors.rs`;
  - `crates/jobo-runtime/tests/double/mod.rs`, `tests/state.rs`, and every `State::new` call in the runtime tests;
  - `crates/jobo-interp/src/run.rs`, `scenario.rs`, `eval.rs` (`View`), `crates/jobo-interp/tests/common/run.rs`. Here only the `read` signature and the `union` argument change.
  - `crates/jobo-ir/src/value.rs`.

**Interfaces:**
- Produces, in `jobo_runtime`:

  ```rust
  impl<'s, V: Clone> State<'s, V> {
      pub fn new(initial: &'s [V], base: &'s mut [V], scoped: &'s mut [ScopedSlot<V>],
                 union: fn(&mut V, &V)) -> Self;
      /// Rule 8.8: the latest live scoped write of `var`, or else its base
      /// value, united with every live scoped add of `var`.
      pub fn read(&self, var: u32) -> V;
      pub(crate) fn add(&mut self, owner: ActId, var: u32, v: V);   // replaces owner's add of var
      // `end(owner)` ends the owner's writes and adds; `clear` drops both.
  }
  impl Reaction<'_, '_, V> { pub fn read(&self, var: u32) -> V; pub fn add(&mut self, var: u32, v: V); }
  ```

- In `jobo_ir`: `impl Value { pub fn union_with(&mut self, other: &Value) }`. On two sets, it forms their sorted, deduplicated union. On anything else it does nothing: ill-formed IR, which the front end never produces.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-runtime/tests/state.rs`.
  - Extend the double with `Step::Add(u32, u8)`. Its `union` is `|a, b| *a |= *b`.
  - Each test uses 2 variables with initial values `[0, 0]`.
  - `two_adds_union_until_both_end` (TV 8.27's shape): K0 and K1 each run `Add(0, 1)`, then a wait for their release; K2 runs `NoteState(0)`. Rows: press K0, press K1, release K0, press K2, release K1, press K2. Notes `[1, 0]`.
  - `an_add_over_a_base_value` (TV 8.28): `Write(0, 1)` by K0; K1 runs `Add(0, 1)` and waits; then release K1. K2 notes `1`.
  - `a_plain_write_under_adds_keeps_them` (TV 8.29): K0 runs `Add(0, 2)` and waits; K1 runs `Write(0, 1)`. K2 notes `3`. After K0's release, K2 notes `1`.
  - `a_scoped_write_and_adds_union`: K0 runs `Scoped(0, 4)` and waits; K1 runs `Add(0, 1)` and waits. K2 notes `5`. After K0's release, K2 notes `1`. After K1's release too, K2 notes `0`.
  - `a_second_add_replaces_only_its_own` (TV 8.41's shape): K0 runs `Add(0, 1)`, `Scoped(0, 8)`, `Add(1, 2)`, then a wait for `PressOther`, then `Add(0, 4)` and a wait for its release. Pressing K1 makes K0 re-add. K2 notes both variables: `[12, 2]`. Variable 0 is the scoped write 8 united with the new add 4, and its old add 1 is gone; variable 1 keeps its add 2.
  - `restart_drops_adds`: a live `Add(0, 1)`, then `restart`; the note is `[0]`.
  - `base_ignores_adds`: under a live `Add(0, 1)`, a `NoteBase(0)` step notes `0`. Add `NoteBase` to the double if it is missing.

- [ ] **Step 2: Run them to see them fail.** Run `cargo test -p jobo-runtime --test state`. Expected: compile errors (`Step::Add`, the `union` argument, and `read` returning `&V`).

- [ ] **Step 3: Implement.**
  - `ScopedSlot` gains a kind. `scoped` finds the owner's `Write` slot of the variable, and `add` finds the owner's `Add` slot. A full slice panics with the existing message.
  - `read` folds the live `Add` slots of `var` into a clone of the write-or-base value, with `union`.
  - Update every caller of `State::new` (the runtime tests, `run_scenario`, `tests/common/run.rs`). The interpreter passes `Value::union_with`, and sizes the slots `ACTIVATIONS * states * 2`.
  - Make the interpreter's `Union` binary operator delegate to `Value::union_with`, so there is one union.

- [ ] **Step 4: Run the checks.** Expected: all pass. Conformance is unchanged (142 passed / 0 failed / 40 skipped).

- [ ] **Step 5: Commit:** `feat(runtime): scoped adds, united into what a set reads`.

### Task 2: The IR and the interpreter make scoped adds

**Files:**
- Modify:
  - `crates/jobo-ir/src/cfg.rs`;
  - `crates/jobo-interp/src/eval.rs` (`Act`, `Env::stmt`), `run.rs` (`Acting`).
- Test: `crates/jobo-interp/tests/layers.rs` (new), with hand-built IR.

**Interfaces:**
- Consumes: Task 1's `Reaction::add`.
- Produces:
  - `ir::Stmt::ScopedAdd(u32, Expr)`;
  - `Act::add(&mut self, var: u32, v: Value)`;
  - `Env::stmt` performs `ScopedAdd` through `act`, or else gives `Fault::NoReaction`.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-interp/tests/layers.rs`. Build the programs by hand: one state with `states: vec![Value::Set(vec![])]`, and a variant type for the layers.
  - `a_held_layer_selects_its_entry`: K0 runs `ScopedAdd(0, Set[Nav])` and waits for its release. The keymap is `if In(Nav, State(0)) { Hold(B) } else { Hold(A) }`. Rows: press K0, press/release K1 gives `kb{B}`, `kb{}`; release K0, press K1 gives `kb{A}`.
  - `two_holds_of_one_layer` (TV 8.27, as IR): two keys add `Nav`; it stays until both are released.
  - In `faults.rs`: `a_scoped_add_without_a_reaction_is_a_fault`. `call` on a function whose body has `ScopedAdd` gives `Err(Fault::NoReaction)`.

- [ ] **Step 2: Run them to see them fail.** Run `cargo test -p jobo-interp --test layers --test faults`. Expected: compile errors (no `Stmt::ScopedAdd`).

- [ ] **Step 3: Implement** the `Stmt::ScopedAdd` arm, `Act::add`, and `Acting::add`, forwarding to `Reaction::add`.

- [ ] **Step 4: Run the checks.** Expected: all pass; conformance unchanged.

- [ ] **Step 5: Commit:** `feat: scoped adds in the IR, run by the interpreter`.

### Task 3: Layer blocks, and blocks that read nothing

**Files:**
- Modify:
  - `crates/jobo-sema/src/features.rs`, `names/mod.rs`, `names/scope.rs`;
  - `types/decls.rs`, `infer/mod.rs`, `patterns.rs`, `effects.rs`, `activation.rs`;
  - `lower/mod.rs`, `lower/expr.rs`, `modules.rs`;
  - `diag/mod.rs`, `diag/render.rs`.
- Test: `crates/jobo-sema/tests/features.rs`, `infer.rs`, `patterns.rs` (or the file holding Rule 7.15's tests), `effects.rs`, and the Rule 5.14 test file.

**Interfaces:**
- Produces:
  - `Entity::Block(DeclId)`, replacing `Entity::Base`;
  - `p.decl_ty(d)` for a layer block is a callable from its parameter's type to `Option<Behavior>`;
  - `Place::Block`;
  - `Fx::pure(d, place, reads_given: bool, out)`.

- [ ] **Step 1: Write the failing tests:**
  - `features.rs`: `a_layer_block_is_not_left_out`.
  - `infer.rs`:
    - `tv_8_7_entries_coerce_to_options`: `layer nav_keys { K2 => Left; K3 => LCtrl + C; K4 => momentary(Sym); _ => None; }` is accepted.
    - `a_layer_block_gives_an_option`: `fn f(src: InputSource) -> Behavior { nav_keys(src); }`, which uses a layer block where a `Behavior` is wanted, gives `type_mismatch`.
  - Exhaustiveness: `tv_8_10_a_layer_block_that_forgets_a_key` gives `not_exhaustive`.
  - `effects.rs`:
    - `tv_8_21_a_base_block_that_reads_state`: gives `effect_not_allowed_here` with `Place::Block`.
    - `a_layer_block_that_reads_state_is_an_error`.
    - `a_block_reading_host_state_is_an_error`.
    - `the_keymap_still_reads_state_and_host`: a form-2 keymap whose expression reads both gives no error.
  - Rule 5.14: `lingering_is_checked_through_layer_blocks`. A behavior that lingers without `press(self)` is reported when it is reachable only from a layer block that the keymap calls.

- [ ] **Step 2: Run them to see them fail.** Expected:
  - `left_out` on every layer block;
  - TV 8.21 gives no error, because base blocks exempt reads today.

- [ ] **Step 3: Implement.**
  - The gate stops reporting `DeclKind::Layer`, and walks its parameter and body like `Base`.
  - Rename `Entity::Base` to `Entity::Block`, and handle `DeclKind::Layer` wherever `DeclKind::Base` is handled. The result type is `Option<Behavior>`, and each entry is a coercion site of it (Rules 7.19, 8.4).
  - `effects.rs`: blocks call `pure(d, Place::Block, false, out)`; the keymap and bindings pass `true`. With `false`, an op whose `read` is true is reported like any other effect.
  - The lowering lowers a layer block as it lowers a base block, with its entries `at` `Option<Behavior>`.

- [ ] **Step 4: Run the checks.** Expected: all pass. A conformance case that now fails because its base block reads `host` is a finding on the decision above: report it and stop.

- [ ] **Step 5: Commit:** `feat(sema): layer blocks; base and layer blocks read no state`.

### Task 4: Scoped adds in the front end

**Files:**
- Modify:
  - `crates/jobo-sema/src/features.rs`, `names/scope.rs`;
  - `infer/stmt.rs`, `effects.rs`, `lower/expr.rs`;
  - `diag/mod.rs`, `diag/render.rs`.
- Test: `crates/jobo-sema/tests/names.rs`, `infer.rs`, `effects.rs`; `crates/jobo-interp/tests/layers.rs` (from source).

**Interfaces:**
- Consumes: Task 2's `Stmt::ScopedAdd`.
- Produces: `DiagKind::NotSet { site: SetSite, found: TypeDesc }`, `SetSite::{ScopedAdd, Chain}`, code `not_set`.

- [ ] **Step 1: Write the failing tests:**
  - `names.rs`: `a_scoped_add_place_must_be_a_state`. `var s = #{A}; scoped s |= #{B};` gives `not_state`.
  - `infer.rs`:
    - `tv_8_17_a_scoped_add_to_a_non_set`: gives `not_set`.
    - `a_scoped_add_value_has_the_set_type`: `scoped layers |= #{Win}`, with `Win` of another type, gives `type_mismatch`.
  - `effects.rs`: `a_scoped_add_is_writes`. Under `involves await, reads` it gives `effect_not_listed` for `writes`.
  - `interp/tests/layers.rs`, from source:
    - `momentary_holds_a_layer`: the Examples' `momentary` and a keymap `if Nav in layers { B; } else { A; }`.
    - `tv_8_41_a_second_add_replaces_the_first`: with its `shift_layer` and rows.

- [ ] **Step 2: Run them to see them fail.** Expected: `left_out` for `ScopedAdd`.

- [ ] **Step 3: Implement.**
  - The gate stops reporting `|=`.
  - Names check the place as for `:=` (`NotState { what: StateUse::Scoped }`).
  - Inference requires the state's type to be `Set<T>`, or else `NotSet { site: ScopedAdd }`. The value is a coercion site of that type.
  - Effects record `WRITES`, and the place is not a read (`state_root`).
  - The lowering gives `Stmt::ScopedAdd(n, value)`.

- [ ] **Step 4: Run the checks.** Expected: all pass.

- [ ] **Step 5: Commit:** `feat(sema): scoped adds`.

### Task 5: Layer chains and Rule 8.10

**Files:**
- Modify:
  - `crates/jobo-sema/src/features.rs`, `names/scope.rs`;
  - `infer/expr.rs`, `infer/mod.rs` (the `layers` map in the results);
  - `effects.rs` (if the chain's head needs a case), `activation.rs`, `lower/expr.rs`;
  - `diag/mod.rs`, `diag/render.rs`.
- Test: `crates/jobo-sema/tests/infer.rs` (or a new `layers.rs`); `crates/jobo-interp/tests/layers.rs` (from source).

**Interfaces:**
- Consumes: Task 3's `Entity::Block`, and Task 4's `NotSet`.
- Produces:
  - `StateUse::Chain`;
  - `DiagKind::NotALayer { set: TypeDesc }` (`not_a_layer`), `DuplicateLayer { first: Span }` (`duplicate_layer`), `ChainOutsideKeymap` (`chain_outside_keymap`);
  - inference's `layers: HashMap<Span, u32>`.

- [ ] **Step 1: Write the failing tests:**
  - `tv_8_11_an_entry_of_another_type` gives `not_a_layer` at `Mac`.
  - `tv_8_12_a_layer_listed_twice` gives `duplicate_layer` at the second `Nav`.
  - `tv_8_13_a_chain_over_a_non_set` gives `not_set`.
  - `a_chain_head_must_be_a_state`: `chain src { … }` gives `not_state`.
  - `a_chain_over_a_set_of_bools`: `state s: Set<Bool>` gives `not_set`.
  - `a_chain_outside_a_keymap`: a chain in a `fn` body gives `chain_outside_keymap`.
  - `tv_8_19_a_tri_layer_by_hand` and `tv_8_22_a_fallback_that_reads_state` are accepted.
  - `interp/tests/layers.rs`, from source, with ch. 8's dynamic program (with `K8 => I`):
    - `tv_8_24_transparent_to_the_next_active_layer`;
    - `tv_8_25_priority_by_position`;
    - `an_entry_that_is_a_behavior_hides_the_rest` (TV 8.42).

- [ ] **Step 2: Run them to see them fail.** Expected: `left_out` for `LayerChain`.

- [ ] **Step 3: Implement.**
  - The gate stops reporting chains.
  - Names resolve the head, each entry's expression and `over`, and leave the entry names to inference.
  - A chain whose enclosing declaration is not a keymap gives `ChainOutsideKeymap`.
  - Inference:
    - The head must be a `State` entity, or else `NotState { what: Chain }`.
    - Its type must be `Set<T>`, with `T` an enumeration whose variants carry no values, or else `NotSet { site: Chain }`.
    - Each entry name is looked up in `T`. Not found gives `NotALayer`; a second entry of one variant gives `DuplicateLayer`.
    - Each `eᵢ` is a coercion site of `Option<Behavior>`, `over` of `Behavior`, and the chain has type `Behavior`.
  - `activation.rs` follows the entries and `over`, as it follows a keymap's branches.
  - The lowering expands the chain as in the Decisions.

- [ ] **Step 4: Run the checks.** Expected: all pass.

- [ ] **Step 5: Commit:** `feat: layer chains, with Rule 8.10's errors`.

### Task 6: Conformance

**Files:**
- Modify:
  - `conformance/implemented.toml`: add `"8.6"`–`"8.10"`, with a comment that `unused_layer` is not yet reported;
  - `conformance/pending.toml`;
  - `conformance/README.md`: the vectors that stay pending, and why.
- Create: case files for these vectors:
  - static: TVs 8.7, 8.10, 8.11, 8.12, 8.13, 8.17, 8.19, 8.21, 8.22;
  - dynamic: TVs 8.23–8.30, 8.34, 8.35, 8.38–8.42, 8.45, and 9.2.

  Each follows `conformance/README.md`. The dynamic cases use ch. 8's program, with `K8 => I;` and a comment saying why.

- [ ] **Step 1: Add the case files and the rules.** Then run `cargo run -q -p jobo-cli -- conformance run` and `… conformance drift`.

- [ ] **Step 2: Read the result.** Expected:
  - 0 failed and 0 drifts;
  - TV 8.8 (which `needs` 8.6) still gives its error, now on its marked line, for the type error;
  - every new case passes;
  - TV 11.27 stays skipped, since it needs Rules 3.10, 5.16 and 9.6.

  A case that fails is a finding: fix the code, not the case. Change a case only where it does not say what its vector says, and record that as a ruling.

- [ ] **Step 3: Run the checks, then commit:** `test(conformance): layer cases run; TVs 8.7, 8.10–8.13, 8.17, 8.19, 8.21–8.30, 8.34, 8.35, 8.38–8.42, 8.45, 9.2 added`.
