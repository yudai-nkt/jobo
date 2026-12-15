# Refactoring before the device work — design

## Intent

Milestone 3 stops after its plans 1 and 2 (PRs #76, #79), and the device work comes next: the owner assembles the MVP device on 2026-12-28. Nothing hurts today. But this is a natural break, and the owner chose to spend it on the codebase's health before building the device back end on it.

The device work is estimated at 9–10 days, which leaves about three days before it must start. This refactoring uses them.

## Goals

- The compiler design document describes the compiler as it is: the device work's design will be written into it.
- The longest functions and files of `jobo-sema` are split where they have clear stages.
- Adding a diagnostic touches fewer places, before plan 3a adds the warnings.
- Test programs share their preludes instead of repeating them.
- The deferred minors worth fixing are fixed.

## Non-goals

- **No change to what programs mean.** Conformance stays at 261 passed, 0 failed, 19 skipped, and every existing test passes unchanged, except where an item below fixes a diagnostic.
- **No specification change.** The open questions (#59–#64, #68, #78, #31, #43, #57) stay open. #37, #59 and #61 go to the device work.
- **No preparation for the device's execution.** A `no_std` interpreter, or code generation, waits for the device work's design, so that it is not done twice.
- **No change to the conformance case format** (#77).

## Anti-goals

- Missing 2026-12-28. The work is timeboxed: it ends on 2026-12-18 whatever is left. The items are ordered so that what is left is the least useful.

## Constraints

- The compiler crates' rules (CLAUDE.md): no `format!`, `write!`, print macros or `to_string` outside tests; no code-generating macros, so the diagnostics cannot be consolidated with `macro_rules!`; wasm32-friendly.
- `jobo-runtime` stays `no_std` without alloc.
- Each item is its own commit, so that a review can take or drop one.

## Approaches

Three were considered (2026-12-15):

1. **A short cleanup (about a day).** Only the design document and `lower_with`; the rest as an issue for after the MVP. It keeps about two days in reserve.
2. **A broad cleanup (two to three days).** Everything below. It uses most of the reserve before 2026-12-28.
3. **No cleanup period.** The design document in the device work's first PR, `lower_with` in its memory-bounds plan, the rest after the MVP. It keeps the whole reserve.

The owner chose **2**.

## The items, in order

The order is what to keep if time runs short: the first items help the device work, the last ones only the code's health.

1. **The compiler design document** (`docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`) describes the compiler of today.
   - Milestones 1–3 as done.
   - Test blocks, `jobo test`, and the scenario driver's two modes after `reset`.
   - Library units and mirrors.
   - Where each check lives.

   Sections that are history stay history, marked as such.
2. **`lower::lower_with` (336 lines) is split by stage**:
   - numbering the entry module's callables and states;
   - reaching library callables and their anonymous functions;
   - lowering callables;
   - lowering bindings.

   Behavior is unchanged; the IR is byte-for-byte the same on the conformance programs.
3. **`eval.rs` (1,880 lines) becomes a module directory**, split along its existing types:
   - the module contexts and their translation (`Context`, `translate`);
   - the evaluating machine (`Machine`);
   - the run-time dependence check (`dep`);
   - the pass that drives them (`Pass`, `check`).
4. **Adding a diagnostic touches one place less.** `Code` (the enum of codes) and `DiagKind::code` are one mapping today, written twice. This item makes `Code` derived from `DiagKind` by one function, keeping the tag that `eval`'s `reported` set needs, if it still needs one.
5. **Shared test preludes.** The 17 test files that write their own board and hardware get one helper per crate, in its `tests/common`, with the keys and parts as parameters.
6. **The hidden declarations of test blocks** are marked in a table that the rewrite builds, not recognized by their `test#` name prefix.
7. **Deferred minors fixed**:
   - an entry type named like a library type gives "expected Verdict, found Verdict": the message names the library type's module (#71);
   - `type_number`'s reliance on a module's own types coming before its mirrors is asserted (#71);
   - `jobo test` prints an accepted module's warnings (#76);
   - `check.rs`'s "TV 11.1" doc comment moves back to `check_examples` (#76);
   - `shadowing_import` is not reported on top of `left_out`, nor twice for a name listed twice (#79);
   - tests: a modifier, a consumer control and a host LED name imported by name (#79); `kb{B}` exactly in `a_reset_by_a_timer_comes_before_a_later_batch`, and a test that fails without `Interp::restart` (#75); a `match` on a library result at compile time (#72).

   The other deferred minors stay. They cannot happen today, or they depend on a decision (what counts as trusted in a library, #72).

## Left to the builder

- Module and function names in the splits.
- The helper's signature for test preludes.
- Whether item 4 keeps a separate `Code` type at all.
- How the IR's sameness is checked in item 2, for example by comparing `Debug` output before and after on every conformance program.
