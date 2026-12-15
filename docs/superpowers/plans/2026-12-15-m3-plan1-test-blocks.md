# Milestone 3, plan 1: test blocks — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** test blocks are checked and run (Rule 6.12): assertions in any module the command is given, scenarios in the entry module. `jobo test` runs them, and the conformance runner runs the test-block cases.

**Architecture:**
- **Hidden declarations** (the owner's choice). Before naming, sema rewrites each test block of the checked module into ordinary declarations that no name in the source can refer to:
  - each `assert e` becomes a function without parameters that returns `Bool`, with body `e`;
  - a keymap written in place becomes a keymap declaration.

  Naming, typing, exhaustiveness and the effects check then treat them as they treat any declaration. A side table records which declarations are hidden and what they stand for.
- **Tests are not firmware.** The program's IR (`Analysis::ir`) leaves the hidden declarations out. A second lowering, with them, gives `Analysis::tests`: an IR program with the tests' functions and keymaps, its symbols, and one `ir::Test` per block.
- **Running.** An assertion is a call of its function by the interpreter: at run time, not compile time (TVs 7.10, 7.44). A scenario runs on the test program with its keymap and deferral capacity in place of `main`'s, and stops at the end of the run (Rule 6.12). `jobo run` keeps going after `reset` (PR #75).

**Tech Stack:** Rust (`jobo-syntax` unchanged; `jobo-sema`, `jobo-ir`, `jobo-interp`, `jobo-cli`, `jobo-conformance`); conformance cases.

**Spec:** `docs/spec/`.
- Rule 6.12: test blocks; assertions; scenarios; the run; the three static errors of a scenario.
- Rule 6.5: assertions are pure.
- Rule 10.15: in an entry module, a scenario states no keyset (an error otherwise); a keymap by name is a keymap declaration with no further parameters.
- Rule 11.21: the grammar; a test name is unique in its module.
- Rule 3.4: presses and releases of one input source alternate, starting with a press.
- Rule 4.14: the order of events with one timestamp.
- TVs 6.36–6.42, 7.7, 7.10, 7.11, 7.15, 7.44, 7.48.

## Decisions made while planning (for the owner's review)

- **Hidden declarations** (owner's choice, 2026-12-15), as above.
  - Their names are texts the lexer cannot produce, `test#<block index>#<n>` for assertions and `test#<block index>#keymap`. So they never clash with a user's name and cannot be referred to.
  - They are appended after the module's items, so the indices of the user's items do not change.
  - No diagnostic names them. A diagnostic inside one is at a span of the user's text: the assertion's expression, or the keymap's entries.
- **An assertion is checked as `Place::Assertion`**, a new place of Rule 6.5 that allows nothing.
  - Without it, the hidden function would get an inferred effect list, as any unexported function does. Then `assert !caps_on()` would be accepted, against TV 6.42.
  - The diagnostic is the existing `effect_not_allowed_here`, with the place "an assertion".
- **Assertions in any checked module; scenarios only with `main`** (owner's choice, 2026-12-15).
  - A module without `main` is not an entry module. Rule 10.15 lets its test blocks hold assertions with nothing more.
  - Its scenarios need a keyset declaration (Rule 10.6) and a program assembled for the scenario. Both are later items, so a scenario block in a module without `main` stays `left_out`. The rewrite keeps it as a test item, so the gate reports it and naming never sees its key names.
  - Such a module's program keyset is opaque (Rule 10.8), so its assertions cannot name keys. That is the specification, not a limit of this plan.
  - The test lowering works without `main`: it numbers the module's functions and what they reach. `Program::keymap` is then unused, since there is no scenario to run.
  - Test blocks of an imported module are not run, and stay `left_out` as now. The standard library has none.
  - The conformance cases of assertion-only vectors are modules without `main`, as the README's rule for cases asks: nothing in them needs a program.
- **A block is assertions or a scenario.** A block with both is an error, `mixed_test`, since Rule 6.12 says "either assertions or a scenario". A block with neither is a scenario with no lines: it runs to the end of timestamp 0 (TV 6.38).
- **New errors:**
  - `mixed_test`;
  - `keyset_in_entry_test` (Rule 10.15);
  - `not_a_keymap`: a keymap by name that is not a keymap declaration, or has parameters;
  - `same_time_order` (Rule 4.14);
  - `input_alternation` (Rule 3.4).

  A second test of one name is the existing `duplicate_name`.
- **The line checks are shared.**
  - `same_time_order` and `input_alternation` are checked where scenario lines are resolved. That code serves test blocks and also `jobo run` and the conformance runner.
  - This closes PR #75's deferred minor: a double press given to `jobo run` is now an error.
  - If an existing conformance case breaks Rule 4.14's order, the case is wrong and is fixed (ledgered).
- **When the lines are checked.** A test block's lines are resolved against the test program's symbols, so they are checked in the second lowering. That lowering runs when the module has no other error, as the first one does. A line error then makes the module not accepted, and `Analysis::ir` and `Analysis::tests` are both `None`.
- **IR.** `jobo_ir::test`:
  - `Tests { program: Program, symbols: Symbols, tests: Vec<Test> }`;
  - `Test { name: String, kind: TestKind }`;
  - `TestKind::Assertions(Vec<Assertion>)` with `Assertion { function: u32, at: u32 }`, where `at` is the byte offset of `assert` for messages;
  - `TestKind::Scenario { keymap: u32, deferral_capacity: u32, scenario: Scenario }`.
  - Strings are fine here: tests never go to a device.
- **The interpreter.**
  - `jobo_interp::run_test(tests: &Tests, t: &Test) -> Result<TestResult, Fault>`, with `TestResult::{Passed, AssertionFailed(usize), Mismatch(Mismatch)}`.
  - Scenarios use a new `run_with(program, s, AfterReset)`, where `AfterReset::{NewRun, Stop}`. `run_scenario(program, s)` stays as `run_with(…, NewRun)`.
  - A scenario's keymap and deferral capacity are set on a copy of the test program.
- **`jobo test <file> [--std DIR]`**:
  - prints `test <name> ... ok`, or `... FAILED` with the reason: the failing assertion's line, or the mismatch as `jobo run` prints it;
  - then prints `N passed, M failed`;
  - exits 0 when every test passes, and 1 for a failure or a rejected program.
- **The conformance runner.**
  - `Checker::run_test_block(program) -> TestBlockOutcome`, with `Passed`, `Failed(String)`, `Rejected(Vec<String>)`, `NoTests` and `Unsupported`.
  - A test-block case's program has exactly one test block, whose result is compared with `[test_block] passes`.
- **`implemented.toml` gains Rule 6.12.**
- **No specification change.**

## Global Constraints

- Compiler crates (`jobo-sema`, `jobo-ir`, `jobo-interp`) do not format: no `format!`, `write!`, print macros or `to_string` outside tests. They are wasm32-friendly: no threads, files or clocks.
- `jobo-runtime` is `no_std` without alloc. This plan does not change it.
- Conformance cases outside ch. 9 use no std names.
- Diagnostics are data: a span and a typed `DiagKind`, rendered with `push_str`.

## Review Focus

1. A library function called only from an assertion must not reach the firmware IR. A module without `main` gives no firmware IR at all, only tests. The firmware lowering must not take hidden declarations as roots.
2. An assertion that calls an unexported function with an inferred `reads` is an error (TV 6.42's shape without a written list).
3. A scenario whose run ends at `reset` or `bootloader` processes no later input. A test expecting an output after it fails.
4. No hidden declaration's name appears in a diagnostic, for example for `assert 1;` or an in-place keymap missing a key.
5. Lines at one timestamp in Rule 4.14's order, with a host event, an encoder step, a release and a press, are accepted. Every existing conformance case and `jobo run` test still passes.

---

### Task 1: Hidden declarations and the checks of a test block

**Files:**
- Create: `crates/jobo-sema/src/test_blocks.rs`
- Modify:
  - `crates/jobo-sema/src/lib.rs` (`analyze`: rewrite before `units::load`; the table into `Checked`/`Program`)
  - `program.rs` (`Program::hidden`)
  - `features.rs` (gate)
  - `effects.rs` (`Place::Assertion`)
  - `diag/{mod.rs,render.rs}` (the new kinds, and `Place::Assertion`)
- Test: `crates/jobo-sema/tests/test_blocks.rs`

**Interfaces:**
- Produces:
  - `test_blocks::rewrite(module: ast::Module) -> (ast::Module, TestBlocks)`.
  - `TestBlocks { blocks: Vec<Block> }` and `Block { name: Name, span: Span, assertions: Vec<u32>, keymap: Option<KeymapRef>, deferral_capacity: Option<u64>, lines: Vec<TestItem> }`. Here `assertions` and `KeymapRef::Hidden(u32)` hold item indices, and `KeymapRef::Named(Expr)` is a keymap given by name.
  - `Program::hidden(item: usize) -> Option<Hidden>`, with `Hidden::{Assertion, Keymap}`.
  - In a module without `main`, `rewrite` rewrites assertion blocks and keeps scenario blocks as test items, which the gate reports `left_out`.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-sema/tests/test_blocks.rs`, on a complete program with keys `K0`, `K1` (copy the helper style of `tests/library.rs`). Each asserts the diagnostics' codes and, where named, the span's text:
  - `assertions_are_accepted`: TV 7.10's and TV 7.48's code, with no diagnostic and no warning.
  - `an_assertion_is_a_bool`: `test t { assert 1; }` gives `type_mismatch` at `1`. No message contains `test#`.
  - `an_assertion_is_pure`: TV 6.42 gives `effect_not_allowed_here` at `caps_on()`. The same holds with `fn caps_on() -> Bool { caps; }`, whose list is inferred.
  - `a_scenario_keymap_covers_every_key`: `test t { keymap { K0 => A; }; }` with keys `K0`, `K1` gives `not_exhaustive`. With `_ => B;` added, it is accepted.
  - `a_keymap_by_name`: `keymap other { _ => A; }` with `test t { keymap other; }` is accepted. `keymap K0;` gives `not_a_keymap`.
  - `mixed_and_duplicate_tests`: a block with `assert true;` and `0ms press K0;` gives `mixed_test`. Two `test t { assert true; }` give `duplicate_name` at the second `t`.
  - `a_keyset_in_the_entry_module`: `test t { keyset Ortho; }` gives `keyset_in_entry_test`.
  - `assertions_without_main`: a module without `main` with TV 7.11's code has no diagnostic. TV 6.42's code there gives `effect_not_allowed_here`.
  - `a_scenario_without_main_is_left_out`: a module without `main` with `test t { 0ms press K0; }` gives exactly one diagnostic, `left_out`, and no `unknown_name`.
- [ ] **Step 2: Run them and see them fail**

  Run: `cargo test -p jobo-sema --test test_blocks`
  Expected: every test fails with `left_out` (test blocks are left out today), except `a_scenario_without_main_is_left_out`, which passes.
- [ ] **Step 3: Implement**
  - `rewrite`: build the hidden declarations as `ast::Decl`s with the user's spans. An assertion becomes `DeclKind::Fn` with no parameters, `ret` the type `Bool`, no effect list, and a body of the one expression statement. An in-place keymap becomes `DeclKind::Keymap` with the `MatchBody`.
  - Check names: duplicate tests, a mixed block, a keyset, and a named keymap (after naming, through `Program::entity`). These checks go in `test_blocks::check(p, &blocks, out)`, called in `analyze` after `activation::check`.
  - In `effects::check`, a hidden assertion is `fx.pure(d, Place::Assertion, false, out)` in place of a callable.
- [ ] **Step 4: Run them and see them pass**

  Run: `cargo test -p jobo-sema`
  Expected: all pass.
- [ ] **Step 5: Commit**: `feat(sema): test blocks become hidden declarations (Rule 6.12)`.

### Task 2: The IR of tests, and the shared line checks

**Files:**
- Create: `crates/jobo-ir/src/test.rs`
- Modify:
  - `crates/jobo-ir/src/lib.rs`
  - `crates/jobo-sema/src/lower/{mod.rs,reach.rs}` (`with_tests`)
  - `crates/jobo-sema/src/scenario.rs` (a resolver over `&[TestItem]`, shared, with the two new checks)
  - `crates/jobo-sema/src/lib.rs` (`Analysis::tests`)
  - `diag`
- Test: `crates/jobo-sema/tests/test_blocks.rs`, `crates/jobo-sema/tests/scenario.rs`

**Interfaces:**
- Consumes: Task 1's `TestBlocks`, `Program::hidden`.
- Produces:
  - `jobo_ir::{Tests, Test, TestKind, Assertion}` (see Decisions).
  - `Analysis::tests: Option<jobo_ir::Tests>`: `Some` when the module is accepted and has a test block, with or without `main`.
  - `lower::lower(p, consts, units, with_tests: Option<&TestBlocks>, out)`.
  - `scenario::lines(symbols: &Symbols, items: &[TestItem], out: &mut Vec<Diagnostic>) -> Vec<ScenarioLine>`.

- [ ] **Step 1: Write the failing tests**
  - `the_firmware_has_no_test`: with `fn helper() -> Bool { true; }` used only by `test t { assert helper(); }`, `Analysis::ir`'s functions do not include the hidden assertion. Every function name in `symbols.functions` is a user's name. `Analysis::tests` has one test, `TestKind::Assertions` with one assertion.
  - `a_library_function_only_tests_call_is_not_firmware`: `import std.behaviors;`, and an assertion that calls a pure std function that nothing else uses. It is absent from `Analysis::ir`'s symbols and present in `Analysis::tests`' symbols. Pick the function from `std/` when writing the test; if `std` has none, use `std.tap_hold`'s `first_decided`.
  - `tests_without_main_are_lowered`: a module without `main` with TV 7.10's code. `Analysis::ir` is `None`, and `Analysis::tests` has one test with three assertions.
  - `a_scenario_is_lowered`: TV 6.36's block gives `TestKind::Scenario` with `main`'s keymap and three lines. TV 6.38's block gives its own keymap.
  - `lines_out_of_rule_4_14_order`: TV 6.41's block gives `same_time_order` at the `release K0` of the second line at 50. Through `jobo_sema::scenario`, the same lines give the same code.
  - `a_double_press`: TV 6.40's block gives `input_alternation` at the second `press K0`. So does a release first (`0ms release K0;`).
  - `rule_4_14_order_is_accepted`: `0ms press K1; 10ms led(Caps, on); 10ms release K1; 10ms step(E0, cw); 10ms press K0;` is accepted.
- [ ] **Step 2: Run them and see them fail**

  Run: `cargo test -p jobo-sema --test test_blocks` and the scenario test file.
  Expected: they fail to compile (`Analysis::tests` does not exist) or fail on the missing codes.
- [ ] **Step 3: Implement**
  - `lower` with `None` skips hidden items in the numbering loops and in `reach` roots.
  - With `Some`, it numbers them, as the entry's other functions and keymaps, and builds each `Test`. A scenario's keymap is its hidden keymap, its named one, or `main`'s. Its deferral capacity is its own, or the program's. Its lines go through `scenario::lines` with the test symbols.
  - `analyze` runs the second lowering when the module is accepted and has a block, after the first lowering if there is `main`.
  - Without `main`, `lower` does not need the program keyset or a keymap: the keys, encoders and indicators are 0, and `keymap` is unused.
  - In `scenario::lines`, a line's input is compared with the previous line at the same time by Rule 4.14's place: host events 0, releases `(1, key)`, steps `(2, encoder)`, presses `(3, key)`. Alternation is tracked per key from the first line.
- [ ] **Step 4: Run them and see them pass**

  Run: `cargo test -p jobo-sema`, then `cargo run -q -p jobo-cli -- conformance run`.
  Expected: all pass. Conformance gives 244 passed, 0 failed, 19 skipped. A case that now fails a line check is a case error: fix it and ledger it.
- [ ] **Step 5: Commit**: `feat(sema): tests lowered apart from the firmware; Rules 3.4 and 4.14 on scenario lines`.

### Task 3: Running a test

**Files:**
- Modify: `crates/jobo-interp/src/{scenario.rs,lib.rs}`
- Create: `crates/jobo-interp/src/test.rs`
- Test: `crates/jobo-interp/tests/test_blocks.rs`

**Interfaces:**
- Consumes: Task 2's `jobo_ir::Tests`.
- Produces:
  - `run_with(program: &Program, s: &Scenario, after_reset: AfterReset) -> Result<Vec<(u64, Output)>, Fault>` and `pub enum AfterReset { NewRun, Stop }`.
  - `run_test(tests: &Tests, t: &Test) -> Result<TestResult, Fault>` and `pub enum TestResult { Passed, AssertionFailed(usize), Mismatch(Mismatch) }`.

- [ ] **Step 1: Write the failing tests**: each compiles a program with `jobo_sema::check`, takes `analysis.tests`, and runs every test.
  - TV 6.36 gives `Passed`.
  - TV 6.37 gives `Mismatch` at line 1 (its second line).
  - TV 6.38 gives `Passed`.
  - TV 6.39, with `fn is_letter(k: HostKey) -> Bool` written as a match on `A` to `Z` (ch. 6's helper if one exists, else a two-arm match `A => true; _ => false;`), gives `AssertionFailed(1)`.
  - TVs 7.7, 7.10, 7.11, 7.15, 7.44 and 7.48, each as a module without `main`, give `Passed`.
  - `a_scenario_stops_at_reset`: keymap `K1 => reset(); K0 => A;`, lines `0ms press K1 expect reset; 10ms press K0 expect kb{A};`. The result is `Mismatch`, since nothing follows the reset (Rule 6.12). The same lines through `run_scenario` pass.
- [ ] **Step 2: Run them and see them fail**

  Run: `cargo test -p jobo-interp --test test_blocks`
  Expected: they fail to compile, since `run_test` does not exist.
- [ ] **Step 3: Implement**
  - `run_with`: with `Stop`, after a reset the driver processes no more lines. With `NewRun`, it behaves as now.
  - `run_test`:
    - for assertions, call each function with `eval::call` and expect `Value::Bool(true)`;
    - for a scenario, clone `tests.program`, set `keymap` and `deferral_capacity`, `run_with(…, Stop)`, then `compare`.
- [ ] **Step 4: Run them and see them pass**

  Run: `cargo test -p jobo-interp`
  Expected: all pass.
- [ ] **Step 5: Commit**: `feat(interp): run a test block (Rule 6.12)`.

### Task 4: `jobo test` and the conformance runner

**Files:**
- Create: `crates/jobo-cli/src/test.rs`
- Modify:
  - `crates/jobo-cli/src/{main.rs,check.rs}` (USAGE, dispatch, `Checker::run_test_block`)
  - `crates/jobo-conformance/src/run.rs` (`TestBlockOutcome`, the `Kind::TestBlock` arm)
- Test: `crates/jobo-cli/tests/cli.rs`, `crates/jobo-conformance/tests/run.rs`

**Interfaces:**
- Consumes: Task 3's `run_test`.
- Produces: `Checker::run_test_block(&self, program: &str) -> TestBlockOutcome`. Its default returns `Unsupported`.

- [ ] **Step 1: Write the failing tests**
  - CLI: `jobo test` on a module without `main` with TV 7.11's code prints `test division ... ok` and exits 0.
  - CLI: a file with one passing and one failing block. `jobo test` prints `test ok_one ... ok` and `test bad_one ... FAILED`, then `1 passed, 1 failed`, and exits 1. With only the passing block, it exits 0.
  - The runner, with a fake `Checker`:
    - a test-block case whose checker says `Passed` and whose `passes = true` passes;
    - with `passes = false`, it fails;
    - `Unsupported` is skipped, as dynamic cases are.
- [ ] **Step 2: Run them and see them fail**

  Run: `cargo test -p jobo-cli` and `cargo test -p jobo-conformance`
  Expected: the new tests fail; `test` is not a command, and test-block cases are skipped.
- [ ] **Step 3: Implement**, as the Decisions say. The runner's case result for a rejected program, or one with no or several test blocks, is a failure that names it.
- [ ] **Step 4: Run them and see them pass**

  Run: `cargo test -p jobo-cli -p jobo-conformance`
  Expected: all pass.
- [ ] **Step 5: Commit**: `feat(cli): jobo test; the runner runs test-block cases`.

### Task 5: Conformance cases

**Files:**
- Create: `conformance/ch06/tv-6-{36..42}.{toml,jobo}`, `conformance/ch07/tv-7-{07,10,11,15,44,48}.{toml,jobo}`
- Modify:
  - `conformance/implemented.toml` (add `"6.12"`, with a comment naming milestone 3, plan 1)
  - `conformance/pending.toml` (remove the 13 ids)
  - `conformance/README.md` (test-block cases now run; only a test block with a scenario makes a case a complete program)

- [ ] **Step 1: Write the cases.**
  - The scenario vectors (TVs 6.36–6.38, 6.40, 6.41) are complete programs: ch. 6's defaults as in `tv-6-28.jobo`, with ch. 5's simple `tap_or_hold` where TV 6.36 and 6.37 need it. TV 6.38's hardware declares one key, `K0`.
  - The assertion vectors (TVs 6.39, 6.42, 7.7, 7.10, 7.11, 7.15, 7.44, 7.48) are modules without `main`.
  - The test-block cases have `kind = "test-block"` and `[test_block] passes`: true for TVs 6.36, 6.38, 7.7, 7.10, 7.11, 7.15, 7.44 and 7.48, false for TVs 6.37 and 6.39.
  - TVs 6.40–6.42 are static, with `//~ error` on the line the error is on.
  - TV 6.39's `is_letter` is written in the case, since the vector uses it without a definition. Note this in a comment.
- [ ] **Step 2: Run the suite**

  Run: `cargo run -q -p jobo-cli -- conformance run` and `cargo run -q -p jobo-cli -- conformance drift`
  Expected: 257 passed, 0 failed, 19 skipped (244 + 13); 0 drifts.
- [ ] **Step 3: Run every check**

  Run: `cargo fmt --check`; `cargo clippy --workspace --all-targets`; the wasm32 clippy of the compiler crates and the runtime; the thumb clippy of the runtime; `cargo test --workspace`.
  Expected: all pass.
- [ ] **Step 4: Commit**: `test(conformance): test-block cases; TVs 6.36–6.42, 7.7, 7.10, 7.11, 7.15, 7.44, 7.48`.
