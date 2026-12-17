# Milestone 4, Plan 5c: Fixes from the Retrospective — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** make three of milestone 4's merged analyses match the specification, as decided with the owner in the retrospective of 2026-12-17.
1. Durations that Rule 5.17 counts as known follow Rule 7.10. A behavior's argument handed on by another behavior is known (#106).
2. Claim-loop bounds that Rule 7.16 accepts are counted. A loop that still cannot be counted is reported at the loop.
3. The boot protocol limits host keys only (Rule 4.22).

The specification also gains three clarifying notes (Rules 4.11, 4.22, 4.23).

**Architecture:**
- **One arithmetic for every evaluator.** `jobo-bytecode`'s `arith` already gives the interpreter its saturating operators (Rules 7.8, 7.9). It gains variants that also say whether they saturated, and sema's compile-time evaluator uses them in place of its own. Every operator's meaning then lives in one file.
- **A compile-time evaluator over the IR** (`jobo-ir`, new `known.rs`). It evaluates a pure expression, given what is known of the locals, with `arith` for every operator. It replaces `int_of`, `duration_of` and `known_of`, which handle `+`, `-` and `*` only. A table test checks that sema's evaluator and this one agree.
- **Uses, followed through the program** (same file). Each behavior and function gets the sets of known arguments it is used with. Each set is followed from the keymap, bindings and constants through every construction and call, so an argument handed on stays known. Both analyses read the result: the zero-timeout check (`spin.rs`) and the claim count (`bounds.rs`).
- **The claim count reports the loop.** IR `for` loops carry a site, as constructions do, and sema maps it to the loop's span.
- **Delivery** applies the boot capacity to the keyboard report only.

**Tech Stack:** Rust; `jobo-bytecode`, `jobo-ir`, `jobo-sema`, `jobo-delivery`.

**Spec:**
- `docs/spec/`: Rules 4.11, 4.22, 4.23, 5.17, 7.10, 7.16, 7.26, 7.27.
- The owner's decisions in the retrospective (2026-12-17):
  - items 1–3: choice B;
  - items 5 and 7: notes only;
  - issues #106, #110, #111, #112.

## The owner decides (Claude's calls in this plan)

1. **The IR gets its own compile-time evaluator, and the arithmetic is shared** (the owner chose this on 2026-12-17, to avoid drift).
   - Sema's evaluator works on the syntax tree, while the analyses run on the IR after lowering.
   - The alternative was to have the lowering fold every compile-time argument into a constant. That handles `size(#{A, B})` written at a use, but not a bound computed inside the behavior from its parameters (`0..n / 2`, `0..half(n)`), which Rule 7.10 also allows.
   - What drifts most easily is each operator's meaning: saturation, rounding of `/`, the sign of `%`, Duration times Int. That lives in `arith` alone (Task 2), used by sema, the IR evaluator and the interpreter.
   - What stays duplicated is walking the expressions: `if`, `match`, blocks, `for`. Task 3's table test runs the same expressions through sema's evaluator and the IR's.
   - What a user sees: nothing, unless the two disagree.
2. **A behavior or function is followed with at most 64 sets of arguments.**
   - Beyond 64, its sets are merged: an argument on which they differ becomes unknown.
   - This is what makes the follow-through end. Example: `become grow(n: n + 1)` gives `grow` a new argument on every hand-over.
   - What a user sees: such a program stays refused. A claim loop bounded by `n` is reported at the loop as `left_out`, and a zero-timeout check that needs `n` reports `zero_timeout_loop`. Today's analyses refuse it too.
3. **Errors inside a library are still reported at `main`.** The library is trusted (Rule 9.1), and today's reports do the same. Reporting at the user's construction that started the chain would mean carrying that site through every hand-over. Left for later.
4. **Rule 5.17's wording.** "Known at compile time, from constants and the arguments of the behavior's use" becomes "compile-time evaluable at that use (Rule 7.10)". The meaning is the one the owner chose in the retrospective; the wording now says it.
5. **An evaluation that runs too long counts as unknown.** The limit is 100,000 steps or 64 nested calls, as sema's evaluator gives up on a large range. Unknown means refused, as in item 2.

## Global Constraints

- **Compiler crates** (`jobo-sema`, `jobo-ir`): no `format!`, `write!`, print macros or `to_string` outside tests; no code-generating macros; generic helpers with many closures take `&mut dyn FnMut`; they build for `wasm32-unknown-unknown`.
- **`jobo-delivery`:** `#![no_std]`, no allocator, never panics.
- **Spec edits** get their own commit, before the code (owner's rule).
- **No `grep`, `rg` or `egrep`.** Use the LSP, `sg` or Python.
- **Clean room:** never read QMK, TMK, Vial, kanata or ChibiOS source.
- **Commits** end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Stage by path.

## Review Focus

1. **A construction reached by two paths with different arguments.**
   - Example: `idle_for(d: 150ms)` and `idle_for(d: 0ms)` both hand `d` on to `idle`.
   - Expected: only the zero path spins. The report is at `idle(d: d)` inside `idle_for`, the site that makes the spinning behavior.
   - Task 4 tests it.
2. **A function called from a behavior, making a behavior from its parameter.**
   - Example: `fn mk(d) -> Behavior { idle(d: d); }`.
   - Expected: the function's sets come from its calls, never from an "all unknown" entry. Otherwise every helper would spin.
   - Task 4 tests it.
3. **A cycle of hand-overs that changes an argument** (`become grow(n: n + 1)`).
   - Expected: the follow-through ends, and the program is refused at the loop.
   - Tasks 4 and 5 test it.
4. **Saturation and division during evaluation.**
   - Expected: `i32::MAX + 1` and Duration overflow saturate, as at run time (Rules 7.8, 7.9). Division follows Rule 7.8.
   - Tasks 2 and 3 test them.
5. **The boot protocol with an unlimited capacity and seven consumer controls.**
   - Expected: all seven are delivered. Host keys are still cut to six.
   - Task 6 tests it.

---

### Task 1: The specification

**Files:**
- Modify: `docs/spec/05-behavior-semantics.md` (Rule 5.17's second bullet; the chapter's decisions)
- Modify: `docs/spec/04-hardware-layer.md` (Consequences of Rules 4.11, 4.22 and 4.23; the chapter's decisions)

- [ ] **Step 1: Rule 5.17.** Replace "A duration counts as zero unless it is known at compile time, from constants and the arguments of the behavior's use" with: "A duration counts as zero unless it is compile-time evaluable at that use of the behavior (Rule 7.10), which follows an argument through the behaviors and functions that hand it on". Add a decisions entry: *Revised in the retrospective of milestone 4 (2026-12-17)*: the owner chose that a duration handed on by another behavior is known (#106).
- [ ] **Step 2: Rule 4.22's Consequences.** Add: "Consumer controls have no boot format, and a host in the boot protocol, such as a computer before its operating system starts, normally reads no consumer report at all; the boot protocol leaves their capacity as declared."
- [ ] **Step 3: Rule 4.23's Consequences.** Add: "An overflow discards everything queued, including report changes of the same timestamp committed before the one that overflowed. A tap-hold decided as a tap, whose decision lets a timer-paced loop behind it catch up far enough to overflow, can therefore lose that tap (#111)."
- [ ] **Step 4: Rule 4.11's Consequences.** Replace the noisy-key example. A key whose contacts bounce longer than the others, such as a worn switch, can be given a longer debounce duration without slowing the others down. Then add a sentence: debounce filters contact bounce, which Rule 4.12's contract describes, not electrical noise on a line (#112).
- [ ] **Step 5: Chapter 4's decisions.** Add one entry: *Revised in the retrospective of milestone 4 (2026-12-17)*: notes on Rules 4.11, 4.22 and 4.23 only. No rule's meaning changes, and no test vector changes.
- [ ] **Step 6: Commit**

```bash
git add docs/spec/04-hardware-layer.md docs/spec/05-behavior-semantics.md
git commit -m "docs(spec): retrospective notes, and Rule 5.17's known durations follow Rule 7.10"
```

### Task 2: Sema's evaluator uses the shared arithmetic

**Files:**
- Modify: `crates/jobo-bytecode/src/arith.rs`
- Modify: `crates/jobo-sema/src/eval/machine.rs` (and wherever it computes an operator)
- Test: `crates/jobo-ir/tests/arith.rs`

**Interfaces:**
- Produces, in `jobo_bytecode::arith` (re-exported as `jobo_ir::arith`): for each operator, a variant returning the result and whether it saturated:
  - `add_sat`, `sub_sat`, `mul_sat`, `div_sat`, `rem_sat` and `neg_sat`, each `-> (i32, bool)`;
  - `duration_add_sat`, `duration_sub_sat` and `duration_mul_sat`, each `-> (u64, bool)`.
- The existing `add`, `sub` and the rest return the first of the pair.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-ir/tests/arith.rs`.
  - `saturation_is_reported`:
    - `add_sat(i32::MAX, 1) == (i32::MAX, true)`;
    - `add_sat(1, 2) == (3, false)`;
    - `neg_sat(i32::MIN) == (i32::MAX, true)`;
    - `duration_sub_sat(1, 2) == (0, true)`;
    - `duration_mul_sat(DURATION_MAX, 2) == (DURATION_MAX, true)`.
  - `division_is_not_saturation`: `div_sat(7, 2) == (3, false)` and `rem_sat(-7, 2) == (-1, false)`; `div_sat(i32::MIN, -1) == (i32::MAX, true)`.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-ir --test arith`
  Expected: FAIL to compile, `add_sat` not found.
- [ ] **Step 3: Implement.**
  - Each `_sat` function holds the arithmetic, and the plain function returns its first part.
  - In sema's `Machine`, every operator calls `arith`'s `_sat` function and sets `found.saturated` from it.
  - `Machine::int` and `Machine::duration` go, unless something other than an operator still uses them. In that case, they become a call of the matching `_sat` function.
- [ ] **Step 4: Run the tests.**
  Run: `cargo test -p jobo-ir --test arith && cargo test -p jobo-sema && cargo test -p jobo-conformance`
  Expected: PASS. Every saturation warning (`constant_saturation`) the suites expect is still given.
- [ ] **Step 5: Commit** `crates/jobo-bytecode/src/arith.rs`, `crates/jobo-ir/tests/arith.rs` and the sema files, with the message "refactor: sema's evaluator computes operators with the shared arithmetic".

### Task 3: A compile-time evaluator over the IR

**Files:**
- Create: `crates/jobo-ir/src/known.rs`
- Modify: `crates/jobo-ir/src/lib.rs` (module, export)
- Test: `crates/jobo-ir/tests/known.rs`

**Interfaces:**
- Consumes: Task 2's `arith`.
- Produces:
  - `pub type Env = Vec<Option<Value>>`: what is known of each local slot;
  - `pub fn evaluate(p: &Program, e: &Expr, env: &[Option<Value>]) -> Option<Value>`, exported from `jobo_ir`;
  - `pub(crate) fn int(v: &Value) -> Option<i64>` and `pub(crate) fn micros(v: &Value) -> Option<i64>`, the integer or duration a value is.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-ir/tests/known.rs`. Build the expressions by hand, as `tests/bounds.rs` does.
  - `arithmetic_saturates`: `Int(i32::MAX) + 1` gives `Int(i32::MAX)`; `Duration(u64::MAX >> 1) + Duration(1)` gives the Duration maximum (Rule 7.9).
  - `division_follows_rule_7_8`: `7 / 2` gives 3, and `-7 % 2` gives -1 (the sign of the left operand).
  - `size_of_a_set`: `Unary(Size, Set[A, B])` gives `Int(2)`.
  - `a_call_of_a_function`: function 0 is `n / 2` over its parameter; `Call { func: 0, args: [6] }` gives 3.
  - `branches_lets_and_ranges`: `If(true, 1, 2)` gives 1. A `Block` with `Let(0, 4)` and tail `Local(0) * 2` gives 8. A `For` summing `0..4` into an assigned local gives 6.
  - `run_time_reads_are_unknown`: `State(0)`, `Host(..)`, `SelfSource` and a `Local` that is `None` in `env` each give `None`.
  - `a_long_evaluation_gives_up`: a `For` over `0..1_000_000` with a body gives `None`, and returns.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-ir --test known`
  Expected: FAIL to compile, `evaluate` not found.
- [ ] **Step 3: Implement `evaluate`.**
  - It interprets the pure expressions: `Const`, `Local`, `Call`, `CallValue` on a known `Function`, `Unary`, `Binary`, `Field`, `Record`, `Variant`, `Set`, `If`, `Match`, `Block` (with `Let`, `Assign` and `Eval`), `For`, `Coerce`, `Intent` and `Return`.
  - Everything else gives `None`, the whole evaluation stopping: `State`, `Host`, `SelfSource`, `BaseValue`, `While`, `Behavior`, and any statement that claims, taps or writes.
  - Every arithmetic operator calls `crate::arith`. Comparisons, set operators and key intents follow the interpreter's `unary` and `binary` (`crates/jobo-interp/src/machine.rs`): read them, but do not depend on that crate.
  - Fuel: 100,000 steps per call of `evaluate`, and 64 nested calls; running out gives `None`.
  - Pattern matching follows `Pattern` as the interpreter does.
- [ ] **Step 4: Run the tests.**
  Run: `cargo test -p jobo-ir --test known`
  Expected: PASS.
- [ ] **Step 5: Write the agreement test** `sema_and_the_ir_agree` in `crates/jobo-sema/tests/known.rs`.
  - For each expression in a table, compile `fn f() -> T { <e>; }` with `const X: T = f();` used in the keymap. Compare the constant the lowering emits for `X` (sema's evaluator) with `jobo_ir::evaluate` of `f`'s body (the IR's).
  - The table holds at least one case of each:
    - integer and Duration arithmetic at both saturation limits;
    - `/` and `%` with negative operands;
    - `size`, `in`, `|`, `&` and `-` on sets;
    - `if`, `match` on a variant, a `let` block, a `for` sum;
    - a call of another function;
    - a key intent sum.
  Run: `cargo test -p jobo-sema --test known`
  Expected: PASS. A difference is a bug in one of the two: fix it, and keep the case.
- [ ] **Step 6: Commit** `crates/jobo-ir/src/known.rs`, `crates/jobo-ir/src/lib.rs`, `crates/jobo-ir/tests/known.rs` and `crates/jobo-sema/tests/known.rs`, with the message "feat(ir): a compile-time evaluator over the IR (Rule 7.10)".

### Task 4: Uses followed through the program; durations handed on are known

**Files:**
- Modify: `crates/jobo-ir/src/known.rs` (`Uses`, `uses`)
- Modify: `crates/jobo-ir/src/bounds.rs`:
  - remove `constructions`, `made_with`, `int_of`, `duration_of` and `known_of`;
  - its `env`s become `Env`.
- Modify: `crates/jobo-ir/src/spin.rs` (`spinning`, `known_locals`)
- Modify: `crates/jobo-ir/src/burst.rs` (its use of `made_with`)
- Test: `crates/jobo-ir/tests/spin.rs`, `crates/jobo-sema/tests/spin.rs`

**Interfaces:**
- Consumes: Task 3's `Env`, `evaluate`, `int`, `micros`.
- Produces:

```rust
pub(crate) struct Uses {
    /// Per behavior: each distinct set of arguments it is made with.
    pub behaviors: Vec<Vec<Env>>,
    /// Per function: each distinct set of arguments it is called with.
    pub functions: Vec<Vec<Env>>,
    /// Every construction reached: its site (`None` for a value in a
    /// constant or a state's initial value), the behavior, the arguments.
    pub constructions: Vec<(Option<u32>, u32, Env)>,
}
pub(crate) fn uses(p: &Program) -> Uses;
/// The locals known in `body`, given `params`: each parameter as given,
/// and each other local whose every write is one value known from the
/// others (today's `known_locals`, generalized to `Env`).
pub(crate) fn known_locals_of(...) -> Env;
```

- [ ] **Step 1: Write the failing tests.**
  - `crates/jobo-ir/tests/spin.rs`:
    - `a_duration_handed_on_is_known`: behavior 1 has parameter `d` and `become`s behavior 0 with `d`; the keymap makes behavior 1 with 1000 µs. Expected: `spinning` is `[]`.
    - `each_use_is_followed_on_its_own`: the keymap makes behavior 1 at sites 0 and 1, with 1000 µs and with 0. Expected: `[Spin::Site(s)]`, where `s` is the site of the construction inside behavior 1.
    - `a_function_is_followed_from_its_calls`: function 1 makes behavior 0 from its parameter; the keymap calls it with 1000 µs. Expected: `[]`.
    - `a_growing_argument_ends_unknown`: behavior 0, with parameter `n`, makes itself with `n + 1` and waits for `after(Local(n) as duration)`. Expected: `spinning` returns, with behavior 0 reported.
  - `crates/jobo-sema/tests/spin.rs`: rename `a_duration_passed_through_a_library_counts_as_zero` to `a_duration_handed_on_is_known`, expecting `found(&src) == []`. Add `a_zero_handed_on_is_reported_where_it_is_made`: the same source with `idle_for(d: 0ms)` gives `zero_timeout_loop` at the line of `become idle(d: d)`.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-ir --test spin && cargo test -p jobo-sema --test spin`
  Expected: the new tests FAIL; the handed-on duration still spins.
- [ ] **Step 3: Implement `uses`.**
  - **A worklist of contexts:** `(Behavior(id), Env)` and `(Function(f), Env)`, each processed once.
  - **Roots:**
    - each function that no function or behavior calls (the keymap and the bindings), with every parameter unknown;
    - each behavior value in a constant or a state's initial value, with its arguments as values.
  - **Processing a context:**
    - compute its locals with `known_locals_of`;
    - every `Behavior { id, args, site }` in it adds `(Some(site), id, args evaluated)` to `constructions`, and a context for `id`;
    - every `Call { func, args }` adds a context for `func`.
  - **The 64 cap:** when a behavior or function would get a 65th distinct set, its sets are replaced by their merge (an argument kept where all agree, else `None`). From then on, each new set is merged into that one.
  - **Consumers:**
    - `spinning` reports each construction whose behavior spins with its arguments;
    - `claims` and `burst` read `behaviors` and `functions` where they read `made_with`.
- [ ] **Step 4: Run the tests, then the workspace.**
  Run: `cargo test -p jobo-ir && cargo test -p jobo-sema && cargo test --workspace`
  Expected: PASS. The 6-key and 36-key burst figures (348, 888) do not change.
- [ ] **Step 5: Commit** the files above, with the message "fix(ir): arguments handed on stay known (Rules 5.17, 7.10, #106)".

### Task 5: Claim loops counted with the evaluator, reported at the loop

**Files:**
- Modify: `crates/jobo-ir/src/expr.rs`: `ExprKind::For` gains `site: u32`, numbering the program's `for` loops.
- Modify: `crates/jobo-ir/src/bounds.rs`: `ForBound` becomes `ForBound { site: u32 }`, and `claims_of` uses `evaluate`.
- Modify: `crates/jobo-ir/src/{bytecode.rs, validate.rs, spin.rs}`: the new field. The bytecode format does not change.
- Modify: `crates/jobo-sema/src/lower/{mod.rs, expr.rs}`: a `loops` table, like `sites`.
- Modify: `crates/jobo-sema/src/features.rs`, `crates/jobo-sema/src/diag/render.rs`: `Feature::ClaimLoopBound`, with the phrase "a claim loop whose bound this implementation cannot count (Rule 7.27)".
- Test: `crates/jobo-sema/tests/limits.rs`, `crates/jobo-ir/tests/bounds.rs`

**Interfaces:**
- Consumes: Task 4's `Uses`; Task 3's `evaluate`.
- Produces: `pub struct ForBound { pub site: u32 }`.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-sema/tests/limits.rs`, using `claim_loop(arg)` and variants of it.
  - Rename `a_claim_loop_the_count_cannot_size_is_left_out` to `a_claim_loop_sized_by_size_is_counted`: with `size(#{A, B})`, the program is accepted and `claims` is 3.
  - `a_claim_loop_sized_through_a_function_is_counted`: `fn half(n: Int) -> Int { n / 2; }`, the loop `0..half(n)` and the argument 6. Expected: `claims` is 4.
  - `a_claim_loop_handed_on_is_counted`: `behavior via(n: Int) { become burst(n: n); }`, with `K0 => via(n: 3)`. Expected: `claims` is 4.
  - `a_growing_bound_is_reported_at_the_loop`: `burst` also `become burst(n: n + 1)` on `press(other)`. Expected: `["left_out"]` at the line of `for i in 0..n`.
  - In `crates/jobo-ir/tests/bounds.rs`, update `a_bound_the_analysis_cannot_see_is_refused` to expect `Err(ForBound { site: 0 })`.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-sema --test limits && cargo test -p jobo-ir --test bounds`
  Expected: FAIL; today the bound is not counted and the error is at `main`.
- [ ] **Step 3: Implement.**
  - The lowering numbers each `for` as it numbers constructions, and records `(Option<UnitId>, Span)`.
  - `lower/mod.rs` reports `ForBound { site }` at the loop's span: `left_out`, `ClaimLoopBound`. A loop in a library is reported at `main`, as `spin::check` does.
- [ ] **Step 4: Run the tests, then the workspace and clippy.**
  Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
  Expected: PASS, no warnings.
- [ ] **Step 5: Commit** with the message "fix: claim loops are counted as Rule 7.10 evaluates, and reported at the loop".

### Task 6: The boot protocol limits host keys only

**Files:**
- Modify: `crates/jobo-delivery/src/delivery.rs`:
  - `capacity()` becomes `keyboard_capacity()`;
  - the consumer report uses `settings.capacity`;
  - `BOOT_CAPACITY`'s doc names host keys only.
- Test: `crates/jobo-delivery/tests/capacity.rs`; any test in `crates/jobo-delivery/tests/host.rs` that expects the boot limit on consumer controls.

- [ ] **Step 1: Write the failing test** `the_boot_protocol_leaves_consumer_controls_as_declared`.
  - Setup: `settings(None)`, connected; `protocol(t, Boot)`; then commit seven host keys and seven consumer controls, and `settle`.
  - Expected: `drain` gives a keyboard report of the first six keys, and a consumer report of all seven controls.
- [ ] **Step 2: Run it to verify it fails.**
  Run: `cargo test -p jobo-delivery --test capacity`
  Expected: FAIL, consumer report cut to six.
- [ ] **Step 3: Implement.** Update any existing test that asserted the old limit, saying why in the commit body.
- [ ] **Step 4: Run.**
  Run: `cargo test -p jobo-delivery && cargo test -p jobo-scenario --test delivery && cargo build -p jobo-delivery --target thumbv7em-none-eabihf`
  Expected: PASS.
- [ ] **Step 5: Commit** with the message "fix(delivery): the boot protocol limits host keys only (Rule 4.22)".
