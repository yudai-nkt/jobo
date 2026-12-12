# Milestone 1, Plan 6: Library Lowering and Honest Runs — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every program `jobo check` accepts and that has a `main` runs: declarations of imported modules are checked and lowered like the entry module's, and nothing fails silently.

**Architecture:** Each module the loader gives becomes a *unit*, checked by the same passes as the entry module (names, types, inference, effects, constants). The lowering numbers the entry module's callables first, then the library callables the program can reach, and lowers exactly those. What the lowering cannot handle becomes a `left_out` error (Rule 7.26), so "accepted" implies "runs". The interpreter records ill-formed IR as a fault instead of continuing with `Unit`.

**Tech Stack:** Rust (workspace crates `jobo-sema`, `jobo-ir`, `jobo-interp`, `jobo-conformance`, `jobo-cli`).

**Spec:** `docs/spec/` (Rules 7.26, 9.1, 9.2, 10.3, 10.14) and `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md` (§4.4, §5.2).

## Why this plan exists

The review of plans 4a and 5 (2026-12-12) found:

- **Accepted, but not runnable.** Only the entry module is resolved, typed and lowered. An imported module is parsed and gated; its signatures are read from its text. So `noop()` (Rule 9.2, step 1) cannot run, and TVs 5.40 and 9.1 are skipped. Rule 7.26 lets an implementation reject a program, never accept one it cannot run.
- **No reason given.** The lowering gives up with one `bool`. `jobo run` then says "uses something the interpreter does not run yet", also for a file without `main`.
- **Silent faults.** The interpreter gives `Value::Unit` when a value has the wrong kind, so a lowering bug shows as a wrong output.
- **Messages on stdout** when a command fails (#50).

Tap-hold (step 3) is library code, so library lowering is needed in any case. The owner chose to do it now (2026-12-12).

## Decisions this plan makes (owner-approved in discussion)

- **Imported modules go through the entry module's pipeline.** No native stand-ins for library declarations (Rule 9.1 would allow them).
- **Later plans are cut by feature, not by layer.** After this plan: `tap` of an output item, then layers (step 2), then tap-hold (step 3). "Plan 4b" is dissolved into those.

## Decisions made while planning (for the owner's review)

- **Only reachable library declarations are lowered.** The IR holds the entry module's functions and behaviors, then the library's that the program can reach, in the order they are first reached. An unused library declaration costs nothing on a device.
- **A unit is identified by its module path.** A module imported twice, or by two modules, is one unit. Library modules that import library modules are followed.
- **A gap in the lowering is a `left_out` error** at the construct, with a new feature phrase. For a library declaration, the error is at each use in the entry module, with the existing feature `Imported` ("what this import brings in"), as Rule 9.1 says findings about the library are reported at the use.
- **The library stays trusted for diagnostics.** A unit's own diagnostics are not shown. A reachable library declaration that has an error inside it is a gap at its uses.
- **Library behaviors are typed without the program's keyset** for now: a unit has no hardware. `noop` needs none. Tap-hold's plan decides how `self` and `other` are typed there.
- **Interpreter faults are data, not panics.** The interpreter keeps the first `Fault`; `run_scenario` and `call` return it as `Err`. The compiler's crates may run in a browser, where a panic aborts the page.
- **#50's open points:** diagnostics always go to stderr, warnings included. A summary goes to stdout when the command exits 0, and to stderr otherwise. A report with a failure goes to stderr whole.

## Global Constraints

- Clean room (CLAUDE.md): never read the source of QMK, TMK, Vial or kanata; never read ChibiOS at all. Subagents are told the same.
- Never use `grep`, `rg` or `egrep`; use Python, awk or ast-grep.
- `jobo-diag`, `jobo-syntax`, `jobo-sema`, `jobo-ir`, `jobo-interp`: no `format!`, `write!`, print macros or `to_string`; no threads, files or clocks; they build for `wasm32-unknown-unknown`. Tests may format.
- `jobo-runtime` is not changed by this plan.
- Diagnostics are data: a span and a typed kind; text is made in `diag/render.rs` with `push_str`.
- Stage files by path; never `git add -A`. Never commit the repository-root `README.md`. Never merge PRs.
- Run the checks and read their output before a commit; never chain a commit after checks with `;`.
- Commit messages end with `Co-Authored-By:` and the model's line as the session's attribution states.
- The checks, all of which pass before each commit:
  - `cargo test -q --workspace`
  - `cargo clippy -q --workspace --all-targets -- -D warnings`
  - `cargo clippy -q -p jobo-diag -p jobo-syntax -p jobo-sema -p jobo-ir -p jobo-interp -p jobo-runtime --target wasm32-unknown-unknown -- -D warnings`
  - `cargo run -q -p jobo-cli -- conformance run` and `… conformance drift`

## Review Focus

1. **A library module that imports another library module.** Its declarations run, and each module is one unit (Task 2, `a_library_may_import_a_library`).
2. **One module imported in two forms** (`import std.behaviors;` and `import std.behaviors.{noop};`). The behavior is in the IR once (Task 2, `one_module_is_one_unit`).
3. **A library declaration that calls a helper the lowering cannot handle.** The use in the entry module is an error; no IR is produced (Task 3, `a_gap_in_the_library_is_reported_at_the_use`).
4. **A file without `main`.** `jobo run` says so and names no missing feature (Task 3, `run_says_when_there_is_no_main`).
5. **IR that is ill-formed** (a slot or a callable out of range). The interpreter reports a fault and does not panic (Task 4, `an_ill_formed_program_is_a_fault`).

The programs in the tests below use this preamble, called `PRE`:

```
import intrinsic.mcu;
board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; }; }
hardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }
```

and end with `main = Firmware { hardware: Pad, keymap: keys };`. Library modules are given with `jobo_sema::Modules`.

---

### Task 1: Units — imported modules through the passes

**Files:**
- Modify: `crates/jobo-sema/src/lib.rs` (`with_program`, `analyze`)
- Modify: `crates/jobo-sema/src/modules.rs` (`Imported` gains `path`)
- Create: `crates/jobo-sema/src/units.rs`
- Test: `crates/jobo-sema/src/units.rs` (unit tests; the types are crate-private)

**Interfaces:**
- Produces:
  - `modules::Imported { pub path: Vec<String>, pub tree, pub gate }`.
  - In `lib.rs`: `pub(crate) struct Checked { gate, table, res, info, types, typed }`, with `Checked::new(module: &ast::Module, imported: bool, loader: &dyn Loader, errors: &mut Vec<Diagnostic>) -> Checked` and `Checked::view<'a>(&'a self, module: &'a ast::Module) -> program::Program<'a>`. `with_program` is built on these, and behaves as before.
  - In `units.rs`:
    - `pub(crate) struct UnitId(pub u32);`
    - `pub(crate) struct Unit { pub path: Vec<String>, pub module: Imported, pub checked: Checked, pub consts: HashMap<u32, eval::Value>, pub errors: Vec<Diagnostic> }`
    - `pub(crate) struct Units { pub list: Vec<Unit> }`
    - `pub(crate) fn load(entry: &ModuleTable, loader: &dyn Loader) -> Units`: every module reachable through imports from the entry module, each path once, in the order first met (breadth first).
    - `Units::of(&self, table: &ModuleTable, m: u32) -> Option<UnitId>`: the unit of `table.imported[m]`, by its path.

- [ ] **Step 1: Write the failing tests** in `units.rs`:
  - `each_path_is_one_unit`: the entry imports `std.a` twice (as a module and by name) and `std.b`; `std.a` imports `std.b`. `load` gives 2 units, with paths `["std","a"]` and `["std","b"]`.
  - `a_unit_is_checked`: `std.a` is `export fn f() -> HostKey { B; }`. Its unit has no errors, and `checked.view(&unit.module.tree).decl_ty(DeclId(0))` is a `DeclTy::Callable`.
  - `a_units_errors_are_kept_apart`: `std.a` is `export fn f() -> HostKey { 1; }`. The unit's `errors` is not empty, and the entry module's `Analysis` (which only imports it) is accepted.
  - `an_import_cycle_ends`: `std.a` imports `std.b` and `std.b` imports `std.a`. `load` returns, with 2 units.
- [ ] **Step 2: Run them; they fail** (`units` does not exist).
- [ ] **Step 3: Implement.** A unit is checked with `features::gate(tree, true, …)`, then names, types and inference as `with_program` does, then `effects::check` and `eval::check` for its constants. Its diagnostics go to `Unit::errors` only. `analyze` calls `units::load` once and keeps the result for Task 2.
- [ ] **Step 4: Run the checks; all pass.** Expected: no test of the entry module changes.
- [ ] **Step 5: Commit** — `feat(sema): imported modules are checked as units`.

### Task 2: Lowering what the program reaches

**Files:**
- Modify: `crates/jobo-sema/src/lower/mod.rs`, `lower/expr.rs`, `lower/behavior.rs`
- Create: `crates/jobo-sema/src/lower/reach.rs`
- Modify: `crates/jobo-sema/src/infer/mod.rs`, `infer/expr.rs` (`Typed::imported`)
- Modify: `crates/jobo-sema/src/program.rs` (`imported_ty`)
- Modify: `conformance/ch05/tv-5-40.*`, `conformance/ch09/tv-9-01.*` if they carry a skip marker (they are skipped by `NotRunnable`, so likely nothing)
- Test: `crates/jobo-sema/tests/library.rs`, `crates/jobo-interp/tests/library.rs`

**Interfaces:**
- Consumes: Task 1's `Units`, `Unit`, `UnitId`, `Checked::view`.
- Produces:
  - `Typed::imported: HashMap<(u32, u32), DeclTy>`: the signature inference computed for each imported function or behavior used (module index in the using module's table, item). `Program::imported_ty(m, i) -> Option<&DeclTy>`.
  - `lower::lower(p: &Program, consts: &HashMap<u32, Value>, units: &Units) -> Option<(ir::Program, ir::Symbols)>` (the unused `_hw` parameter goes).
  - `reach::Callable { pub unit: Option<UnitId>, pub item: u32 }` (`None` is the entry module) and `reach::reachable(p: &Program, units: &Units) -> Vec<Callable>`: the library functions and behaviors the entry module reaches, in the order first reached, each once.
  - `expr::Names` gains the unit being lowered and an index from `Callable` to the IR's function or behavior number, replacing `funcs` and `behaviors`.
  - `ir::Symbols::functions` and `behaviors` name a library callable by its dotted path and name: `std.behaviors.noop`.

**How reach is computed.** Start from every `Entity::Imported` in the entry module's resolutions that is a function or behavior. For a library callable, take the entities in its unit's resolutions whose span lies inside the declaration's span: an `Entity::Fn` or `Entity::Behavior` is a callable of the same unit, and an `Entity::Imported` is one of the unit `Units::of` gives. Repeat until nothing is new.

**How a use is lowered.** In `expr.rs`, an `Entity::Imported(m, i)`:
- called, and a function or behavior: the arguments are placed with `Program::imported_ty`, and the callee's number comes from the index;
- a constant: its value is the declaring unit's `consts` entry, converted and coerced as `Entity::Const` is, with the declaring unit's view.

A library callable is lowered by `expr::function` and `behavior::behavior`, with its unit's view and constants and the entry module's `keys`.

- [ ] **Step 1: Write the failing tests.**

`crates/jobo-sema/tests/library.rs` (each checks `analysis.ir` and `analysis.symbols`):
  - `noop_is_lowered`: `std.behaviors` is `export behavior noop() { }`; the program has `import std.behaviors.{noop};` and `keymap keys { K0 => noop(); K1 => A; }`. `ir` is `Some`; `symbols.behaviors == ["std.behaviors.noop"]`.
  - `only_what_is_reached_is_lowered`: the library also has `export behavior other() { claim A; }`, unused. `ir.behaviors.len() == 1`.
  - `a_helper_is_reached`: `std.m` is `export fn twice(k: HostKey) -> KeyIntent { shifted(k); }` and `fn shifted(k: HostKey) -> KeyIntent { LShift + k; }`; the keymap is `K0 => m.twice(A); K1 => B;` after `import std.m;`. `symbols.functions` ends with `["std.m.twice", "std.m.shifted"]`.
  - `one_module_is_one_unit`: `import std.behaviors;` and `import std.behaviors.{noop};`, with `K0 => noop(); K1 => behaviors.noop();`. `ir.behaviors.len() == 1`.
  - `the_entry_modules_numbers_do_not_move`: a program with one entry function and one library function: the entry function is `symbols.functions[0]`.

`crates/jobo-interp/tests/library.rs` (each runs a scenario and compares, as `tests/scenario.rs` does):
  - `noop_does_nothing`: the `noop_is_lowered` program; `0ms press K0;` `10ms release K0;` `20ms press K1 expect kb{A};` `30ms release K1 expect kb{};` — no mismatch.
  - `a_library_function_runs`: the `a_helper_is_reached` program; `0ms press K0 expect kb{LShift, A};`.
  - `a_library_may_import_a_library`: `std.a` is `import std.b.{g};` and `export fn f() -> HostKey { g(); }`; `std.b` is `export fn g() -> HostKey { B; }`; `K0 => a.f(); K1 => A;`. `0ms press K0 expect kb{B};`.
  - `a_library_constant_is_a_value`: `std.k` is `export const Hot: HostKey = B;`; `K0 => k.Hot; K1 => A;`. `0ms press K0 expect kb{B};`.

- [ ] **Step 2: Run them; they fail** (`ir` is `None`).
- [ ] **Step 3: Implement** `Typed::imported`, `reach.rs`, the index, and the lowering of imported uses.
- [ ] **Step 4: Run the checks.** Expected: all tests pass; `conformance run` reports TVs 5.40 and 9.1 passed, so `total 112 0 59`.
- [ ] **Step 5: Commit** — `feat(sema): the library declarations a program reaches are lowered`.

### Task 3: A gap is an error; no `main` is said plainly

**Files:**
- Modify: `crates/jobo-sema/src/lower/*.rs` (every `unsupported` site), `features.rs` (`Feature::NotRun`), `diag/render.rs`
- Modify: `crates/jobo-sema/src/lib.rs` (`analyze`)
- Modify: `crates/jobo-cli/src/run.rs`, `crates/jobo-cli/src/check.rs` (`run_dynamic`)
- Modify: `crates/jobo-conformance/src/run.rs` (`DynamicOutcome`)
- Modify: `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md` (§4.4: one paragraph on units and reach)
- Test: `crates/jobo-sema/tests/library.rs`, `crates/jobo-cli/tests/cli.rs`

**Interfaces:**
- Consumes: Task 2's `lower::lower`, `reach`.
- Produces:
  - `lower::lower(p, consts, units, out: &mut Vec<Diagnostic>) -> Option<(ir::Program, ir::Symbols)>`. It returns `None` without a diagnostic only when the module has no `main` (or `main` names no keymap, which `assembly` has reported). Otherwise each gap is a `DiagKind::LeftOut` in `out`, and the result is `None`.
  - `Feature::NotRun`, with the phrase `a construct this implementation does not run yet`. The lowering's `give_up` takes the span of the construct at hand; `Lx::unsupported: bool` becomes `Lx::gaps: Vec<Span>`.
  - A library callable that has a gap, an error of its unit inside its span, or a callee with either, is *failed*. Each use of a failed callable in the entry module is `LeftOut { feature: Feature::Imported }` at the callee's span.
  - `DynamicOutcome::NotRunnable` becomes `DynamicOutcome::NoMain`, and the conformance runner fails such a case: `the program has no \`main\``.
  - `jobo run` on an accepted file without IR: `Err("<program>: it has no \`main\`, so there is nothing to run")`, exit 2.

- [ ] **Step 1: Write the failing tests.**
  - `library.rs`, `a_gap_in_the_library_is_reported_at_the_use`: `std.m` is `export fn f() -> HostKey { g(); }` and `fn g() -> HostKey { 1; }`; the keymap is `K0 => m.f(); K1 => A;`. The analysis is not accepted; it has one error, with code `left_out`, on the line of `m.f()`; `ir` is `None`.
  - `library.rs`, `an_unused_library_error_is_not_reported`: the same library, with `K0 => B; K1 => A;`. The analysis is accepted and `ir` is `Some`.
  - `cli.rs`, `run_says_when_there_is_no_main`: `jobo run` on a file holding `const X = 1;` exits 2; stderr contains ``no `main` ``; stdout is empty.
  - `cli.rs`, `accepted_programs_with_main_run`: for every `conformance/ch*/*.jobo` that `jobo check --std std` accepts and that has a line starting with `main =`, `jobo run <file> <empty file> --std std` exits 0. The test names each file that does not.
- [ ] **Step 2: Run them; they fail.**
- [ ] **Step 3: Implement.** Pass a span at every site that set `unsupported`. If `accepted_programs_with_main_run` names a file, the gap it shows is fixed in the lowering when the construct is in step 1; otherwise the case's verdict is wrong and is ruled on in the ledger.
- [ ] **Step 4: Run the checks; all pass.**
- [ ] **Step 5: Commit** — `fix(sema): what the lowering cannot run is left_out, not silence`.

### Task 4: Interpreter faults

**Files:**
- Create: `crates/jobo-interp/src/fault.rs`
- Modify: `crates/jobo-interp/src/eval.rs`, `run.rs`, `scenario.rs`, `lib.rs`
- Modify: `crates/jobo-interp/tests/*.rs` (callers of `call` and `run_scenario`)
- Modify: `crates/jobo-cli/src/run.rs`, `crates/jobo-cli/src/check.rs`, `crates/jobo-conformance/src/run.rs`
- Test: `crates/jobo-interp/tests/faults.rs`

**Interfaces:**
- Produces:
  - `pub enum Fault { Operand, Slot, Callable, NotBehavior, NotItem }` (`Debug, Clone, Copy, PartialEq, Eq`):
    - `Operand`: a value of the wrong kind for an operation, a field or a condition;
    - `Slot`: a local slot outside the frame;
    - `Callable`: a function or behavior number outside the program;
    - `NotBehavior`: the keymap gave a value that is not a behavior;
    - `NotItem`: `claim` or `end` of a value that is no output item.
  - `pub fn call(program: &Program, func: u32, args: Vec<Value>) -> Result<Value, Fault>`
  - `pub fn run_scenario(program: &Program, s: &Scenario) -> Result<Vec<(u64, Output)>, Fault>`
  - `Interp::fault(&self) -> Option<Fault>`: the first fault of the run. After a fault the interpreter continues as it does today (the value is `Unit`), so the runtime's interface does not change.
  - `DynamicOutcome::Fault(String)`, which fails the case: `the interpreter met ill-formed IR: <fault>`.
  - `jobo run`: `Err("<program>: internal error: the interpreter met ill-formed IR (<fault>)")`, exit 2.

- [ ] **Step 1: Write the failing tests** in `faults.rs`, on hand-built `ir::Program`s:
  - `an_operand_of_the_wrong_kind_is_a_fault`: a function whose body is `Unary(Neg, Const(Bool(true)))`; `call` is `Err(Fault::Operand)`.
  - `an_ill_formed_program_is_a_fault`: a body `Local(9)` in a function with no locals gives `Err(Fault::Slot)`; a body `Call { func: 7, args: [] }` in a program with one function gives `Err(Fault::Callable)`. Neither panics.
  - `a_keymap_that_gives_no_behavior_is_a_fault`: a program whose keymap function returns `Const(Int(1))`, with one key; a scenario `press` of it; `run_scenario` is `Err(Fault::NotBehavior)`.
  - `a_well_formed_program_has_no_fault`: any program of `tests/scenario.rs`; `run_scenario` is `Ok`.
- [ ] **Step 2: Run them; they fail** (the first two by a wrong value or a panic).
- [ ] **Step 3: Implement.** `Env` carries `fault: &mut Option<Fault>`; each `_ => Value::Unit` that stands for a wrong kind records `Operand`. The empty `if env.stmt(other).is_err() {}` in `run.rs` goes: a behavior's `return` is lowered to `Term::Finish`.
- [ ] **Step 4: Run the checks; all pass.**
- [ ] **Step 5: Commit** — `fix(interp): ill-formed IR is a fault, not a wrong value`.

### Task 5: Failing commands explain themselves on stderr (#50)

**Files:**
- Modify: `crates/jobo-cli/src/check.rs` (`check_file`), `crates/jobo-cli/src/main.rs`
- Test: `crates/jobo-cli/tests/cli.rs`

**Interfaces:**
- Consumes: `check::report` (PR #49).
- Produces, per command:

| Command | stdout | stderr |
|---|---|---|
| `jobo check`, accepted | `accepted` or `accepted, N warnings` | the warnings' lines |
| `jobo check`, rejected | nothing | the diagnostics' lines, then `N errors` |
| `conformance drift`, none | `0 drifts` | nothing |
| `conformance drift`, some | nothing | the drifts' lines, then `N drifts` |
| `conformance run`, no failure | the report | nothing |
| `conformance run`, a failure | nothing | the report |
| `conformance list-vectors` | the ids | nothing |

Exit codes do not change.

- [ ] **Step 1: Write the failing tests** in `cli.rs`: `check_reports_errors_on_stderr`, `check_reports_warnings_on_stderr` (exit 0, stdout is `accepted, 1 warning\n`), `drift_reports_on_stderr` and `conformance_run_reports_a_failure_on_stderr`, the last two over a `--root` tree the test writes to a temporary directory: `docs/spec/03-a.md` with one static test vector, and `conformance/` with a case file whose program differs from the vector's (a drift) and whose verdict is wrong (a failure). The warning test uses `const BIG = 2_000_000_000 * 2;`, which draws one saturation warning (TV 7.16). Existing tests that read stdout of a failing command are updated in the same step.
- [ ] **Step 2: Run them; they fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the checks; all pass.** CI's two conformance steps read only the exit code.
- [ ] **Step 5: Commit** — `fix(cli): a failing command explains itself on stderr`, with `Closes #50` in the PR body.
