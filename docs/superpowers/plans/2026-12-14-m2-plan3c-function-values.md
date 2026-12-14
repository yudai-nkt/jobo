# Milestone 2, Plan 3c: Function types and values — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** within the entry module, a program may write function types, pass a function name or an anonymous function as a value, and call through a parameter, local variable or field of function type. `jobo check` reports Rule 7.13's errors, and `jobo run` runs such programs.

**Architecture:**
- The front end stops gating function types, anonymous functions and function names as values in the entry module.
  - Names: anonymous functions are resolved, and a closure is an error.
  - Typing: function names, anonymous functions and calls through values are typed.
  - Effects: a call through a value performs the effects of its candidates, and a guard's read-only rule is checked at each use.
  - Compile-time evaluation knows function values, and rejects a function with compile-time parameters used as a value.
- The IR gains a function value and a call through a value. The interpreter runs them.
- An imported declaration is left out when the entry module cannot type its signature yet: a type declared in the library, or `InputSource`, `PhysicalKey` or `Half`. Plan 3d brings types across modules and lifts this.

**Tech Stack:** Rust (`jobo-sema`, `jobo-ir`, `jobo-interp`), conformance files.

**Roadmap:** `docs/superpowers/plans/2026-12-12-milestone-2-roadmap.md`. The owner split the roadmap's third plan in two on 2026-12-14: plan 3c (this one) and plan 3d (types across modules, `InputSource` in library modules, and the library's `tap_or_hold` and `linger` cases).

**Spec:** `docs/spec/`, Rules 7.13, 6.3 (function-typed parameters in effect lists; no parameter whose function type returns a behavior), 5.3 (a guard only reads, checked at each use for its arguments), 7.10 (compile-time parameters), 7.17 (names inside an anonymous function), 7.18 (no function values in shared state), 7.20 (catalog rows: "a function with compile-time parameters used as a value", "a closure").

## Why this plan exists

`features.rs` reports `left_out` for `Feature::FunctionType`, `Feature::AnonymousFunction` and `Feature::FunctionValue`. Some pieces already exist and wait behind that gate:
- `Ty::Fn` and its unification;
- effect lists that name a function-typed parameter (`Scope::params` already counts `Ty::Fn` through `holds_behavior`);
- `compile_time_state` for a state of compile-time type.

The library's tap-hold (plan 3d) needs all of Rule 7.13. This plan makes it work within one module first, where every type is the module's own.

Conformance: TVs 7.51 and 7.54 become runnable. TV 7.21 is added but stays skipped, because its `when_key` is exported (Rule 10.4 is a later item). TV 6.18 passes today only through `left_out`. After this plan it passes through Rule 6.3's own error.

## Decisions made while planning (for the owner's review)

- **An imported declaration is left out by its signature, not by the features it uses.**
  - The entry module types an imported signature itself (`types::lower_builtin`), and knows only built-in types. A library type (`Observation`, `Verdict`) or a keyset type (`InputSource`) becomes the error type. That type unifies with anything, so a wrong argument would pass silently, and the lowering would mix up the two modules' type numbers.
  - This is the real condition, and it already lets `std.tap_hold.by_term` through today, with error-typed parameters.
  - So the gate becomes: an exported function, behavior or constant whose written types mention anything other than built-in types and function types made of them is `left_out` (`Feature::Imported`) where it is imported or used. Function types themselves are allowed in imported modules.
  - `Feature::FunctionType`, `Feature::AnonymousFunction` and `Feature::FunctionValue` are removed.
  - Effect: `tap_or_hold`, `chordal`, `by_term` and the other decision functions stay left out until plan 3d. `linger` and `noop` stay usable. Plan 3d replaces the condition by typing across modules.
- **IR.** `ir::Value::Function(u32)` is a function by its index in `Program::functions`. `ir::Expr::CallValue { callee: Box<Expr>, args: Vec<Expr> }` calls the function its callee evaluates to. Each anonymous function is lowered to an IR function of its own.
  - The IR does not specialize calls per argument. Rule 7.13 makes every candidate known at compile time, so a back end may specialize later. The interpreter dispatches at run time.
- **Function values at compile time.** `eval::Value::Function(FnRef)` with `enum FnRef { Decl(DeclId), Anon(u32) }`, where `Anon` holds the anonymous function's span start. Constants may hold function values (Rule 7.18 bans them only in shared state). A call through a value is evaluated at compile time when its callee is known.
- **Behavior names are not function values.** Rule 7.13 makes a *function* name a value. A behavior name that is not called is `not_a_value`, as are a base block or keymap name. Rule 6.3 already excludes functions that return behaviors from parameters.
- **Calls through a value take positional arguments only.** A function type has no parameter labels (`(T₁, …, Tₙ) -> T`). A named argument there is `unknown_argument`. Cost if wrong: a program that names arguments through a value is rejected; allowing it later changes no accepted program.
- **An anonymous function is a function.** Its body follows a function's rules: no `await`, no `become`, no `system` (Rule 6.5). Loops need a compile-time bound (Rule 7.16).
  - Its effect list is inferred. Its body's effects count where it is called or passed, not in the declaration that writes it.
- **What counts as a closure** (Rule 7.13, catalog row "one anonymous function"):
  - any name inside the anonymous function that resolves to a parameter or local declared outside it;
  - `self`, since it is the enclosing activation's input source (Rule 7.19 gives it only "in a behavior", and the anonymous function is not one).
  - One `closure` error per anonymous function, at its first such name. Cost if wrong for `self`: a program that the spec meant to accept is rejected; allowing it later changes no accepted program.
- **An anonymous function's parameter named like an enclosing local is `shadowing`** (Rule 7.17: the outer name is still in scope). Rule 7.17 lets shadowing be allowed later.
- **Implicit compile-time parameters count.** An anonymous function, or a named function used as a value, whose parameter is required at compile time gives `compile_time_function_value` at the use. A divisor (Rule 7.8) is one example. This is reported by `eval`, which decides which parameters are compile-time.
- **Guards at each use** (Rule 5.3, catalog: "one wait, at each use for its arguments").
  - Each function and behavior records its **guarded parameters**: those whose effects an operation inside a wait guard performs. This includes passing the parameter on to a guarded parameter of another callable.
  - At each call or behavior value (keymap entries included), the effects of the argument for a guarded parameter must be only `reads`. Otherwise the error is `effect_not_allowed_here` with place `guard`, at the argument.
- **Rule 6.3's excluded parameter.** A parameter whose function type has a result that holds a behavior (`holds_behavior` on the result) is a new error, `function_returns_behavior`. It is reported at the parameter's type.
- **Claims across loop iterations through a value** (Rule 5.17). A call through a value is treated as leaving a claim open when any function used as a value in the module (a named function or an anonymous one) leaves one open. This is sound and coarse. Cost if wrong: a rare false error on a loop without a compile-time bound that calls a function value.
- **Recursion through values** (Rule 7.16). It is caught as it is today: `graph::references` counts every name, so a function that names itself as a value is on a cycle. An anonymous function's own calls are part of its declaration's references. Cost if wrong: a function that only names itself as a value, without any call reaching it, is rejected.
- **No specification change.** Each decision above is a ruling within the spec's text. Any of them can become an issue if the owner wants the spec to say it.

## Global Constraints

- Compiler crates (`jobo-sema`, `jobo-ir`, `jobo-interp`): no `format!`, `write!`, print macros or `to_string` outside tests. No threads, files or clocks. They build for `wasm32-unknown-unknown`.
- A generic helper called with several closures takes `&mut dyn FnMut`.
- Diagnostics are data: one `DiagKind` and one renderer, `push_str` only.
- Spec changes, if any arise, are committed before their implementation.
- Each commit ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Stage by path.
- New conformance cases use no names from `std` (`docs/spec/README.md`).

## Review Focus

1. **A function value chosen at run time.** `let g = if c { f1 } else { f2 }; g(x)` must perform the effects of both, and run either. Tests: Task 3 (effects union), Task 6 (run).
2. **A guarded parameter passed on twice.** Behavior `a(p)` passes `p` to `b`, which calls it in a guard. The keymap gives `a(p: writes_state)`. The error is at the keymap's argument, and neither `a` nor `b` reports one. Test: Task 3.
3. **An anonymous function with a divisor parameter.** `fn(x: Int) -> Int { 10 / x; }` passed as a value gives `compile_time_function_value`, not a crash or `divisor_not_constant` alone. Test: Task 4.
4. **A function value in a record field, called through it.** `s.check(k)` with `s: Rules` and `type Rules = { check: (HostKey) -> Bool }` types, performs the right effects, and runs. Tests: Task 2, Task 6.
5. **`self` or a wait-bound name inside an anonymous function in a behavior** gives `closure`. Test: Task 1.

---

### Task 1: Names: anonymous functions and closures

**Files:**
- Modify: `crates/jobo-sema/src/features.rs`, `src/names/scope.rs`, `src/diag/{mod.rs,render.rs}`
- Create: `crates/jobo-sema/src/closures.rs` (the closure check), registered in `src/lib.rs`'s pass list after typing
- Test: `crates/jobo-sema/tests/functions.rs` (new), `crates/jobo-sema/tests/features.rs`

**Interfaces:**
- Produces: `DiagKind::Closure { function: Span }` (code `closure`), reported at the name. `types::signature_is_typeable(decl: &ast::Decl) -> bool`, which `ModuleTable::qualified` uses to give `Entity::LeftOut`.

- [ ] **Step 1: Write the failing tests** in `tests/functions.rs`, with a `found(src) -> Vec<(u32, &str)>` helper as in `tests/defer.rs`:
  - `a_closure_is_an_error`: TV 7.54's program gives `[(2, "closure")]`.
  - `closures_and_function_values_in_state`: TV 7.21's program, with `when_key` as in TV 7.18 but not exported, gives `closure` on the `equals` line and `compile_time_state` on the `check` line, and nothing on the keymap line.
  - `self_in_an_anonymous_function_is_a_closure`: `behavior b(test p: (InputSource) -> Bool) involves await, p { match await { release(self) => (); }; }` and `keymap keys { K0 => b(test: fn(s) { s == self; }); _ => A; }` gives `closure`. Use a behavior body and an anonymous function inside it, so that `self` is in a behavior.
  - `a_wait_bound_name_is_a_closure`: inside a behavior, `press(other s) => { let f = fn(x: InputSource) -> Bool { x == s; }; … }` gives `closure`.
  - `an_anonymous_parameter_may_not_shadow`: `fn g(x: Int) -> Int { let f = fn(x: Int) -> Int { x; }; x; }` gives `shadowing`.
  - In `tests/features.rs`: remove the two `left_out_at` lines for `(Int) -> Int` and `fn(x: Int)`.
  - In `tests/library.rs`:
    - `an_import_whose_signature_names_a_library_type_is_left_out`: `std.m` exports `type V = X | Y;` and `fn f(v: V) -> Bool { true; }`. `import std.m.{f};` gives `left_out` at the import.
    - `an_import_whose_signature_names_input_source_is_left_out`: the same for `fn g(s: InputSource) -> Bool`.
    - `an_import_with_a_function_type_of_built_in_types_is_usable`: `std.m` exports `fn apply(f: (Int) -> Int, x: Int) -> Int involves f { f(x); }`. The import is accepted (calling it with a function value comes in Task 2).
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test functions --test features`. Expected: failures, mostly `left_out` where the tests expect other codes.
- [ ] **Step 3:** Remove the three function features from `features.rs` (and their renderings). Write `signature_is_typeable`: true when every written parameter, result and constant type is a built-in type, `Set` or `Option` of one, or a function type of such types. In `ModuleTable::qualified`, an exported declaration for which it is false gives `Entity::LeftOut`, as a declaration of a later step does now. In `scope.rs`, resolve an `AnonFn`: a new scope for its parameters (`LocalKind::Param`), then its body. The existing no-shadowing check applies against the enclosing locals.
- [ ] **Step 4:** Write `closures.rs`. For each anonymous function, walk its body. The first `ExprKind::Name` resolving to an `Entity::Local` not declared inside it, or the first `SelfValue`, gives `Closure`. Find "declared inside" from `Resolutions::locals[l].span` within the anonymous function's span. Add the render text ("an anonymous function cannot refer to the parameters and local variables around it").
- [ ] **Step 5:** Run `cargo test -p jobo-sema`. Expected: the Task 1 tests pass. Tests of later tasks that depended on the gate may now fail: fix only those whose expectation was `left_out` for an entry-module construct, by moving them to the expectation of this plan's later task, marked `#[ignore = "plan 3c, Task N"]` until then.
- [ ] **Step 6:** Commit `feat(sema): anonymous functions are resolved; closures are errors`.

### Task 2: Typing function values

**Files:**
- Modify: `crates/jobo-sema/src/infer/{expr.rs,mod.rs,coerce.rs}`, `src/effects.rs` (Rule 6.3's parameter check sits with the effect lists), `src/diag/{mod.rs,render.rs}`
- Test: `crates/jobo-sema/tests/functions.rs`

**Interfaces:**
- Produces: `typed.exprs` gives `Ty::Fn` for a function name used as a value and for an anonymous function. A call whose callee is not a declaration name is typed through the callee's `Ty::Fn`. `DiagKind::FunctionReturnsBehavior` (code `function_returns_behavior`).

- [ ] **Step 1: Write the failing tests:**
  - `a_function_passed_to_a_behavior`: TV 7.18's program without `export` is accepted (`[]`).
  - `a_function_of_the_wrong_type`: passing `fn yes(k: HostKey) -> Int { 1; }` for `test` gives `type_mismatch` on the keymap line.
  - `an_anonymous_function_takes_its_types_from_the_site`: `K0 => when_key(test: fn(x) { x == A; }, key: A, then: B)` is accepted.
  - `a_call_through_a_local`: `fn pick(c: Bool, k: HostKey) -> Bool { let g = if c { is_letter } else { is_digit }; g(k); }` is accepted.
  - `a_call_through_a_field`: `type Rules = { check: (HostKey) -> Bool };` and `fn apply(r: Rules, k: HostKey) -> Bool { r.check(k); }` is accepted.
  - `a_named_argument_through_a_value`: `p(k: A)` inside `when_key` gives `unknown_argument`.
  - `a_behavior_name_is_not_a_value`: `fn f() -> Behavior { let b = when_key; A; }` gives `not_a_value`.
  - `a_parameter_returning_a_behavior`: TV 6.18's program gives `function_returns_behavior` on line 1. Replace the test in `tests/effects.rs` that expected `left_out` there.
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test functions --test effects`. Expected: failures.
- [ ] **Step 3:** In `infer/expr.rs`:
  - A name of `Entity::Fn(d)` used as a value is `Ty::Fn` of its callable signature's parameter types and result. `Entity::Imported` of a function stays `left_out` (plan 3d). A behavior, base block or keymap name is `NotAValue`.
  - An `AnonFn` takes each parameter's written type, or the type an expected `Ty::Fn` at the site gives (`coerce.rs`'s site), or a fresh variable. Its body is typed with its result.
  - In `call`, a callee that resolves to a local, a field, or any expression other than a declaration name is typed as an expression. Its type unified with `Ty::Fn(args, ret)` gives the call's type. Arguments are positional, and a named one is `UnknownArgument`.
- [ ] **Step 4:** In `effects.rs`, at each function and behavior parameter of `Ty::Fn(_, r)` where `p.holds_behavior(r)`, report `FunctionReturnsBehavior` at the parameter's type span.
- [ ] **Step 5:** Run `cargo test -p jobo-sema`. Expected: all pass, except tests marked for later tasks.
- [ ] **Step 6:** Commit `feat(sema): function names, anonymous functions and calls through values are typed`.

### Task 3: Effects of function values; guards at each use

**Files:**
- Modify: `crates/jobo-sema/src/effects.rs`, `src/control.rs` (claims through a value)
- Test: `crates/jobo-sema/tests/functions.rs`

**Interfaces:**
- Consumes: Task 2's types.
- Produces: `Fx` gains `guarded: HashMap<u32, Vec<u32>>`, the guarded parameters of each callable by item. `behavior_value` also answers for function values: a function name gives its list, an anonymous function gives its body's effects, and a local or parameter gives the union of its candidates.

- [ ] **Step 1: Write the failing tests:**
  - `effects_through_a_parameter`: TV 7.18's program without `export`, where `K1`'s argument reads `caps`, is accepted. A `when_key` whose written list omits `p` gives `effect_not_listed` at `p(k)`.
  - `a_call_through_a_local_unites_its_candidates`: Review Focus 1. `fn pick(c: Bool, k: HostKey) -> Bool involves reads` is accepted when one candidate reads. The same function with `involves claim` instead gives `effect_not_listed` (`reads`). A non-exported declaration that writes no list has it inferred (Rule 7.14), so the tests write one.
  - `an_anonymous_function_is_a_function`: `fn(x: Int) -> Int { match await { release(self) => (); }; x; }` gives `effect_not_allowed_here` for `await`.
  - `an_anonymous_functions_effects_count_where_it_is_called`: with `state flag: Bool = false;`, the pure `fn g() -> Int { let f = fn() -> Bool { flag; }; 1; }` never calls `f` and is accepted. `fn h() -> Bool involves claim { let f = fn() -> Bool { flag; }; f(); }`, whose written list lacks `reads`, gives `effect_not_listed` (`reads`) at `f()`. Anonymous functions have no `involves` (their list is inferred).
  - `a_guard_through_a_parameter_is_checked_at_the_use`: a behavior `gate(test p: (HostKey) -> Bool) involves await, p { match await { release(self) if p(A) => (); release(self) => (); }; }` and a keymap entry passing a function that writes state give `effect_not_allowed_here` (place guard) on the keymap line, and nothing in `gate`.
  - `a_guarded_parameter_passed_on`: Review Focus 2.
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test functions`. Expected: failures.
- [ ] **Step 3:** In `perform`, skip the bodies of anonymous functions. Check each anonymous function's body as a function body, the way `callable` checks one with an inferred list, keyed by its span. A `Call` whose callee is not a declaration name performs `behavior_value(callee)`. Extend `behavior_value` for `Entity::Fn`, `AnonFn` and calls through values.
- [ ] **Step 4:** Record guarded parameters: after `perform`, every op inside a wait guard contributes its `fx.params`. A call or behavior value inside the declaration that passes parameter `q` as the argument of a guarded parameter of its callee makes `q` guarded. At every call and behavior value in the module, check the arguments of the callee's guarded parameters.
- [ ] **Step 5:** In `control.rs`'s `Claims::expr`, treat a call through a value as described under "Decisions".
- [ ] **Step 6:** Run `cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 7:** Commit `feat(sema): effects through function values; guards checked at each use`.

### Task 4: Compile-time evaluation of function values

**Files:**
- Modify: `crates/jobo-sema/src/eval.rs`, `src/diag/{mod.rs,render.rs}`
- Test: `crates/jobo-sema/tests/functions.rs`, `crates/jobo-sema/tests/eval.rs`

**Interfaces:**
- Produces: `eval::Value::Function(FnRef)`, `pub(crate) enum FnRef { Decl(DeclId), Anon(u32) }`. `DiagKind::CompileTimeFunctionValue` (code `compile_time_function_value`).

- [ ] **Step 1: Write the failing tests:**
  - `a_function_with_a_compile_time_parameter_as_a_value`: TV 7.51 gives `compile_time_function_value` on line 2.
  - `an_anonymous_function_with_a_divisor_parameter`: Review Focus 3, `compile_time_function_value` at the anonymous function.
  - In `tests/eval.rs`, `a_constant_holds_a_function`: `const F: (Int) -> Int = double; const X = F(4);` is accepted, and `X` evaluates to 8 (assert through a divisor `10 / (X - 8)`, which gives `division_by_zero`, as the existing eval tests do).
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test functions --test eval`. Expected: failures.
- [ ] **Step 3:** Evaluate a function name to `Value::Function(FnRef::Decl)` and an anonymous function to `FnRef::Anon(span.start)`. A call whose callee evaluates to a function value calls it like a named call. The dependency analysis (`Dep`) treats a function value as `Const`. Where a function value is formed, report `CompileTimeFunctionValue` if its function has a compile-time parameter, marked or implicit.
- [ ] **Step 4:** Run `cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(sema): function values at compile time; functions with compile-time parameters are not values`.

### Task 5: IR and interpreter

**Files:**
- Modify: `crates/jobo-ir/src/{value.rs,expr.rs}`, `crates/jobo-interp/src/eval.rs`
- Test: `crates/jobo-interp/tests/functions.rs`

**Interfaces:**
- Produces: `ir::Value::Function(u32)`, `ir::Expr::CallValue { callee: Box<Expr>, args: Vec<Expr> }`.

- [ ] **Step 1: Write the failing test** `a_call_through_a_value` in `tests/functions.rs`. It is IR-level, like the existing ones: function 1 doubles its parameter, and function 0 calls `CallValue` on `Expr::Const(Value::Function(1))` with argument 21. The result is `Value::Int(42)`. Add `a_value_passed_as_an_argument`: function 2 takes a function value and calls it.
- [ ] **Step 2:** Run `cargo test -p jobo-interp --test functions`. Expected: compile errors (no such variant).
- [ ] **Step 3:** Add the variants and evaluate `CallValue`: evaluate the callee, which must be `Value::Function(f)`; anything else is ill-formed IR, reported as the interpreter's existing fault for ill-formed IR. Then call `f` as `Expr::Call` does.
- [ ] **Step 4:** Run `cargo test -p jobo-interp`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(ir): function values and calls through them`.

### Task 6: Lowering, and programs that run

**Files:**
- Modify: `crates/jobo-sema/src/lower/{mod.rs,expr.rs,behavior.rs}`
- Test: `crates/jobo-interp/tests/functions.rs` (`mod from_source`, like `tests/state.rs`)

**Interfaces:**
- Consumes: Tasks 2, 4 and 5.
- Produces: every anonymous function of a checked entry declaration is numbered among `index.funcs` after the named ones, in source order (`Lx` maps its span start to its number).

- [ ] **Step 1: Write the failing tests**, from source, with `when_key` as in TV 7.18 without `export`:
  - `a_named_function_decides`: `K0 => when_key(test: is_letter, key: A, then: B)`. Press and release `K0`: `kb{B}`, `kb{}`.
  - `an_anonymous_function_decides`: `K0 => when_key(test: fn(x) { x == C; }, key: A, then: B)`. Press and release: `kb{A}`, `kb{}` (a tap of `A`).
  - `a_candidate_chosen_at_run_time`: Review Focus 1, with a state variable choosing the candidate, and two runs giving the two outputs.
  - `a_function_in_a_record_field`: Review Focus 4.
  - `a_constant_holding_a_function`: `const F: (HostKey) -> Bool = is_letter;` used as `when_key(test: F, …)`.
- [ ] **Step 2:** Run `cargo test -p jobo-interp --test functions`. Expected: failures. `ir` is `None`, or lowering reports something not handled.
- [ ] **Step 3:** Lower:
  - a function name to `Const(Value::Function(n))`;
  - an anonymous function to `Const(Value::Function(n))` of its own IR function, whose parameters take slots `0..k` and whose locals follow;
  - a call through a value to `CallValue`;
  - eval's `Value::Function` in constants to `ir::Value::Function`.
- [ ] **Step 4:** Run `cargo test -p jobo-interp && cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(sema): function values are lowered and run`.

### Task 7: Conformance

**Files:**
- Modify: `conformance/pending.toml`, `conformance/implemented.toml` (comment only: 7.13 is now whole), `conformance/ch07/tv-7-18.toml` (`needs` names `9.6`, which the vector does not use)
- Create: cases for TVs 7.21, 7.51 and 7.54

- [ ] **Step 1:** Write the three cases from the vectors, with `//~ error` on each finding's line. Remove `7.21`, `7.51` and `7.54` from `pending.toml`. TV 7.21's `when_key` is exported as TV 7.18 gives it, so its `needs` lists `10.4`.
- [ ] **Step 2:** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: `0 drifts`.
- [ ] **Step 3:** Run `cargo run -q -p jobo-cli -- conformance run`. Expected: `total 210 0 23`, that is 208 + TVs 7.51 and 7.54, plus TV 7.21 skipped. TV 6.18 passes through `function_returns_behavior`. A failing case is a finding: fix the code it points to, not the case.
- [ ] **Step 4:** Run the full checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the wasm32 clippy of the compiler crates and the runtime, the thumb clippy of the runtime, and `cargo test --workspace`. Expected: clean.
- [ ] **Step 5:** Commit `test(conformance): TVs 7.21, 7.51, 7.54 added`.
