# Milestone 1, Plan 3b: Effects and Static Checks — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `jobo-sema` checks effects (ch. 6), evaluates compile-time
contexts with saturation warnings (Rules 7.8–7.10, 3.12), and makes the
static checks of matches, loops, calls and activations (Rules 7.15,
7.16, 5.5, 5.14, 5.17). Diagnostics move to a shared `jobo-diag` crate,
with warnings.

**Architecture:** One task per pass, after 3a's typing. Each pass reads
the typed tree (types per expression span, resolutions) and adds
diagnostics:

- **Effects:** computed per declaration as a union over the body,
  callees first, and checked against written lists.
- **Evaluator:** runs the compile-time contexts.
- **Exhaustiveness:** checks patterns with a usefulness algorithm.
- **Loops and calls:** checks the loop bounds and the call graph.
- **Activations:** walks each behavior's control flow.

**Tech Stack:** Rust (workspace, edition 2024), no new dependencies.

**Spec:** `docs/spec/`, Rules 3.12; 5.5, 5.14, 5.17; 6.1–6.5, 6.8, 6.9;
7.8–7.10, 7.13 (declarations), 7.14–7.16, 7.20 (the warnings named
below); design `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`.

## Decisions this plan makes

- **`jobo-diag` first (owner-approved).** Its envelope is fixed by the
  warnings it must carry:
  - `constant_saturation` (Rule 7.10) and `unreachable` (Rule 7.15)
    here, and the on-board pin warning (Rule 4.3) in 3c;
  - related spans, such as a duplicate's first declaration.

  `@expect` and promotion (Rule 7.25) remain left out, so the envelope
  carries no suppression state.
- **Verdicts.** A program with warnings and no errors has the verdict
  `warning`. Conformance compares warning codes with the case's
  `warnings = [...]`.
- **Effects in step 1.** `reads`/`writes` need `state` (Rule 3.6), and
  `become`/`tap` are left out. Both stay rejected by the gate, so the
  vectors that use them get `needs`. The effect machinery still handles
  all six kinds and behavior parameters, so lifting the gate later adds
  no new design.
- **One evaluator.** It serves constants, compile-time parameters,
  divisors, key-intent formation (Rule 3.12) and saturation (Rules 7.8,
  7.9). Plan 5's interpreter does not reuse it: run-time evaluation
  belongs to the IR.
- **Cycles.** A call cycle among functions (Rule 7.16) and a cycle among
  constants (Rule 7.10) are errors here. 3a gave them the error type
  silently.

## Global Constraints

- The compiler crates (`jobo-diag`, `jobo-syntax`, `jobo-sema`) do not
  format (`clippy.toml`). They have no threads, files or clocks, and no
  code-generating macros. Helpers called from many sites take
  `&mut dyn FnMut`.
- CI builds `jobo-diag` for wasm32 as well.
- `Int` is −2³¹…2³¹−1 and `Duration` is 0…2⁶³−1 µs, both saturating
  (Rules 7.8, 7.9).
- Never `grep`/`rg`; use LSP, ast-grep, Python or awk. Stage files by
  path. Clean room per `CLAUDE.md`.

## Review Focus

1. **A deep, legal program.** A call chain several functions long, nested
   matches and loops must not overflow the stack or take quadratic
   time. 3a deferred the chained-constant stack overflow; the evaluator
   must not make it worse.
2. **Saturation reported at the context.** A saturating operation inside
   a pure function that a constant calls is reported once, at the
   constant, not inside the function (Rule 7.10).
3. **Exhaustiveness over keys.** A `match` on `PhysicalKey`, or on
   `InputSource` with encoder directions, without `_` must list every
   key and direction of the program keyset (TV 7.40).
4. **Effects through behavior parameters.** `tap_or_hold(tap: A, hold:
   B)`-like user behaviors get the effects of their arguments, not
   their own list's parameter names (Rule 6.2; TV 6.4).
5. **Nothing after `bootloader()` in nested blocks.** The check looks at
   the containing block only. A statement after an `if` that contains
   `bootloader()` is allowed (Rule 6.9's "like `become`", Rule 5.17).

Each has a test in its task.

---

### Task 1: `jobo-diag`, with severity

**Files:** Create `crates/jobo-diag/` (`Cargo.toml`, `clippy.toml`,
`src/lib.rs`, `src/text.rs`). Modify `jobo-syntax` and `jobo-sema`
(their `diag` modules), `jobo-cli` (printing), `jobo-conformance` (none:
`CheckOutcome.warnings` exists), CI's wasm32 step, and `CLAUDE.md` ("Code
size and the browser").

**Interfaces (produced):**
- `pub enum Severity { Error, Warning }`
- `pub trait Kind { fn code(&self) -> &'static str; fn severity(&self) -> Severity; fn render(&self, src: &str, span: Span, out: &mut String); fn related(&self) -> Option<Span> { None } }`
- `pub struct Diagnostic<K> { pub span: Span, pub kind: K }`, with
  `code()`, `severity()` and `render(src) -> String` delegating to `K`.
  It is generic over the two phases' kinds only, so it is compiled
  twice.
- `text`: `quoted`, `slice`, `push_decimal`, and `push_char_debug` (the
  `{:?}` rule for a char, `"` unescaped).
- `Span` moves to `jobo-diag`. `jobo-syntax` re-exports it, so paths
  keep working.
- `jobo_sema::Analysis` gains `warnings()` and `errors()` by severity.
  `lines()` also returns the severity. The CLI prints
  `warning[code]` / `error[code]`. `FrontEndChecker` returns verdict
  `Warning` and the warning codes.

- [ ] **Step 1:** Test first that nothing changes. `jobo-syntax`'s
  `tests/messages.rs` and every `jobo-sema` test stay as they are, with
  the import paths updated. Add a `jobo-diag` unit test for
  `push_char_debug` (`'"'` unescaped, `'\''` escaped). The first
  warning's test comes with Task 3 (`constant_saturation`).
- [ ] **Step 2:** Run. Expected: FAIL (crate missing).
- [ ] **Step 3:** Implement and move the helpers.
- [ ] **Step 4:** `cargo test --workspace`, both clippy runs, and the
  conformance run (38/0/16). Expected: unchanged.
- [ ] **Step 5:** Commit `refactor(diag): a shared diagnostics crate, with severity`.

### Task 2: Effects (Rules 6.1–6.5, 6.9, 7.14)

**Files:** Create `crates/jobo-sema/src/effects.rs`. Test:
`tests/effects.rs`.

**Interfaces:**
- `pub(crate) struct Effects { kinds: u8 /* bit per Rule 6.1 kind */, params: Vec<LocalId> /* behavior and function parameters, Rule 6.3 */ }`
  with union and subset.
- `fn effects_of_decl(d) -> Effects`: the written list if any, else the
  inferred one (Rule 7.14). It is computed on demand and memoized, like
  `decl_ty`.
- `fn behavior_value_effects(e) -> Effects` follows Rule 6.2's bullets:
  argument substitution, `await, claim` for output items, `system` for
  `bootloader`/`reset`.
- `DiagKind`:
  - `UnknownEffect` (Rule 6.1)
  - `EffectNotListed { kind or param }` (Rule 6.4)
  - `EffectNotAllowedHere { where: Function | Keymap | Binding }` (Rule 6.5)
  - `AfterBootloader` (Rule 6.9: a statement after it in its block)

- [ ] **Step 1:** Tests:
  - TVs 6.1, 6.4, 6.9, 6.10, 6.13, 6.14, 6.15, 6.18, 6.19, 6.20, 7.6,
    with `state`-free variants where the vector uses state (6.2 with
    `host` instead of `reads`; 6.6 and 6.8 likewise).
  - Review Focus 4 and 5.
  - A keymap entry calling a function `involves host` gives
    `effect_not_allowed_here` (Rule 6.5).
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. The parser already keeps `effects:
  Option<Vec<Name>>`. Behavior and function parameters resolve through
  the parameter scope.
- [ ] **Step 4:** Run. Expected: PASS. Workspace green.
- [ ] **Step 5:** Commit `feat(sema): effects (Rules 6.1–6.5, 6.9, 7.14)`.

### Task 3: Compile-time evaluation (Rules 7.8–7.10, 3.12)

**Files:** Create `crates/jobo-sema/src/eval.rs`. Test: `tests/eval.rs`.

**Interfaces:**
- `pub(crate) enum Value { Int(i32), Duration(u64), Bool(bool), Unit, HostKey(u16), Modifier(u8), Consumer(u8), HostLed(u8), KeyIntent { key: Option<u16>, add: u8, suppress: u8 }, Output(..), Variant(TypeId, u32, Vec<Value>), Record(TypeId, Vec<Value>), Set(Vec<Value>), Option(Option<Box<Value>>), Key(KeysetId, u32), Source(..), Behavior /* structure only */, NotConstant }`
- `fn eval(e, env) -> Value`, plus a flag set when an operation saturates.
- Contexts evaluated: constants' right-hand sides; arguments of
  compile-time parameters (`const` marked, or unmarked and required as a
  divisor, Rule 7.10); and parameter-free compile-time-evaluable
  expressions in keymap entries and elsewhere.
- `DiagKind`:
  - `DivisorNotConstant` and `DivisionByZero` (Rule 7.8)
  - `NotCompileTime` (an argument to a marked parameter)
  - `ConstantSaturation` (warning, at the context; Review Focus 2)
  - `IntentConflict` (Rule 3.12: add ∩ suppress ≠ ∅ in a compile-time
    context)
  - `TwoKeys` (Rule 3.12 after #30: a `+` of two key intents that both
    have a key, in a compile-time context)
  - `ConstantCycle` (Rule 7.10)
- **`+` on key intents (Rule 3.12 after #30).** `x + y` combines two
  key intents: the union of the adds, the union of the suppresses, and
  the one key. 3a's typing changes: when either operand is a `HostKey`,
  a `Modifier` or a `KeyIntent`, **both** operands are coercion sites of
  type `KeyIntent` (Rule 7.7), and the result is a `KeyIntent`.
  - The evaluator forms key intents by this rule. At run time (plan 5)
    the right operand's key wins.
  - 3a's `bad_operands` for `LCtrl + LShift + C` disappears.
  - A consumer control with a modifier stays a `type_mismatch`.

- [ ] **Step 1:** Tests:
  - TVs 3.24, 3.25, 3.31, 3.32, 3.33 (`LCtrl + LShift + T` accepted,
    in either grouping), 3.34 (`two_keys`), 7.12, 7.13, 7.16 (warning
    `constant_saturation`), 7.41, 7.50 (warning).
  - `const A = B; const B = A;` gives `constant_cycle`.
  - Review Focus 2.
  - A deep constant chain of 500 does not overflow (Review Focus 1). The
    evaluator is iterative over constants, in the order of a topological
    sort.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. Saturation follows Rules 7.8 and 7.9, with
  `Int.MIN / -1` = `Int.MAX`.
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): compile-time evaluation and saturation (Rules 7.8–7.10, 3.12)`.

### Task 4: Exhaustiveness and unreachable branches (Rule 7.15)

**Files:** Create `crates/jobo-sema/src/patterns.rs`. Test:
`tests/patterns.rs`.

**Interfaces:** `fn check_match(head_ty, branches)` uses the usefulness
algorithm (L. Maranget, "Warnings for pattern matching", JFP 2007) over
the finite constructor sets:

- enumerations: their variants;
- `Bool`: `true` and `false`;
- `Option`: `None` and `Some`;
- `PhysicalKey`: the keyset's keys;
- `InputSource`: `Key(k)` per key, plus the encoder directions;
- `Half`: the halves;
- host keys, modifiers and consumer controls: their tables;
- `Int`, `Duration`: infinite, so a catch-all is needed;
- records: their fields as one constructor.

Guards do not count. Grids count as branches for their cells' keys (Rule
8.3's details are 3c's; here a grid's named cells cover their keys).
`match await` is not checked.

`DiagKind`: `NotExhaustive { missing: … }`, and `Unreachable` as a
warning.

- [ ] **Step 1:** Tests: TVs 7.24, 7.25 (warning `unreachable`), 7.40
  (Review Focus 3), nested `Some(Base)`, and an alternative pattern.
- [ ] **Step 2–4:** Run (FAIL), implement, run (PASS).
- [ ] **Step 5:** Commit `feat(sema): exhaustive matches (Rule 7.15)`.

### Task 5: Loops and calls (Rules 7.16, 5.17)

**Files:** Create `crates/jobo-sema/src/control.rs`. Test:
`tests/control.rs`.

**Checks:**
- **Loops:** a `loop`/`while` must pass through an `await` on every
  iteration (a path search over the body). `for i in a..b` must have
  compile-time-evaluable bounds (Task 3's evaluator).
- **Calls:** no cycle in the call graph of functions (Tarjan's strongly
  connected components), reported at each function in the cycle.
- **Behaviors:** a behavior does not call a behavior except by
  `become`/`tap` (gated). A call of a behavior in statement position is
  an error.
- **Claims across loop iterations (Rule 5.17, last bullet):** a forward
  dataflow over the loop body. The state is the set of claims begun
  and not ended on the path. `end x` removes the claim when `x` is the
  same compile-time value or the same unassigned local.

`DiagKind`: `UnboundedLoop`, `CallCycle`, `BehaviorCall` and
`ClaimAcrossIterations`.

- [ ] **Step 1:** Tests: TVs 7.22, 7.23, 5.27 and 5.28 (with `needs`
  5.11, as in their cases; their tests use `claim`/`end` in place of
  `tap`), 5.38 (`become` replaced by `return`), and Review Focus 1 (a
  200-deep acyclic call chain).
- [ ] **Step 2–4:** Run (FAIL), implement, run (PASS).
- [ ] **Step 5:** Commit `feat(sema): loops, calls and claims across iterations (Rules 7.16, 5.17)`.

### Task 6: Activations (Rules 5.5, 5.14)

**Files:** Create `crates/jobo-sema/src/activation.rs`. Test:
`tests/activation.rs`.

**Checks:**
- **`take` (Rule 5.5):** `take` only in a wait branch whose outcome is a
  press.
- **Lingering behaviors (Rule 5.14):** an abstract interpretation over
  each behavior the keymap can start (directly, or through a base block
  or a keymap expression). The state per program point is `Held`,
  `Released` or `TakenPress`. `release(self)` delivered moves `Held` to
  `Released`. In `Released`, every wait must have a `press(self)`
  outcome whose branch takes it (`take`) or finishes. Taking moves to
  `TakenPress` until its release.

`DiagKind`: `TakeNotPress`, and `LingeringWithoutPress` at the wait.

- [ ] **Step 1:** Tests: TVs 5.26 (accepted, and its variant without the
  inner arm: error), 5.31 (`tap A` replaced by `claim A`), 5.32.
- [ ] **Step 2–4:** Run (FAIL), implement, run (PASS).
- [ ] **Step 5:** Commit `feat(sema): taking presses and lingering behaviors (Rules 5.5, 5.14)`.

### Task 7: Conformance cases

- [ ] **Step 1:** Write the case files for the 41 vectors listed in
  "Review Focus" and Tasks 2–6:
  - **ch. 3:** 3.24, 3.25, 3.31, 3.32, 3.33, 3.34
  - **ch. 5:** 5.26, 5.27, 5.28, 5.31, 5.32, 5.38
  - **ch. 6:** 6.1–6.6, 6.8–6.10, 6.13–6.15, 6.18–6.20
  - **ch. 7:** 7.5, 7.6, 7.12, 7.13, 7.16, 7.18, 7.20, 7.22–7.25, 7.40,
    7.41, 7.50

  Use the 3a template. Mark errors with `//~ error`, list warnings in
  `warnings = [...]`, and add `needs` where the complete program uses a
  later rule: state → 3.6, `tap` → 5.11, `become` → 5.10, `export` →
  10.4, function values → 9.6.
- [ ] **Step 2:** Add the 3b rules to `implemented.toml`: 3.12; 5.1–5.5,
  5.9, 5.12, 5.14, 5.17, 5.18; 6.1–6.5, 6.8, 6.9; 7.8–7.10, 7.13–7.16,
  7.20. Update `pending.toml`.
- [ ] **Step 3:** Run conformance and drift. Expected: no failure, 0
  drifts.
- [ ] **Step 4:** Commit `test(conformance): cases for effects and static checks`.
