# Milestone 1, Plan 3a: Names and Types — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new crate `jobo-sema` checks a parsed entry module for name
and type errors: the standard library's modules, the prelude, name
resolution, the program's keyset types, types with inference and
coercions. Programs that use features of later steps are rejected.
`jobo check` and the conformance runner use it.

**Architecture:** `jobo_sema::check(src)` parses with `jobo-syntax`. If
there are syntax errors it stops there; otherwise it runs four passes
over the module, each adding diagnostics: features (Rule 7.26), names
(module table, then bodies), type declarations, and bodies (inference
with unification, then coercion sites). Diagnostics follow
`jobo-syntax`'s pattern: typed kinds, one `push_str` renderer, and a
`clippy.toml` that forbids formatting.

**Tech Stack:** Rust (workspace, edition 2024), no new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`
(§5.1, §5.4) and the rules of `docs/spec/` named below: Rules 3.1–3.3,
3.7, 3.11; 7.1–7.7, 7.11, 7.12, 7.17, 7.19, 7.26; 9.1, 9.2; 10.1, 10.3,
10.5, 10.14 (one entry module, standard-library imports only).

## Scope: plan 3 in three parts

The roadmap's plan 3 is split, each part written after the one before is
merged:

| Part | Delivers | Rules it marks implemented |
|---|---|---|
| **3a (this plan)** | `jobo-sema`, std modules, prelude, names, keyset types, types, inference, coercions, the feature gate | 3.1–3.3, 3.7, 3.11, 7.1–7.7, 7.11, 7.12, 7.17, 7.19, 7.26, 9.1, 9.2, 10.1, 10.3, 10.5, 10.14 |
| 3b | Effects (ch. 6), compile-time evaluation and saturation (7.8–7.10), key intents (3.12), function declarations (7.13), exhaustiveness and termination (7.14–7.16), the static rules of ch. 5 | the rest of ch. 3, 5, 6, 7 in step 1 |
| 3c | Hardware (ch. 4), keymaps and grids (ch. 8), keymap totality (3.8), program assembly (10.8–10.13), `std.mcu`'s simulated MCU in full | ch. 4, 8, 10 in step 1 |

**Decisions this plan makes:**

- **`needs` on a case.** A case's complete program can use more than the
  rules on its vector's Follows-from line: TV 7.1's keymap calls
  `tap_or_hold`, TV 7.17 declares `state`. A case lists those extra
  rules in `needs = [...]`; it runs when both `follows_from` and `needs`
  are implemented. The drift check still compares only `follows_from`.
- **One entry module.** Vectors whose code spans several user modules
  (TVs 7.61, 10.2, 10.3, 10.4, 10.7, 10.10, 10.11) stay on the pending
  list, with that reason in `conformance/README.md`. So do TVs 7.51 and
  7.54 (function values, which come with tap-hold in `order.md`).
- **Syntax errors stop the analysis.** Error nodes would only cause
  follow-on diagnostics.
- **Hardware parts are not checked here.** A hardware, keyset, board or
  connector declaration contributes its names (keys, encoders,
  indicators, halves, layout) in 3a; the values of its parts are 3c's.
- **The program's keyset** is the keyset of the hardware that `main`
  names (`main = Firmware { hardware: H, … }`): `H`'s own keys, or the
  keyset `H implements`. With no `main`, or a `main` without
  `hardware:`, there is no program keyset, and unqualified
  `PhysicalKey`, `InputSource`, `Half` and key names are unknown.
- **Inference is per declaration and order-independent.** It works in
  two phases (Task 7, Task 8). A coercion site constrains an
  undetermined type only in the second phase, and only by the lowest
  type that coerces to every site it reaches.

## Global Constraints

- `jobo-sema` is a compiler crate: no `format!`, `write!`, print macros,
  `dbg!` or `to_string` in its library (copy
  `crates/jobo-syntax/clippy.toml`), no threads, files or clocks, and no
  code-generating macros; `&mut dyn FnMut` in helpers called from many
  sites (`CLAUDE.md`, "Code size and the browser").
- CI builds `jobo-sema` for `wasm32-unknown-unknown` (add it to the
  existing step in `.github/workflows/ci.yml`).
- Diagnostics: `Diagnostic { span, kind: DiagKind }`, `code()`,
  `render(src)`; `Code` names are snake_case and stable.
- The standard library is a Jobo package in the repository's top-level
  `std/` directory, not in a Rust crate. *(Changed in review:)* the
  compiler does not embed it: `jobo_sema::check` takes a `Loader` that
  gives imported modules' sources (the CLI reads `std/`; a browser gives
  its own), and knows no module's contents. `std.mcu` stays the
  implementation's (Rule 10.10; issue #28). Whether ch. 9 stays in the language
  specification is an open question for a separate pull request; this
  layout serves either answer, so no drift check against ch. 9 is added.
- Clean room (`CLAUDE.md`): never read QMK, TMK, Vial, kanata or ChibiOS
  source.
- Never `grep`/`rg`; use LSP, ast-grep, Python or awk. Stage files by
  path.

## Review Focus

1. **Undetermined vs. determined by one candidate.** A parameter used
   only as `s.count`, when exactly one record has `count`, is determined
   (accepted); with two such records it is not (TV 7.4).
2. **Order of coercion sites.** `fn f(x) { g(x); h(x); }` with `g(k:
   HostKey)` and `h(b: Behavior)` gives `x: HostKey` whichever call comes
   first.
3. **Prelude shadowing.** A module's own `const A = …` hides the host key
   `A` in that module, and `HostKey.A` still names the key (Rule 7.17).
   The warning `shadowed_builtin` is left out here (Rule 7.26).
4. **A left-out feature inside an accepted shape.** `state x: Int = 0;`
   and `import std.tap_hold.{tap_or_hold};` are each one `left_out`
   error, at the construct, and nothing else follows from them.
5. **Error types do not cascade.** An unknown name has an error type;
   no further type error is reported about an expression that contains
   it.

Each has a test in the task that owns the code.

---

### Task 1: `needs` on a case

**Files:**
- Modify: `crates/jobo-conformance/src/case.rs` (`Case`), `crates/jobo-conformance/src/run.rs` (selection), `conformance/README.md`
- Test: `crates/jobo-conformance/tests/run.rs`

**Interfaces:**
- Produces: `Case.needs: Vec<SpecNum>` (`#[serde(default)]`); a case is
  skipped, naming the missing rules, unless every rule of `follows_from`
  and `needs` is in `implemented.toml`.

- [ ] **Step 1:** In `tests/run.rs`, add
  `skips_until_needs_are_implemented`: an error case with
  `follows_from = ["11.7"]`, `needs = ["9.6"]`, implemented `["11.7"]`
  → `CaseResult::Skipped(m)` with `m.contains("9.6")`; with implemented
  `["11.7", "9.6"]` → `Passed`.
- [ ] **Step 2:** Run `cargo test -p jobo-conformance --test run` —
  Expected: FAIL (unknown field `needs`).
- [ ] **Step 3:** Implement. The README's case-format section explains
  `needs` ("rules the complete program relies on beyond the vector's
  Follows-from line; not compared by the drift check"), and the pending
  section lists the multi-module and function-value vectors with their
  reason.
- [ ] **Step 4:** Run `cargo test -p jobo-conformance` — Expected: PASS.
- [ ] **Step 5:** Commit `feat(conformance): cases can name rules their complete program needs`.

### Task 2: The `jobo-sema` crate and its diagnostics

**Files:**
- Create: `crates/jobo-sema/Cargo.toml`, `clippy.toml`, `src/lib.rs`, `src/diag/mod.rs`, `src/diag/render.rs`
- Modify: workspace `Cargo.toml`, `.github/workflows/ci.yml`, `crates/jobo-cli/src/check.rs`, `crates/jobo-cli/Cargo.toml`
- Test: `crates/jobo-sema/tests/check.rs`, `crates/jobo-cli/tests/cli.rs`

**Interfaces:**
- Produces:
  - `pub fn check(src: &str) -> Analysis`
  - `pub struct Analysis { pub syntax: Vec<jobo_syntax::Diagnostic>, pub errors: Vec<Diagnostic> }`
    with `pub fn is_accepted(&self) -> bool`, and
    `pub fn lines(&self, src: &str) -> Vec<(Span, &'static str, String)>`
    returning (span, code, message) for every diagnostic in source
    order, syntax and semantic merged.
  - `pub struct Diagnostic { pub span: Span, pub kind: DiagKind }` with
    `code() -> Code` and `render(&self, src: &str) -> String`, as in
    `jobo-syntax`.
  - `pub enum Code` (snake_case `as_str`), grown by later tasks.
- Consumes: `jobo_syntax::parse_module`.

- [ ] **Step 1:** `tests/check.rs`: `syntax_errors_stop_the_analysis`
  (`"const A = ;"` → one syntax diagnostic, no semantic one) and
  `an_empty_module_is_accepted`.
- [ ] **Step 2:** Run — Expected: FAIL (crate missing).
- [ ] **Step 3:** Create the crate; `DiagKind` gets its variants from
  the tasks that need them. Switch `jobo-cli`'s `SyntaxChecker` to
  a `FrontEndChecker` over `jobo_sema::check` (rename, same behavior),
  and `jobo check` to print `Analysis::lines`. Add `jobo-sema` to the
  CI wasm step.
- [ ] **Step 4:** Run `cargo test --workspace`, `cargo run -q -p jobo-cli
  -- conformance run` — Expected: PASS; ch11 24 passed, 0 failed,
  2 skipped.
- [ ] **Step 5:** Commit `feat(sema): the jobo-sema crate; jobo check runs it`.

### Task 3: Built-in names and the standard library's modules

**Files:**
- Create: `crates/jobo-sema/src/builtins.rs`, `src/stdlib.rs`, `std/behaviors.jobo`, `std/mcu.jobo` (top level)
- Test: `crates/jobo-sema/tests/builtins.rs`

**Interfaces:**
- Produces:
  - `builtins.rs`: `pub(crate) static HOST_KEYS: &[&str]` (ch. 11
    appendix "host key names", in order), `MODIFIERS` (8),
    `CONSUMER_CONTROLS` (23, Rule 7.3's table), `HOST_LEDS` (5); the
    built-in type names and the vocabulary names of Rule 10.14
    (`bootloader`, `reset`, `half`, `host`, `intent`, `size`, `Some`,
    `None`, `Kb`, `Consumer`, `Key`, `Firmware`, and the hardware
    vocabulary used in part values: `direct`, `matrix`, `encoder`,
    `led`, `usb`, `debounce`, `eager`, `High`, `Low`, …, read off ch. 4
    and ch. 10).
  - `stdlib.rs`: `pub(crate) fn std_module(path: &[&str]) -> Option<StdModule>`
    with `StdModule::{Behaviors, Mcu, LeftOut(&'static str)}`: `std.behaviors`
    (source `std/behaviors.jobo` at the top level: `export behavior noop() { }`; `linger`
    is a left-out declaration), `std.mcu` (exports `HostSim`, an opaque
    MCU entity in 3a), and `std.tap_hold`, `std.overrides`, `std.us`,
    `std.jis` as `LeftOut`.

- [ ] **Step 1: Tests.** `host_key_count_matches_the_appendix` (the count
  of names in `docs/spec/11-concrete-syntax.md`'s appendix, read at test
  time, equals `HOST_KEYS.len()`, and the first and last names agree);
  `consumer_controls_are_rule_7_3s` (23, includes `WwwFavorites`);
  `std_modules` (`["std","behaviors"]` → `Behaviors`; `["std","tap_hold"]`
  → `LeftOut`; `["std","nope"]` → `None`).
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement. The library source parses with
  `jobo_syntax::parse_module` without diagnostics (test it).
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): built-in names and the standard library's modules`.

### Task 4: The feature gate (Rule 7.26)

**Files:**
- Create: `crates/jobo-sema/src/features.rs`
- Test: `crates/jobo-sema/tests/features.rs`

**Interfaces:**
- Produces: `DiagKind::LeftOut { feature: Feature }` (code `left_out`;
  message "<feature> is not implemented yet (Rule 7.26)") and
  `pub enum Feature`, one variant per left-out construct of step 1:
  `State` (3.6), `Resident` (3.10), `LayerBlock`, `LayerChain`,
  `ScopedAdd` (8.6–8.8), `Mapping` (5.16), `Defer` (5.6, 5.7),
  `Become` (5.10), `Tap` (5.11), `TestBlock` (6.12, 10.15),
  `AnonymousFunction` and `FunctionType` (7.13 beyond declarations),
  `Export` (10.4), `UserImport` (an import outside `std`), `StdModule`
  (a left-out std module or declaration), `Annotation` (7.25),
  `SplitHalves` (4.10), `RoundRobin` (4.7). Each is reported once per
  construct, at its keyword or name.
- Consumes: Task 3's `std_module`.

- [ ] **Step 1: Tests.** One test per feature, a minimal module and the
  expected single `left_out` code at the expected line;
  `left_out_reports_nothing_else` (Review Focus 4: `state x: Int = 0;
  const Y = x;` → exactly one diagnostic).
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement as a walk over the syntax tree before name
  resolution; later passes skip a gated declaration entirely, and a name
  it would declare resolves to an error entity (so uses of it are
  silent).
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): reject features of later steps (Rule 7.26)`.

### Task 5: Names

**Files:**
- Create: `crates/jobo-sema/src/names/mod.rs` (module table, imports, prelude), `src/names/scope.rs` (bodies), `src/names/keyset.rs` (keysets and the program keyset)
- Test: `crates/jobo-sema/tests/names.rs`

**Interfaces:**
- Produces:
  - `pub(crate) struct ModuleTable` — every top-level name: declarations,
    imported names, std module aliases (`import std.mcu;` → `mcu`); the
    keysets (`KeysetId`) with their keys, encoders, indicators, halves;
    `program_keyset: Option<KeysetId>`.
  - `pub(crate) enum Entity` — what a name refers to: `Type(TypeId)`,
    `Variant(TypeId, u32)`, `Const(DeclId)`, `Fn(DeclId)`,
    `Behavior(DeclId)`, `Keymap(DeclId)`, `Keyset(KeysetId)`,
    `Key(KeysetId, u32)`, `Encoder(KeysetId, u32)`,
    `Indicator(KeysetId, u32)`, `Builtin(Builtin)`, `StdDecl(StdDecl)`,
    `Local(LocalId)`, `Error`.
  - `pub(crate) struct Resolutions` — `Entity` per name-expression span,
    read by Tasks 7 and 8.
  - `DiagKind`: `UnknownName`, `DuplicateName { first: Span }`,
    `AmbiguousVariant`, `Shadowing { first: Span }`,
    `AssignToImmutable { what: Immutable }` (`Let`, `Parameter`),
    `DuplicateEntry { first: Span }`, `UnknownKey`, `UnknownVariant`,
    `UnknownModule`.
- Consumes: Tasks 3–4.

Rules: 7.17 (lexical scope, no shadowing of locals, one declaration per
name per module, prelude shadowed by the module's own upper names,
qualified `HostKey.Comma`, unique unqualified variants), 7.5 (`let`,
`var`, parameters), 10.3/10.5/10.14 (std imports, forms 1–3; the
built-in types and vocabulary cannot be shadowed), 8.2/11.16 (an upper
name in a pattern on an input source or physical key is a key of the
program keyset; a misspelled variant is unknown), 7.17's duplicate
keymap entries.

- [ ] **Step 1: Tests**, each a module and its expected codes and lines:
  TV 7.26's four functions (three findings: `shadowing`,
  `assign_to_immutable` ×2); TV 7.27 with `const` instead of `state`;
  TV 7.28; TV 11.10 both ways; TV 11.14; TV 11.17; Review Focus 3
  (`const A = B; const X = HostKey.A;` accepted, and `A` refers to the
  constant); `import std.behaviors.{noop};` accepted and `noop` resolves;
  `import std.nope;` → `unknown_module`; a key name with no `main` →
  `unknown_name`; Review Focus 5 for names (one `unknown_name`, nothing
  else, for `const X = Nope + 1;`).
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement. The module table is built first (so order of
  declarations does not matter), then each body is resolved with a
  scope stack.
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): names and scopes (Rules 7.17, 10.5, 10.14)`.

### Task 6: Types and type declarations

**Files:**
- Create: `crates/jobo-sema/src/types/mod.rs` (`Ty` arena), `src/types/decls.rs`
- Test: `crates/jobo-sema/tests/types.rs`

**Interfaces:**
- Produces:
  - `pub(crate) struct TyId(u32)`; `pub(crate) struct Types` (arena,
    interning structural types) with
    `pub(crate) enum Ty { Bool, Int, Duration, Unit, HostKey, Modifier,
    ConsumerControl, KeyIntent, Output, HostLed, PhysicalKey(KeysetId),
    InputSource(KeysetId), Half(KeysetId), Behavior, Enum(TypeId),
    Record(TypeId), Set(TyId), Option(TyId), Fn(Vec<TyId>, TyId),
    Var(u32), Error }`.
  - `fn lower_type(&mut self, t: &ast::Type) -> TyId` (written types to
    `Ty`; unknown names give `Error` after Task 5's diagnostic).
  - The user type table: variants with value types, record fields.
  - `fn is_enumerable(TyId) -> bool` (Rule 7.11), `fn has_equality(TyId)
    -> bool` (Rule 7.12).
  - `DiagKind`: `RecursiveType`, `NotEnumerable`.
- Consumes: Task 5's `ModuleTable`.

- [ ] **Step 1: Tests.** TV 7.33; TV 7.17 with `const s: Set<Int> = #{};`
  → `not_enumerable` and `Set<Layer>` accepted; a type containing itself
  through `Set` and through a variant value; `Set<HostKey>`,
  `Set<PhysicalKey>` enumerable; `Set<Option<HostKey>>` not.
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement (recursion: depth-first over field and
  variant types, through `Set` and `Option`).
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): types and type declarations (Rules 7.1, 7.2, 7.11)`.

### Task 7: Typing bodies without coercions

**Files:**
- Create: `crates/jobo-sema/src/infer/mod.rs` (per-declaration context, unification), `src/infer/expr.rs`, `src/infer/stmt.rs`
- Test: `crates/jobo-sema/tests/infer.rs`

**Interfaces:**
- Produces:
  - `pub(crate) fn infer_decl(...)` for each function, behavior, const,
    keymap, binding and `main`, giving a `TyId` per expression span.
  - Phase 1 (this task): every constraint except coercion sites is an
    equality, solved by unification. Coercion sites are recorded as
    `Site { expr: TyId, want: TyId, span }` for Task 8. A field access
    on a type still undetermined is a deferred `HasField` constraint.
  - `DiagKind`: `TypeMismatch { expected: TyId, found: TyId }` (types
    rendered by name), `UndeterminedType`, `AmbiguousField`,
    `UnknownField`, `NoEquality`, `BadOperands { op: BinOp }`,
    `NoHalves`, and argument errors: `PositionalAfterNamed`,
    `DuplicateArgument`, `MissingArgument`, `UnknownArgument`,
    `TooManyArguments`.
- Consumes: Tasks 5–6.

Rules: 3.1 (kinds distinct), 3.2 (no timestamps: `s.time` is
`unknown_field`), 3.3 and 7.9's operator table for durations, 7.6
(determined by the body; literals), 7.12 (`==` on one type, none on
`Behavior` or function types), 11.14 (`|` takes sets), 7.4 (`half` on a
keyset without halves), 7.19 (`self: InputSource`; `began`/`ended`
bind `Output`; an outcome's pattern is on `InputSource`, a physical key
in it standing for `Key(k)`), 11.12 (positional then named arguments).
At the end of a declaration, a `HasField` on a still-undetermined type
binds it if exactly one record type has all the required fields, else
`ambiguous_field`; any type variable left is `undetermined_type`
(Review Focus 1).

- [ ] **Step 1: Tests.** TVs 3.23, 3.28, 3.29, 3.30, 7.3, 7.4 (and its
  annotated version accepted), 7.39, 7.42, 7.53 (`is_k1` rejected,
  `after_k1`'s wait accepted), 11.11; Review Focus 1 (one record with
  `count` → accepted); Review Focus 5 (`const X = Nope + 1;` → only
  `unknown_name`); argument rules with a local `fn` (positional after
  named, a name given twice).
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): typing and inference (Rules 3.1–3.3, 7.6, 7.12)`.

### Task 8: Coercions (Rule 7.7)

**Files:**
- Create: `crates/jobo-sema/src/infer/coerce.rs`
- Modify: `src/infer/*.rs` (sites recorded at every position Rule 7.7 and 7.19 list)
- Test: `crates/jobo-sema/tests/coerce.rs`

**Interfaces:**
- Produces: `fn coerces(&Types, from: TyId, to: TyId) -> bool` (the
  table of Rule 7.7, applied one or more times; never inside a type);
  phase 2 of `infer_decl`.
- Consumes: Task 7's `Site` list.

Phase 2, for each declaration: (a) a site whose expression type is
determined is checked with `coerces` (`type_mismatch` if not); (b) a
type variable that only sites constrain is bound to the one type, among
the sites' wanted types, that coerces to every one of them (the coercion
table is acyclic); if there is none, `type_mismatch` at the first site
it fails; (c) then (a) again for what (b) bound. The sites are the ones
Rule 7.7 lists, with the wanted type passed into `if`/`match`/block
branches and into constructions (`Some(e)`, variant values, record
fields, set literals), the right operand of `+` (to `KeyIntent`),
keymap entries (`Behavior`), bindings (`Bool`), and `bootloader(…)` /
`reset()` as `Behavior` at a `Behavior` site.

- [ ] **Step 1: Tests.** TV 3.22 (`K0 => K1;` in a keymap →
  `type_mismatch`); TV 7.9 (rejected; `first_or_esc(Some(A))`
  accepted); TV 7.43 (`pick` accepted, `Picked` rejected); TV 7.60;
  TV 7.8 with a local `fn` in place of `tap_or_hold`; TV 7.45 with a
  `const` in place of `state`; Review Focus 2 (both orders of the two
  calls give `x: HostKey`, accepted); `K0 => bootloader();` accepted.
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run — Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): coercions at their sites (Rule 7.7)`.

### Task 9: Conformance cases

**Files:**
- Create: `conformance/ch03/tv-3-{22,23,28,29,30}.{toml,jobo}`, `conformance/ch07/tv-7-{1,2,3,4,8,9,17,26,27,28,33,39,42,43,45,52,53,59,60}.{toml,jobo}`, `conformance/ch10/tv-10-32.{toml,jobo}`, `conformance/ch11/tv-11-{11,14,17}.{toml,jobo}`
- Modify: `conformance/pending.toml`, `conformance/implemented.toml`, `docs/superpowers/plans/2026-12-08-milestone-1-roadmap.md` (plan 3 split into 3a–3c)

- [ ] **Step 1:** Write each case: the vector's code completed into a
  program with ch. 11's defaults (as plan 2's cases), `//~ error` on
  each expected line, and `needs` where the complete program uses a
  later rule: tap_or_hold → `9.6`, `momentary`/layers → `8.6`, `state`
  → `3.6`, `mapping` → `5.16`, `tap` → `5.11`, `x` (compile-time)
  parameters → `7.10`.
- [ ] **Step 2:** Add the 3a rules to `implemented.toml`; remove the new
  cases' ids from `pending.toml`.
- [ ] **Step 3:** Run `cargo run -q -p jobo-cli -- conformance run` and
  `conformance drift` — Expected: no failure; every case without
  `needs` beyond the implemented rules passes; 0 drifts.
- [ ] **Step 4:** Commit `test(conformance): cases for names and types`.
