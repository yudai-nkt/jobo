# Milestone 4, Plan 3: Memory Bounds — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** every slice the runtime and the interpreter take is sized from bounds the compiler computes and writes into the bytecode (Rule 7.27), and the host runs every scenario and test with exactly those sizes.

**Architecture:**
- **The compiler computes the bounds.** Sema checks Rule 5.17's `become` cycles on the behavior structures and counts the longest chain of `become tap`, *C*. The IR computes three more bounds, from the lowered program: claims per activation, value-stack words and call depth.
- **The bytecode carries them.** The Info section gains four words. Everything else a run needs follows from words the bytecode already has.
- **One function sizes every slice.** `jobo_interp::Sizes::of` reads the bytecode and gives each slice's length, using formulas the runtime exports for its own slices. `jobo-scenario` allocates exactly that; the firmware (plan 6) will carve its arena the same way.
- **The bytecode's limits are reported by the commands that encode.** A program beyond `MAX_STRUCTURES`, `MAX_DEPTH` or `MAX_TYPE_NODES` fails to encode, and `jobo run`, `jobo test` (and later `jobo build`) say which limit it passed. `jobo check` lists structures up to a much larger limit of its own, so its verdict, including the `become` check, is complete for every program below that.

**Tech Stack:** Rust; `jobo-ir`, `jobo-sema`, `jobo-bytecode`, `jobo-runtime`, `jobo-interp`, `jobo-scenario`, `jobo-cli`; conformance cases.

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md), §5.3, §6.1, §6.2 (cited as "design §n"); `docs/spec/` Rules 5.13, 5.14, 5.17, 7.16, 7.27; `docs/implementation/bytecode-format.md`.

## Decisions made while planning (for the owner's review)

- **The burst (Rule 7.23, design §6.6) moves to plan 5.**
  - Only the output backlog uses it, and delivery owns the backlog.
  - #101 (found while planning) blocks it. A loop that waits only for `after(0us)` is accepted, and its step never ends, so its burst has no bound. `jobo run` hangs on it today.
  - The roadmap's rows for plans 3 and 5 are updated.
- **Storage for deferred events is *N* + 1 + *C* · (*S* + *N* + 1) slots, not design §6.2's *N* + *C*.** *N* is the deferral capacity, *C* the most `become tap` hand-overs on one chain, and *S* the input sources.
  - Why. Within one input event or timer, slots grow only when an event is deferred, and that needs fewer than *N* counted. Events let through and waiting for their replay are events that were counted before. So the slots hold at most the *N* events of the step's start, the step's own event, and the releases made up by `become tap` in the step.
  - Counting those releases:
    - A chain of hand-overs at one place in the queue makes at most *C* of them, unless a taken press breaks it (Rule 5.17 follows hand-overs through every other event).
    - A chain starts at each of the *S* activations, or at a press: one taken, or one that starts an activation. There are at most *N* + 1 presses in the step.
  - *N* + *C* counts a single chain only, so it can be too small when deferred events are replayed through several chains.
  - The runtime takes *N* as its own argument instead of half the slots. Rule 5.7 and the meaning of `full` are unchanged.
- **The analyses run on the lowered program, where every behavior, function and construction is explicit, library code included.**
  - **`become` cycles (Rule 5.17, third item) are found on behavior structures.**
    - The graph has one node per `Decl` structure. It has an edge to each structure a `become` or `become tap` of that behavior can hand over to, if the `become` is reachable from the behavior's entry block without passing a `take`.
    - A hand-over target is resolved through the structure:
      - a parameter of type `Behavior` is that position's child;
      - a construction is the structure its resolved arguments make;
      - anything else is every structure the flow analysis of plan 2a gives for that expression.
    - A cycle is an error, `become_cycle`. It is reported at each construction site that is a hand-over target on the cycle. A site in a library is reported at `main`, as for growing values.
  - **Claims per activation:**
    - each `claim` statement counts as many times as the `for` loops around it can repeat; a `while` or a loop of blocks counts once, since Rule 5.17 lets such a loop carry no claim into its next iteration;
    - a call counts its callee's claims; a call through a function value counts the most claims of any function;
    - the bound is the most of any behavior, at least 1 for an output item held as a behavior, plus 1 for the claim a `tap` holds for an instant.
    - Lowering therefore folds a `for` loop's bounds to constants, and IR validation requires them.
  - **Value-stack words and call depth** mirror what the interpreter's `eval`, `invoke`, `matches`, `pack` and `unpack` push and enter. A host run sized exactly from them faults on any underestimate it meets, so the conformance suite and the scenario tests check the mirror.
- **Two limits on structures, decided with the owner.** One limit used to serve two purposes: it is the bytecode format's, and it keeps sema's listing from running away (the list can grow as a product). They are now separate.
  - **The format's limits are reported when encoding.** `MAX_STRUCTURES = 4096`, `MAX_DEPTH` and `MAX_TYPE_NODES` stay format limits, owned by `jobo-bytecode` as `Limit`.
    - `to_bytecode` gives `Err(Limit)` for a program beyond one of them.
    - The commands that encode report it as `Fault::TooLarge(Limit)`. These are `jobo run`, `jobo test`, the conformance runner and, later, `jobo build`.
    - `jobo check` gives the language's verdict, as design §5.7 asks.
  - **Sema lists structures up to `MAX_LISTED = 1 << 16`** and keeps all of them for the `become` check. A program beyond that is an error of `jobo check`, `implementation_limit`, since without the full list the check cannot be made. The verdict is like a feature left out (Rule 7.26); `bytecode-format.md` documents both limits.
  - Not listing structures at all would need a `become` check that builds only the structures reachable by hand-over. Its starting points, the values the keymap can start, are themselves a product, so it is left out.
- **Format change:**
  - The Info section gains `claims, handovers, stack, depth`, making 11 words;
  - `VERSION = 3`.
  - Activations (*S* = keys + 2 × encoders; residents are not implemented), scoped writes, frames and layouts follow from words the bytecode already has.
- **`max_steps` stays a constant.** Only damaged bytecode reaches it (plan 2c); computing it would need the iteration count of every loop.

## Global Constraints

- **Compiler crates** (`jobo-ir`, `jobo-sema`, `jobo-interp`, `jobo-scenario`):
  - no `format!`, `write!`, print macros or `to_string` outside tests;
  - no code-generating macros;
  - generic helpers called with many closures take `&mut dyn FnMut`;
  - they build for `wasm32-unknown-unknown` (CLAUDE.md).
- **`jobo-interp`, `jobo-runtime` and `jobo-bytecode`:**
  - `#![no_std]`, no allocator;
  - `jobo-interp` and `jobo-bytecode` never panic on any input;
  - they build for `thumbv7em-none-eabihf`.
- **Conformance** goes from 263 passed, 0 failed, 19 skipped to 267 passed, 0 failed, 19 skipped: TVs 5.41–5.44 are added. No other case changes its verdict or output.
- **After every task, these pass:**
  - `cargo test --workspace`;
  - `cargo clippy --workspace --all-targets -- -D warnings`, and the wasm32 and thumbv7em clippy steps of CI;
  - `cargo run -q -p jobo-cli -- conformance drift` and `… conformance run`.
- **No `grep`, `rg` or similar:** use the LSP, `sg` or Python to search.

## Review Focus

1. **Deferred events replayed through two chains of `become tap`.** Two keys each defer under a combo-like behavior that gives up with `become tap`, with *N* = 2. The run must not overflow the deferred slots sized by the formula (Task 4, test `replays_through_two_tap_chains_fit`).
2. **Claims piled up by a `for` loop inside a function called from a behavior.** `for m in 0..8 { claim … }` in a function must count 8 (Task 3, test `claims_in_a_called_loop_multiply`), and a run that holds them all must fit exactly.
3. **A hand-over through a record or `Option` parameter.** This takes the flow analysis's fallback: it must find the cycle, and must not report one for TV 5.44's shape (Task 2, tests `a_cycle_through_a_record_field_is_found` and `a_taken_press_breaks_the_cycle`).
4. **Packing a nested behavior value as an argument.** The stack mirror must cover `pack`'s temporaries for a value whose argument holds a value with its own argument (Task 3, test `the_stack_of_a_nested_construction_suffices`).
5. **Programs at the limits.**
   - Nesting of exactly `MAX_DEPTH`, and a type of exactly `MAX_TYPE_NODES`, encode and read back;
   - one more fails to encode with that `Limit` (Task 1, test `limits_at_and_past`);
   - 17³ structures are accepted by `check` but fail to encode with `Limit::Structures`;
   - 41³ are an `implementation_limit` error of `check` (Task 1).

---

### Task 1: The bytecode's limits, and sema's own

**Files:**
- Modify: `crates/jobo-bytecode/src/format.rs` (`pub enum Limit`), `crates/jobo-bytecode/src/lib.rs`
- Modify: `crates/jobo-ir/src/bytecode.rs` (`to_bytecode` checks the limits)
- Modify: `crates/jobo-interp/src/fault.rs` (`Fault::TooLarge(Limit)`)
- Modify: `crates/jobo-scenario/src/scenario.rs`, `crates/jobo-scenario/src/call.rs`, `crates/jobo-scenario/src/test.rs` (map the encoding error), `crates/jobo-cli/src/run.rs` (its text), and every other caller of `to_bytecode`
- Modify: `crates/jobo-sema/src/structures.rs` (`MAX_LISTED`; `list` reports overflow instead of truncating), `crates/jobo-sema/src/diag/mod.rs`, `crates/jobo-sema/src/diag/render.rs`
- Modify: `docs/implementation/bytecode-format.md` (who reports each limit)
- Test: `crates/jobo-ir/tests/limits.rs` (new), `crates/jobo-sema/tests/limits.rs` (new), `crates/jobo-scenario/tests/faults.rs`

**Interfaces:**
- Produces (jobo-bytecode): `pub enum Limit { Structures, Depth, TypeNodes }`.
- Produces (jobo-ir): `pub fn to_bytecode(p: &Program) -> Result<Vec<u8>, Limit>`.
  - Depth is counted as `from_bytecode` counts it: expressions, patterns and structural constants on the way down from each root.
  - Type nodes are counted with the type written out as a tree.
  - Structures are counted as `p.structures.len()` against `MAX_STRUCTURES`.
- Produces (jobo-interp): `Fault::TooLarge(Limit)`.
- Produces (jobo-sema):
  - `MAX_LISTED: u32 = 1 << 16`;
  - `DiagKind::ImplementationLimit`, code `implementation_limit`, at `main`'s span, when the listing passes `MAX_LISTED`. `structures::check` then stops; it never truncates.

- [ ] **Step 1: Write the failing tests:**
  - `jobo-ir`, `limits_at_and_past`:
    - an expression nested exactly `MAX_DEPTH` deep encodes and reads back;
    - one more level gives `Err(Limit::Depth)`;
    - a record type of exactly `MAX_TYPE_NODES` nodes encodes, and one more gives `Err(Limit::TypeNodes)`.
  - `jobo-sema`, `many_structures_are_accepted_by_check`:
    - the program has 17 behaviors `b0`…`b16` without parameters, `fn pick(i: Int) -> Behavior` matching `i` to each, and a keymap entry `K0 => f(a: pick(…), b: pick(…), c: pick(…))`;
    - that makes 17³ + 17 + 3 structures, so `check` accepts it with all of them listed;
    - `to_bytecode` gives `Err(Limit::Structures)`.
  - `jobo-sema`, `too_many_to_list_is_an_error`: the same with 41 behaviors (41³ > `MAX_LISTED`) gives exactly one error, `implementation_limit`.
  - `jobo-scenario`, `a_program_too_large_to_encode_is_a_fault`: running the 17-behavior program gives `Fault::TooLarge(Limit::Structures)`.
- [ ] **Step 2: Run them.** Run: `cargo test -p jobo-ir --test limits; cargo test -p jobo-sema --test limits; cargo test -p jobo-scenario --test faults`. Expected: FAIL.
- [ ] **Step 3: Implement:**
  - `Limit` and the checks in `to_bytecode`;
  - `Fault::TooLarge` and its CLI text;
  - `MAX_LISTED` and the overflow report in `structures.rs`;
  - update every caller of `to_bytecode`.
- [ ] **Step 4: Run them, then the whole suite.** Expected: PASS; conformance unchanged.
- [ ] **Step 5: Commit** `feat: the bytecode's limits are reported when encoding; sema lists structures in full`.

### Task 2: `become` cycles and the longest `become tap` chain

**Files:**
- Create: `crates/jobo-sema/src/handover.rs`
- Modify: `crates/jobo-sema/src/structures.rs`: expose, after the fixed point, the structures an expression of an owner can hold, and the shape→number index.
- Modify: `crates/jobo-sema/src/lower/mod.rs` (runs the check after structures, sets `handovers`), `crates/jobo-sema/src/lib.rs`, `crates/jobo-sema/src/diag/mod.rs`, `crates/jobo-sema/src/diag/render.rs`
- Modify: `crates/jobo-ir/src/lib.rs` (`Program::handovers: u32`, default 0)
- Create: `conformance/ch05/tv-5-41.{toml,jobo}` … `tv-5-44.{toml,jobo}`; modify `conformance/pending.toml`
- Test: `crates/jobo-sema/tests/handover.rs` (new)

**Interfaces:**
- Produces:
  - `jobo_ir::Program::handovers`: the most `become tap` edges on any path of the hand-over graph;
  - `DiagKind::BecomeCycle`, code `become_cycle`, at each construction site that is a hand-over target on a cycle (sites in a library: at `main`, as `GrowingBehaviorValue`).
- Consumes: `ir::Structure`, `ir::Shape`, the `sites` spans `structures::check` already takes.

- [ ] **Step 1: Write the failing sema tests** (each a complete program with a keymap):
  - `a_cycle_without_a_wait_is_an_error`: TV 5.41's code, one `become_cycle` on each of the two `become` lines.
  - `a_cycle_through_an_argument_is_an_error`: TV 5.42's code, `become_cycle` on `again`'s line.
  - `a_cycle_through_a_release_wait_is_an_error`: TV 5.43's code, both lines.
  - `a_taken_press_breaks_the_cycle`: TV 5.44's code is accepted.
  - `a_cycle_through_a_record_field_is_found`: `behavior via(r: Pair) { become r.next; }`, where `Pair` is a record with a `Behavior` field, and `again()` becomes `via(r: Pair { next: again(), … })`. Expected: `become_cycle`.
  - `chains_of_tap_are_counted`:
    - `a` does `become tap b()`, `b` does `become tap c()`, and `c` waits: `ir.handovers == 2`;
    - with the second hand-over a plain `become`: `handovers == 1`;
    - a program without `become tap`: `handovers == 0`.
- [ ] **Step 2: Run them.** Run: `cargo test -p jobo-sema --test handover`. Expected: the four error tests and the counting test fail; `a_taken_press_breaks_the_cycle` passes already (accepted today), which is right: it guards against a false error.
- [ ] **Step 3: Implement `handover.rs`.**
  - Edges per `Decl` structure: walk the behavior's blocks from `entry`, following every successor of `Goto`, `If`, `Match` and `Wait` (every outcome and the timeout). Stop a path at a block statement `Stmt::Take`. Collect each reached `Term::Become { tap, target }`.
  - Resolve each target as the Decisions say.
  - Find cycles with an iterative depth-first search (no recursion: the graph can have 4096 nodes). Compute `handovers` as the longest path in tap edges on the acyclic graph.
- [ ] **Step 4: Add the four conformance cases:**
  - complete programs with Ch. 5's test-vector defaults, `kind = "static"`, `follows_from` from each vector;
  - `//~ error` on the lines the sema tests expect;
  - remove 5.41–5.44 from `pending.toml`.
- [ ] **Step 5: Run the sema tests, the whole suite and conformance.** Expected: PASS; conformance 267 passed, 0 failed, 19 skipped.
- [ ] **Step 6: Commit** `feat(sema): cycles of become within one reaction are errors (Rule 5.17)`.

### Task 3: Claims, stack and depth bounds of the IR

**Files:**
- Create: `crates/jobo-ir/src/bounds.rs`
- Modify: `crates/jobo-ir/src/lib.rs`, `crates/jobo-ir/src/validate.rs` (a `For` with a non-constant bound is `Problem::ForBound`)
- Modify: `crates/jobo-sema/src/lower/expr.rs` (fold `For` bounds to `Const`; they are compile-time evaluable, Rule 7.16)
- Test: `crates/jobo-ir/tests/bounds.rs` (new), `crates/jobo-ir/tests/validate.rs`, `crates/jobo-sema/tests/lower_types.rs`

**Interfaces:**
- Produces: `pub struct Bounds { pub claims: u32, pub stack: u32, pub depth: u32 }` and `pub fn bounds(p: &Program) -> Bounds`. Each is computed as the Decisions say.
  - `claims` is per activation.
  - `stack` is words, counting from an empty stack. Its entry points are every behavior's start (the keymap's call and its result's unpacking, or a successor's), its code, guards and timeouts, every binding, and every function called alone (a test's assertion).
  - `depth` counts the interpreter's `enter` calls.
- `bounds` uses `Types::words` for layouts and `Program::behavior_data` for behavior values.

- [ ] **Step 1: Write the failing tests** (hand-built IR, typed as in `jobo-ir`'s existing tests, and one lowered program):
  - `claims_count_each_claim_once`: a behavior that claims A, waits, claims B, waits: `claims == 3` (2 + 1 for a tap).
  - `claims_in_a_called_loop_multiply`: a function with `for i in 0..8 { claim … }` called from a behavior: `claims == 9`.
  - `a_loop_of_blocks_counts_once`: a CFG loop that claims and ends each iteration: `claims == 2`.
  - `a_held_item_needs_one_claim`: a program with no `claim` at all: `claims == 2`.
  - `depth_follows_calls`: `f` calls `g` inside an expression nested 3 deep, and `g`'s body is nested 2 deep. `depth` is at least the sum, and exactly the count the interpreter's `enter` makes (check it against an `Interp` run with `max_depth` equal to it, and with one less faulting `Depth`).
  - `the_stack_of_a_nested_construction_suffices`: a behavior makes `outer(x: inner(y: A))` and becomes it. The run has stack exactly `stack`; with one word less it faults `Storage`. This is a jobo-scenario test, since it runs the interpreter.
  - `for_bounds_are_constants`: a lowered `for i in 0..N` with `const N = 4` has `Const` bounds; validation rejects a hand-built `For` whose bound is a `Local`.
- [ ] **Step 2: Run them.** Expected: FAIL (no `bounds`).
- [ ] **Step 3: Implement** `bounds.rs`, the folding in lowering, and the validation problem. For the stack and depth, read `machine.rs`, `pack.rs` and `behavior.rs`, and mirror every `alloc`, `push`, `load` and `enter`. A doc comment on each mirrored function names the interpreter function it follows.
- [ ] **Step 4: Run them, then the whole suite.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(ir): bounds on claims, stack and depth`.

### Task 4: The bounds in the bytecode, and every slice sized from them

**Files:**
- Modify: `crates/jobo-bytecode/src/format.rs` (`VERSION = 3`; `Info` gains `claims`, `handovers`, `stack`, `depth`)
- Modify: `crates/jobo-ir/src/bytecode.rs` (writes `bounds(p)` and `p.handovers`; reads `handovers` back)
- Modify: `crates/jobo-runtime/src/defer.rs`, `crates/jobo-runtime/src/queue.rs`, `crates/jobo-runtime/src/lib.rs`
- Modify: `crates/jobo-interp/src/storage.rs` (`Sizes` gives every slice)
- Modify: `crates/jobo-scenario/src/buffers.rs`, `crates/jobo-scenario/src/call.rs` (no generous constants but `MAX_STEPS`)
- Modify: `crates/jobo-runtime/tests/double/mod.rs` and other runtime tests (new `Runtime::new` argument)
- Modify: `docs/implementation/bytecode-format.md` (Info, `VERSION = 3`, how each slice is sized)
- Test: `crates/jobo-runtime/tests/defer.rs`, `crates/jobo-scenario/tests/sizes.rs` (new), `crates/jobo-bytecode/tests/header.rs`, `crates/jobo-ir/tests/bytecode.rs`

**Interfaces:**
- Produces (jobo-runtime):
  - `pub fn deferred_slots(capacity: u32, handovers: u32, sources: u32) -> Option<u32>`, the formula of the Decisions (`None` on overflow);
  - `pub fn scoped_slots(activations: u32, states: u32) -> Option<u32>` (two per variable per activation, as today);
  - `Runtime::new(indicators, activations, claims, deferred, capacity: u32, state)`, where the capacity is *N* and no longer half the slots.
- Produces (jobo-interp): `Sizes { activations, claims, deferred, scoped, values, frame_words, stack, depth, types }`, each a slice length in its element, from `Sizes::of(code, layouts)`. `claims` is `activations × info.claims`, and `values` is `scoped × the widest state`.
- Consumes: `Bounds` (Task 3) and `Program::handovers` (Task 2).

- [ ] **Step 1: Write the failing tests:**
  - `info_carries_the_bounds` (jobo-ir): a lowered program's bytecode `Info` has `handovers`, `claims`, `stack` and `depth` equal to `p.handovers` and `bounds(&p)`, and `from_bytecode` gives `handovers` back.
  - `deferred_slots_follow_the_formula` (jobo-runtime): `(2, 0, 6)` gives 3; `(16, 2, 6)` gives 16 + 1 + 2 × 23 = 63; huge inputs give `None`.
  - `capacity_is_not_half_the_slots` (jobo-runtime): with 5 slots and capacity 2, the third deferral gets `full`.
  - `replays_through_two_tap_chains_fit` (jobo-scenario): *N* = 2, two keys under a behavior that defers, gives up with `become tap` into another that defers again, and is released. The run completes with `Buffers` sized from `Sizes` (no panic).
  - `buffers_are_exactly_the_sizes` (jobo-scenario): for a lowered program, every `Buffers` field's length equals its `Sizes` entry.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement** the format change, the encoder, the runtime's capacity argument and formulas, `Sizes`, and `Buffers` and `call` from `Sizes`. Remove `ACTIVATIONS`, `CLAIMS`, `STACK` and `MAX_DEPTH`.
- [ ] **Step 4: Run the whole suite and conformance.** Every scenario and test block now runs at exactly its program's sizes. Expected: PASS; conformance 267 passed, 0 failed, 19 skipped. A failure here is an underestimate: fix the bound (Task 2 or 3), never the size.
- [ ] **Step 5: Commit** `feat: storage sized from the program's bounds (Rule 7.27)`.

### Task 5: Documents

**Files:**
- Modify: `docs/superpowers/plans/2026-12-15-milestone-4-roadmap.md`: plan 3's row loses the burst, plan 5's gains it, with a pointer to #101.
- Modify: `docs/superpowers/specs/2026-12-15-milestone-4-device-design.md`: a dated note in §6.2 that the deferred storage is the formula of this plan, and why.

- [ ] **Step 1: Edit both.** Run `conformance drift`. Expected: PASS.
- [ ] **Step 2: Commit** `docs: plan 3's bounds in the roadmap and the design`.
