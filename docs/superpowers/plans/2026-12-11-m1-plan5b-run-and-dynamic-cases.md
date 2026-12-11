# Milestone 1, Plan 5b: `jobo run` and the Dynamic Cases — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:**
- A program runs from the command line: `jobo run prog.jobo inputs.txt`
  (or `-` for standard input),
  with inputs and outputs written as test-block lines (Rule 11.21).
- The conformance runner runs the dynamic cases of step 1. Their case
  files are written.

When this plan is done, milestone 1 is done.

**Architecture:**
- **Name tables in `jobo-ir`.** The tables of built-in names (host keys,
  modifiers, consumer controls, host LEDs) move from `jobo-sema` to
  `jobo-ir`: they define what the IR's numbers mean.
- **A program's symbols beside its IR.** The names of a program (keys,
  encoders, indicators, functions and behaviors) are `ir::Symbols`,
  returned beside the IR. They are not inside `ir::Program`, so an IR
  given to a device carries no strings.
- **Lines resolved by `jobo-sema`.** `jobo-sema` reads test-block lines
  and resolves them into `ir::Scenario` data.
- **Running in `jobo-interp`.** `jobo-interp` runs a scenario on the
  runtime and compares the outputs.
- **Text in the CLI.** The CLI and the conformance runner turn data into
  text.

**Tech Stack:** Rust (workspace, edition 2024), no new dependencies.

**Spec:** `docs/spec/`, Rule 11.21 (test-block lines), Rules 3.15 and
4.25 (output order), the notation guide's test vectors (ch. 2). Design:
§5.3 (what milestone 1 leaves out), §6.1–6.3.

## Decisions this plan makes (owner-approved in discussion)

- **Test-block lines are the format.** A case's rows, `jobo run`'s input
  file and its output all use them:
  - an input line is `0ms press K0;`, or `200ms step(E0, cw);`, or
    `405ms led(Caps, on);`;
  - a line with no input stands for a timer;
  - an output line is `0ms kb{A}`, or `405ms ind(CapsInd, on)`.

  The parser's grammar for test lines (plan 2) is reused.
- **Where things live:**
  - built-in name tables: `jobo_ir::builtin_constants`. Each table is the one
    definition of what an IR number means: semantic analysis maps names
    to numbers through it, tools map numbers back to names, and a device
    back end will add HID usage codes to the same rows. A back end reads
    the IR without `jobo-sema`, so the definition cannot live there;
  - a program's names: `ir::Symbols`, returned as `Analysis.symbols`.
    The names of functions and behaviors move there too, out of
    `ir::Function` and `ir::Behavior` (plan 5a), so that the IR itself
    holds no strings;
  - resolving lines: `jobo-sema`, since it is name resolution, and test
    blocks will need it as diagnostics;
  - formatting: the CLI.

## Decisions made while planning

- **What milestone 1 cannot run.** Some vectors need the input boundary
  (debounce, Rule 4.13's re-stamping) or delivery (Rules 4.20–4.23:
  capacity, backlog, connection and suspend), which milestone 1 leaves
  out (design §2, §5.3). Their case files get a new field,
  `waits_for = "input boundary"` or `"delivery"`, and the runner skips
  them, printing the reason. The README documents the field; the drift
  check ignores it. Expected among them: TVs 4.18, 4.19, 4.20, 4.22,
  4.23, 4.27, 4.28, 4.29, 4.30, 4.38 and 4.41. The implementer decides
  each vector from its text and lists them in the PR.
- **A program the lowering cannot run yet** (`ir: None`) is skipped,
  with the reason "not lowered yet" (plan 5a's ruling). It does not
  fail.
- **How a case runs:**
  - rows with the same time are one batch, in row order (the runtime
    orders them, Rule 4.14);
  - a row without input calls `advance` and then `process` at its time
    with an empty batch;
  - running stops after the last row.
- **How outputs are compared.** The whole sequence of `(time, output)` is
  compared with the rows' expected outputs, in order. Inside `kb{…}` and
  `cc{…}`, order does not matter, since they are sets. The first
  difference is reported with its row.
- **Times** in rows are milliseconds, with fractions allowed (`60.5`),
  and are read exactly into microseconds.

## Global Constraints

- Compiler-crate rules (CLAUDE.md) for `jobo-ir`, `jobo-sema` and
  `jobo-interp`. Only `jobo-cli` and `jobo-conformance` format text.
- Never `grep`/`rg`. Stage files by path. Run the checks and read their
  output before committing; never chain a commit after a check with `;`.
  Clean room per CLAUDE.md.

## Review Focus

1. **Fractional times.** `60.5` is 60 500 µs, and `0.001` is 1 µs.
2. **Several rows at one time.** They form one batch, and their expected
   outputs are compared in order across the rows.
3. **Sets inside reports.** `kb{LShift, B}` equals `kb{B, LShift}`.
   `kb{}` then `kb{A}` is not `kb{A}` then `kb{}`.
4. **Timer rows.** A row with no input at 200 ms fires a timer due at
   200 ms, and outputs nothing else.
5. **Skips are not failures.** A case with `waits_for`, or whose program
   is not lowered, prints a skip with its reason. The command exits 0
   when nothing fails.

Each has a test in its task.

---

### Task 1: Names: built-in tables in `jobo-ir`, and a program's names

**Files:**
- Create `crates/jobo-ir/src/names.rs`.
- Modify `crates/jobo-sema/src/builtins.rs` (it uses the moved tables),
  `lower/mod.rs` and `lib.rs`.
- Test: `crates/jobo-interp/tests/names.rs`.

**Interfaces:**
- `pub mod names` with `HOST_KEYS`, `MODIFIERS`, `CONSUMER_CONTROLS` and
  `HOST_LEDS` (`&[&str]`), and `fn index(table, name) -> Option<usize>`.
- `pub struct Symbols { pub keys: Vec<String>, pub encoders: Vec<String>, pub indicators: Vec<String>, pub functions: Vec<String>, pub behaviors: Vec<String> }`.
  Each list is indexed like the IR.
- `ir::Function` and `ir::Behavior` lose `name`.
- `Analysis.symbols: Option<jobo_ir::Symbols>`. It is `Some` whenever
  `ir` is. The test helper `func(ir, name)` looks names up there.

- [ ] **Step 1:** Test: `order.md`'s program gives the names `K0 K1 K2 K3
  KE`, `E0` and `CapsInd`. In `HOST_KEYS`, `CapsLock` is at 53.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. Moving the tables changes no behavior.
- [ ] **Step 4:** Run, then the whole workspace. Expected: PASS.
- [ ] **Step 5:** Commit `refactor(ir): built-in name tables in jobo-ir; a program's symbols`.

### Task 2: Scenario lines, resolved

**Files:**
- Create `crates/jobo-ir/src/scenario.rs` and
  `crates/jobo-sema/src/scenario.rs`.
- Modify `jobo-syntax` (expose test-line parsing).
- Test: `crates/jobo-sema/tests/scenario.rs`.

**Interfaces:**
- `jobo_syntax::parse_scenario_lines(src: &str) -> Parse<Vec<ast::TestLine>>`.
  Use the parser's existing test-line rule, so the grammar of Rule
  11.21 applies.
- `jobo_ir::Scenario`, a `Vec<Line>`, where
  `Line { at: u64, input: Option<Input>, expect: Vec<Expected> }`:
  - `Input` is `Press(u16)`, `Release(u16)`, `Step(u16, bool)`,
    `Led(u8, bool)`, `Suspend` or `Resume`;
  - `Expected` is `Kb { mods: u8, keys: Vec<u8> }` (keys sorted),
    `Cc(Vec<u16>)` (sorted), `Ind(u16, bool)`, `Bootloader` or `Reset`.
- `jobo_sema::scenario(symbols: &ir::Symbols, src: &str) -> Result<ir::Scenario, Vec<Line>>`.
  An unknown name is a diagnostic with a span (`unknown_name`).

- [ ] **Step 1:** Tests:
  - `0ms press K0; 30ms release K0 expect kb{};` resolves;
  - `0.5ms` is 500 µs (Review Focus 1);
  - `kb{LCtrl + C}` has `LCtrl` and `C` (Rule 3.12's `+` in an
    expectation);
  - `ind(CapsInd, on)` resolves;
  - `press K9` is `unknown_name`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): scenario lines, resolved (Rule 11.21)`.

### Task 3: Running a scenario, and `jobo run`

**Files:**
- Create `crates/jobo-interp/src/scenario.rs` and `tests/scenario.rs`.
- Modify `crates/jobo-cli` (a `run` command).
- CLI test in `crates/jobo-cli/tests/cli.rs`.

**Interfaces:**
- `jobo_interp::run_scenario(program: &Program, s: &Scenario) -> Vec<(u64, Output)>`,
  following the batching decision above.
- `jobo_interp::compare(s: &Scenario, got: &[(u64, Output)]) -> Option<Mismatch>`.
  `Mismatch` holds the line index, the expected output and the actual
  one (or `None` for either side).
- `jobo run <program> <inputs>` reads the input lines from the file
  `<inputs>`, or from standard input when it is `-`. It prints each
  output as `<t>ms <output>` in Rule 11.21's syntax. Names come from the
  tables and `ir::Symbols`.
  A program with errors prints its diagnostics and exits 1.

- [ ] **Step 1:** Tests:
  - Review Focus 2, 3 and 4;
  - `order.md`'s timeline, given as lines, compares equal;
  - `jobo run` on `order.md`'s program prints that timeline. The CLI
    test checks a few of its lines.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(cli): jobo run, over test-block lines`.

### Task 4: The dynamic case runner

**Files:** Modify `crates/jobo-conformance` (the runner, the case
format's `waits_for`) and `conformance/README.md`. Test: the
conformance crate's tests.

**Interfaces:**
- A dynamic case:
  1. builds its scenario text from its rows (`t` → `<t>ms`, the input,
     and `expect` plus the outputs);
  2. compiles its program;
  3. resolves the scenario and runs it;
  4. compares the outputs.

  It passes, fails with the first mismatch, or is skipped:
  - for `waits_for`, with that reason;
  - for `ir: None`, as "not lowered yet";
  - for `needs` and `follows_from`, as before.
- The drift check ignores `waits_for`.

- [ ] **Step 1:** Tests in `jobo-conformance`:
  - a passing dynamic case;
  - a failing one, whose message names the row;
  - a `waits_for` skip (Review Focus 5).
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. The runner no longer skips a dynamic case
  for being dynamic.
- [ ] **Step 4:** Run. Expected: PASS, and conformance is unchanged
  (no dynamic case files exist yet).
- [ ] **Step 5:** Commit `feat(conformance): running the dynamic cases`.

### Task 5: The dynamic cases of step 1

- [ ] **Step 1:** Write case files for the dynamic vectors whose rules
  are all in step 1. Use `waits_for` where a vector needs the input
  boundary or delivery, and `needs` where its program uses a later rule
  (for example `tap_or_hold` → 9.6). The vectors:
  - **ch. 3:** 3.2, 3.4–3.8, 3.10–3.13, 3.15–3.18
  - **ch. 4:** 4.18–4.23, 4.27–4.34, 4.38, 4.41
  - **ch. 5:** 5.1, 5.2, 5.10, 5.18, 5.39, 5.40
  - **ch. 6:** 6.32
  - **ch. 7:** 7.14
  - **ch. 9:** 9.1

  Expand each chapter's test-vector defaults into a complete program
  (README). Write a row the specification states in words as the
  events it stands for, and add a drift-allowlist entry where the
  vector's table cannot be compared.
- [ ] **Step 2:** Update `pending.toml`. Run conformance and drift.
  Expected: no failure and 0 drifts. If a case fails, it is a bug in
  the runtime or the interpreter: debug it, fix it with a test that
  fails first, and list it in the PR.
- [ ] **Step 3:** Commit `test(conformance): the dynamic cases of step 1`
  (plus one commit per fix).
