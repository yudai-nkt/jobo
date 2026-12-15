# Refactoring before the device work — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the six items of the design, in its order, by 2026-12-18. What programs mean does not change.

**Architecture:**
- Items 2, 3, 4 and 5 move code without changing behavior. Their guard is the whole test suite, plus, for the lowering, the IR of every conformance program compared before and after.
- Item 6 fixes the deferred minors, each by a test that fails first.

**Tech Stack:** Rust (`jobo-sema`, `jobo-interp`, `jobo-cli`); docs.

**Spec:** `docs/superpowers/specs/2026-12-15-refactoring-before-device-design.md` (approved 2026-12-15). The language specification is not changed.

## Global Constraints

- The compiler crates do not format: no `format!`, `write!`, print macros or `to_string` outside tests. No code-generating macros (CLAUDE.md), so no `macro_rules!` for the diagnostics. They stay wasm32-friendly.
- `jobo-runtime` is `no_std` without alloc; untouched.
- Conformance stays at 261 passed, 0 failed, 19 skipped; drift 0. Every existing test passes; a test changes only where an item says so.
- One commit per item (Task), so a review can take or drop each.
- Timebox: the work ends on 2026-12-18. Tasks are in the design's order, so what is left is the least useful.

## Decisions made while planning (for the owner's review)

- **One mapping of diagnostic codes is dropped** (owner, 2026-12-15): the design's former item 4 waits until adding diagnostics becomes a real burden.
- **The IR is compared through `Debug`.**
  - A temporary, uncommitted test writes `{:?}` of `Analysis::ir` and `Analysis::tests` for every `conformance/**/*.jobo` to a file named by an environment variable. It runs before and after Task 2, and the two files must be equal.
  - It lives in the workspace's scratch directory, not in the repository.
  - Cost: none; `Debug` shows every field of the IR.
- **Item 4's helper** goes in each crate's existing `tests/common/mod.rs`: `jobo-sema`, and `jobo-interp`, which already has one with `program(keymap, rest)`.
  - It is a function from the keys (names), encoders and indicators to the program text before the keymap: board, hardware, and `main`.
  - Test files whose prelude differs in a way that matters keep their own, with a comment saying why. Examples: a board with an on-board part, a matrix, a layout.
  - `jobo-cli/tests/cli.rs` keeps its literal programs: they are inputs to a process.

## Review Focus

1. Task 2: the IR of every conformance program is the same before and after, `Analysis::tests` included.
2. Task 5: a user's declaration named like a hidden one cannot exist (the lexer cannot produce `#`). After the table replaces the prefix, no pass treats a user's declaration as hidden.

---

### Task 1: The compiler design document describes the compiler of today

**Files:** Modify `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`.

- [ ] **Step 1:** Read the document whole, then the code it describes: crates, pipeline, runtime, conformance. List each statement that is no longer true.
- [ ] **Step 2:** Update it.
  - Milestone 1's non-goals become history, with milestones 2 and 3 done (PRs #53–#80).
  - The pipeline gains library units and mirrors (plan 3d), test blocks as hidden declarations, and `Analysis::tests`.
  - The interpreter's scenario driver has two modes after `reset` (PR #75, plan 1).
  - The CLI has `jobo test`.
  - The conformance section notes test-block cases and #77.
  - Decisions stay; superseded ones are marked "superseded by …", not deleted.
- [ ] **Step 3: Commit**: `docs: the compiler design describes milestones 1–3 as built`.

### Task 2: `lower_with` split by stage

**Files:** Modify `crates/jobo-sema/src/lower/mod.rs`; a new `lower/index.rs` (or similar) if a stage moves out.

- [ ] **Step 1:** Write the temporary IR dump test (see Decisions) and run it on the current code into `before.txt`.
- [ ] **Step 2:** Split `lower_with` into functions, one per stage:
  - the entry module's numbering (callables, states, anonymous functions);
  - library reach (reached callables, library anonymous functions, `anon_users` and `anon_sites`);
  - lowering callables, with the failure propagation;
  - the keymap and the bindings.

  `lower_with` becomes their sequence. State that several stages need goes into one struct, rather than long argument lists.
- [ ] **Step 3:** Run the dump into `after.txt`.

  Expected: identical to `before.txt`. Then run `cargo test --workspace`. Expected: all pass.
- [ ] **Step 4: Commit**: `refactor(sema): lower_with split by stage`.

### Task 3: `eval.rs` becomes a module directory

**Files:** Move `crates/jobo-sema/src/eval.rs` to `crates/jobo-sema/src/eval/{mod.rs, context.rs, machine.rs, dep.rs}`. Names are the builder's.

- [ ] **Step 1:** Move code along the existing types:
  - `Context`, `translate` and the module boundary go to `context.rs`;
  - `Machine` and its evaluation of expressions and calls go to `machine.rs`;
  - `dep` (run-time dependence) goes to `dep.rs`;
  - `Pass`, `check` and the public items stay in `mod.rs`.

  No function changes its body beyond `use` lines and visibility (`pub(super)`).
- [ ] **Step 2:** Run `cargo test --workspace` and `cargo clippy --workspace --all-targets`.

  Expected: all pass, and no file in `eval/` is over about 700 lines.
- [ ] **Step 3: Commit**: `refactor(sema): eval split into context, machine and dependence`.

### Task 4: Shared test preludes

**Files:**
- Modify `crates/jobo-sema/tests/common/mod.rs` and `crates/jobo-interp/tests/common/mod.rs`.
- Modify the test files of the design's list that use a plain prelude: `jobo-sema/tests/{activation, coerce, effects, eval, features, functions, infer, library, loader, names, patterns, review, tap_hold, test_blocks}.rs` and `jobo-interp/tests/{library, tap_hold}.rs`.

- [ ] **Step 1:** Add the helper (see Decisions). Move each file's plain prelude to it, file by file, running that file's tests after each.
- [ ] **Step 2:** Run `cargo test --workspace`. Expected: all pass, with the same number of tests as before (`test result` totals compared).
- [ ] **Step 3: Commit**: `test: shared program preludes`.

### Task 5: Hidden declarations marked in a table

**Files:**
- Modify `crates/jobo-sema/src/test_blocks.rs` (`rewrite` returns the items it added; `hidden(d)` goes).
- Modify `program.rs` (`Program` holds the table; `Program::hidden(i)`).
- Modify `lib.rs` (`Checked::view` takes it).
- Modify the callers in `effects.rs`, `eval/`, `lower/mod.rs` and `lower/reach.rs`.

- [ ] **Step 1:**
  - `TestBlocks` gains `hidden: Vec<(u32, Hidden)>` (or a map by item index), filled by `rewrite`.
  - Each pass asks `p.hidden(i)`.
  - Views of imported units get an empty table.
- [ ] **Step 2:** Run `cargo test --workspace` and the IR dump of Task 2. Expected: all pass, and the dump is unchanged.
- [ ] **Step 3: Commit**: `refactor(sema): hidden declarations by table, not by name`.

### Task 6: Deferred minors

**Files:**
- Modify `crates/jobo-sema/src/diag/{mod.rs,render.rs}` and `types` (`TypeDesc::Imported`).
- Modify `lower/expr.rs` (`type_number`) and `names/mod.rs` (`import`).
- Modify `crates/jobo-cli/src/{test.rs,check.rs}`.
- Tests in `jobo-sema/tests/{library,names}.rs`, `jobo-interp/tests/scenario.rs` and `jobo-cli/tests/cli.rs`.

Each bullet is one RED → GREEN pair:

- [ ] **Imported type named like an entry type** (#71).
  - Test: an entry `type Verdict = A | B;` and a mismatch against the library's `Verdict`. The message names the library type with its module, for example "expected `Verdict`, found `std.m.Verdict`".
  - Fix: `TypeDesc::Imported` carries the module path.
- [ ] **`type_number`'s order** (#71).
  - A `debug_assert!` that a module's own types come before its mirrors, where `type_base` is built.
  - Test: none beyond the suite, since the order always holds. Say so in the commit.
- [ ] **`jobo test` prints warnings** (#76).
  - Test in `cli.rs`: a module with a passing test and a `constant_saturation` warning. `jobo test` prints the warning on stderr and exits 0.
- [ ] **The "TV 11.1" doc comment** moves to `check_examples` (#76). No test.
- [ ] **`shadowing_import` not doubled** (#79).
  - Test: `import std.us.{Comma, Comma};` gives one diagnostic at the first `Comma`.
  - Fix: a name already reported in this import list is not reported again.
  - The `left_out` case cannot be produced today (no left-out standard-library declaration is named like a built-in). Skip the shadowing check when the entity is `Error`, without a test, and say so.
- [ ] **Built-in tables in imports** (#79).
  - Test: `import std.m.{LShift}`, `{Mute}` and `{Num}` of library constants so named give `shadowing_import`.
- [ ] **Exact `kb{B}`** in `a_reset_by_a_timer_comes_before_a_later_batch` (#75), and **`interp_restart_matters`** (#75).
  - The second test makes the old run's frame matter: a behavior waiting in the old run whose activation id the new run reuses.
  - It fails if `Interp::restart` is removed. Check that by removing it locally; do not commit the removal.
- [ ] **A `match` on a library result at compile time** (#72).
  - Test in `library.rs`: `const R = match first_decided(Undecided, Held) { Held => 1; _ => 0; };` used as a divisor is accepted.
- [ ] **Step: run every check**:
  - `cargo fmt --check`;
  - clippy (native, wasm32, thumb);
  - `cargo test --workspace`;
  - conformance (Expected: 261/0/19) and drift (Expected: 0).
- [ ] **Commit**: `fix: deferred minors of milestones 2 and 3`.
