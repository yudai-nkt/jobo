# Library functions at compile time and through constants — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** fix #69 and #70.
- A pure function of an imported module is evaluated at compile time like one of the module's own (Rule 7.10). This holds whether it is called directly or through a constant that holds it.
- A library constant that holds a function, named or anonymous, can be used by the library's declarations, and runs.

**Architecture:**
- **Program-wide function identity.** The evaluator names a function by its declaring module and item, `FnId { unit: Option<UnitId>, item: u32 }`, where `None` is the entry module. An anonymous function is named by its module and its span's start. This is what mirrors did for types (plan 3d).
- **Evaluation in the declaring module.** The evaluator switches to the declaring module to evaluate a call: that module's program, constants, effect lists and anonymous functions. Arguments and the result are translated at the module boundary, in both directions.
- **Units keep their effect lists.** Lowering numbers a function held in a reached constant (a library's, or the entry module's) like a reached callable.

**Tech Stack:** Rust (`jobo-sema`; tests in `jobo-sema` and `jobo-interp`).

**Spec:** `docs/spec/`. Rule 7.10: a constant's value, and the arguments of compile-time parameters, divisors and loop bounds, are computed at compile time; a call of a pure function is compile-time. Rule 7.13: function values. Rule 10.8: the program's types in other modules. Rule 9.1: the standard library is trusted.

**Issues:** #69 (a constant that calls a library function is not compile-time), #70 (a library constant holding a function fails at its use).

## Why this plan exists

`eval.rs` evaluates within one module.
- A function is `FnRef::Decl(DeclId)` of this module, or `FnRef::Imported(m, i)`. The latter is numbered relative to the importer's table, and is never called.
- So the same pure expression is compile-time in the entry module but not when it goes through a library function.
  - Example: `const V: Verdict = first_decided(Undecided, Held);` cannot be used where Rule 7.10 needs a compile-time value.
  - Through a constant, `const F = first_decided; … F(a, b)` is evaluated at run time.

`lower/reach.rs` reaches library callables only through the names in other callables' bodies. A function held in a library constant, or an anonymous function in its initializer, gets no number. So its value fails to lower, and the callable that uses it fails with `left_out`.

## Decisions made while planning (for the owner's review)

- **`FnRef` becomes program-wide.**
  - `FnRef::Decl(FnId)`, with `FnId { unit: Option<UnitId>, item: u32 }`, and `FnRef::Anon { unit: Option<UnitId>, start: u32 }`. `FnRef::Imported` is removed.
  - Each module's evaluation knows its own `UnitId`: `eval::check` takes `here: Option<UnitId>`, which `units::visit` knows before it pushes the unit.
  - A value of `FnRef` means the same function in every module, so it is not translated.
- **Units keep `lists: effects::Lists`** in place of `guarded` alone. Their `guarded` field becomes `lists.guarded`.
- **Evaluation contexts.**
  - The pass builds one `Context` per module it may enter: its own, and each unit's from the unit's view, constants, lists and anonymous functions.
  - The `Machine` holds the current context's index. `call_fn` and `call_anon` switch to the callee's context and back.
  - Fuel, depth and the memo of calls are shared. The memo is keyed by `FnId`.
- **Translation at the boundary, both ways.** A value has a module's numbers in it: the type number of a variant or record, and the keyset of a key or input source. When a call crosses from the caller's module to the callee's, two translations happen:
  - **In:** each argument goes from the caller's numbers to the callee's. Examples:
    - The entry module's `Held` is a variant of its mirror of `Verdict`. In `std.tap_hold` it must be a variant of `Verdict` itself.
    - The entry module's `K0` is a key of the program's keyset. In a library it must be a key of that library's opaque keyset.
  - **Out:** the result goes back from the callee's numbers to the caller's.

  Plan 3d only had the out direction, for an imported constant's value: no call into another module happened at compile time. When a library function calls another library's function, the same two translations happen between those two units.
  - `translate(units, from: Option<UnitId>, to: Option<UnitId>, v)` replaces plan 3d's one-way `translate`, and serves both directions.
  - A user type goes through its origin: the declaring type itself if `to` declares it, else `to`'s mirror of it. If there is none, the value does not cross, and the call is not compile-time.
  - A key or input source of `from`'s program keyset becomes one of `to`'s program keyset, by index. The entry's keyset and a library's opaque keyset carry the same keys (Rule 10.8).
  - A behavior value stays a behavior value. A function value is program-wide, so it stays as it is.
- **Purity across modules.** A call of an imported function is compile-time when its own module's list is pure (`kinds == 0`, no parameters named), as for a local one. This applies in `dep` (Rule 7.10's "depends on run time") as well as in the machine.
  - Plan 3c's rule stands: a function whose list names a function parameter is not compile-time. Cost: `const X = apply(double, 2)` stays run-time, in every module.
- **Where findings go.** A key-intent problem or a saturation found while evaluating another module's function is reported at the call in the module being checked: the context. The other module's text is not this module's. Inside one module, the plan 3c behavior stays (reported at the function).
- **Reach through constants (#70).**
  - A reached callable's references to constants of its own module (`Entity::Const`) are followed into each constant's initializer. The callables it names are reached, and its anonymous functions are numbered and lowered with the callables' (plan 3d's library anonymous functions).
  - The entry module's constants are followed the same way, for the library functions they hold.
  - `value()` lowers `FnRef::Decl(FnId)` through `index.funcs` and `FnRef::Anon { unit, start }` through `index.anons`. It no longer depends on which module's `Names` it is given.
- **No specification change.** Both issues are the spec as written, implemented.

## Global Constraints

- Compiler crates: no `format!`, `write!`, print macros or `to_string` outside tests. No threads, files or clocks. They build for `wasm32-unknown-unknown`.
- A generic helper called with several closures takes `&mut dyn FnMut` or `&dyn Fn`.
- Each commit ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Stage by path.

## Review Focus

1. **A key crosses into a library function at compile time.** `export fn same(a: PhysicalKey, b: PhysicalKey) -> Bool { a == b; }` with `same(K0, K1)` in a compile-time context gives `false`, not "not compile-time". Test: Task 1.
2. **A library function's result of a library type, used in the entry module.** `first_decided(Undecided, Held) == Held` is `true` at compile time, and so is a match on it. Test: Task 1.
3. **The entry module's function passed to a library function that only stores it** (no call: its list names no parameter). The returned value is the entry's function. Calling it at compile time evaluates the entry's body. Test: Task 1 (`a_function_value_comes_back`).
4. **A problem found in a library function is reported in the importer.** A library function that forms a contradictory key intent, called in a constant of the entry module, gives `intent_conflict` on the entry's line, not a span of the library's text. Test: Task 1.
5. **A library constant holding an anonymous function, used by an exported function that the program calls**, runs. Test: Task 2.

---

### Task 1: Library functions evaluated at compile time (#69)

**Files:**
- Modify: `crates/jobo-sema/src/eval.rs`, `src/units.rs`, `src/lib.rs`, `src/lower/expr.rs` (only for the `FnRef` shape)
- Test: `crates/jobo-sema/tests/library.rs`

**Interfaces:**
- Produces:
  - `eval::FnId { unit: Option<UnitId>, item: u32 }`.
  - `eval::FnRef::{Decl(FnId), Anon { unit: Option<UnitId>, start: u32 }}`.
  - `eval::check(p, lists, units, here: Option<UnitId>, out)`.
  - `Unit.lists: effects::Lists`.
  - `eval::translate(units, from: Option<UnitId>, to_table: &ModuleTable, to: Option<UnitId>, v: &Value) -> Option<Value>`.

- [ ] **Step 1: Write the failing tests** in `tests/library.rs`, with a text module and the existing `codes` helper. Each uses a divisor, which must be compile-time (Rule 7.8): `0` gives `division_by_zero`, and a value that is not compile-time gives `divisor_not_constant`.
  - `a_constant_calling_a_library_function_is_compile_time`:
    - With `std.m`'s `Verdict` and `first_decided` (plan 3d's `V` module): `const W: Verdict = first_decided(Undecided, Held);` and `fn g(x: Int) -> Int { x / (if W == Held { 2; } else { 0; }); }` give `[]`.
    - With `Tapped` in place of `Held` in the `if`, they give `["division_by_zero"]`.
  - `a_key_crosses_into_a_library_function`: Review Focus 1. `std.k` exports `same`. `x / (if same(K0, K1) { 0; } else { 2; })` gives `[]`, and `same(K0, K0)` gives `["division_by_zero"]`.
  - `a_library_function_through_a_constant`: `const F: (Verdict, Verdict) -> Verdict = first_decided;` and `x / (if F(Undecided, Held) == Held { 2; } else { 0; })` give `[]`.
  - `a_function_value_comes_back`: Review Focus 3. `std.s` exports `fn keep(f: (Int) -> Int) -> (Int) -> Int { f; }`. With the entry's `fn inc(x: Int) -> Int { x + 1; }`, `x / (keep(inc)(1) - 2)` gives `["division_by_zero"]`.
  - `a_library_problem_is_reported_at_the_call`: Review Focus 4. `std.p` exports a pure function that forms a contradictory key intent, `intent(A, add: #{LShift}, suppress: #{LShift})`. `const I = bad();` gives `intent_conflict`, at a span inside the entry's source.
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test library`. Expected: the new tests fail, with `divisor_not_constant` or with no diagnostic where one is expected.
- [ ] **Step 3:** Implement as decided.
  - In `units::visit`: the unit's id is `UnitId(units.list.len())`. It keeps `lists`, and `guarded_of` reads `lists.guarded`.
  - In `eval`:
    - contexts;
    - `name()` gives `FnRef::Decl(FnId { unit, item })` for `Entity::Fn` and for an imported function;
    - `call()` evaluates a direct call of an imported function through `call_fn` in its unit, with the arguments translated in and the result translated out;
    - `dep` and `is_pure` read the callee's own module's lists.
  - In `lower/expr.rs`, `value()` matches the new `FnRef`. Task 2 makes it program-wide.
- [ ] **Step 4:** Run `cargo test -p jobo-sema && cargo test -p jobo-interp`. Expected: all pass.
- [ ] **Step 5:** Commit `fix(sema): library functions are evaluated at compile time (#69)`.

### Task 2: Functions held in constants reach the lowering (#70)

**Files:**
- Modify: `crates/jobo-sema/src/lower/{reach.rs,mod.rs,expr.rs}`
- Test: `crates/jobo-interp/tests/tap_hold.rs` (its `with_m` helper)

**Interfaces:**
- Consumes: Task 1's `FnRef`.
- Produces: `reach::callees` also follows the constants that a callable refers to. `value()` numbers `FnRef` program-wide.

- [ ] **Step 1: Write the failing tests:**
  - `a_library_constant_holding_a_function_runs`: `std.m` is `fn helper(x: Int) -> Int { x + 1; }\nconst H: (Int) -> Int = helper;\nexport fn use_h(x: Int) -> Int { H(x); }`. `K0 => if m.use_h(1) == 2 { A; } else { B; };` gives `kb{A}`, `kb{}`. The argument is the call's, so the value is not folded at compile time.
  - `a_library_constant_holding_an_anonymous_function_runs`: Review Focus 5, the same with `const F: (Int) -> Int = fn(x: Int) -> Int { x + 2; };` and `m.use_f(1) == 3`.
  - `an_entry_constant_holding_a_library_function_runs`: `const G: (Int) -> Int = m.helper2;`, where `helper2` is exported, and `K0 => if G(1) == 2 { A; } else { B; };`.
- [ ] **Step 2:** Run `cargo test -p jobo-interp --test tap_hold`. Expected: the first two fail with `left_out`. The third may already pass, since the entry module's name reaches `helper2`. If so, say so in the ledger and keep it as a regression test.
- [ ] **Step 3:** Implement as decided. In `lower::lower`, a reached unit's constants contribute their anonymous functions, numbered after those of the reached callables.
- [ ] **Step 4:** Run the full checks:
  - `cargo fmt --all --check`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - the wasm32 clippy of the compiler crates and the runtime, and the thumb clippy of the runtime;
  - `cargo test --workspace`;
  - `cargo run -q -p jobo-cli -- conformance run`, with expected `total 238 0 19`;
  - `cargo run -q -p jobo-cli -- conformance drift`, with expected `0 drifts`.
- [ ] **Step 5:** Commit `fix(sema): functions held in constants reach the lowering (#70)`.
