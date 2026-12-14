# Milestone 2, Plan 3d: Types across modules and the library's tap-hold — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a program imports `std.tap_hold` and `std.behaviors` and uses `tap_or_hold`, the decision functions, `linger` and the types `Observation`, `Verdict` and `Hand`. `jobo check` types these uses, and `jobo run` runs them. The cases of TVs 9.6–9.27, 9.36 and 9.38 pass.

**Architecture:**
- Imported modules are checked first, in import order (Rules 7.6, 10.13). Each module is checked against the results of the modules it imports.
- A module that is not the entry module has an opaque program keyset (Rule 10.8). `InputSource`, `PhysicalKey` and `Half` exist there, with `Key(k)`, but without key names.
- A module refers to a type of an imported module through a **mirror**: an entry in its own type table that links to the declaring module's type (owner's choice, 2026-12-14). One mirror exists per declaring type in each module. The passes that read the type table work unchanged.
- An imported signature is the declaring module's typed signature, translated into the importer's types. The opaque program types become the entry's program keyset types. The plan 3c gate on signatures goes away.
- Lowering numbers user types per declaring type, program-wide. A library's anonymous functions are numbered like the entry's.

**Tech Stack:** Rust (`jobo-sema`, `jobo-interp` tests), conformance files.

**Roadmap:** `docs/superpowers/plans/2026-12-12-milestone-2-roadmap.md`, row "3+. Tap-hold". The owner split the roadmap's third plan into 3a–3d. This plan is the last.

**Spec:** `docs/spec/`:
- Rules 9.5 (decision functions), 9.6 (`tap_or_hold`) and 9.7 (`linger`).
- Rule 10.8 (the program's types in other modules).
- Rules 10.3 and 10.5 (imports, names across modules).
- Rule 7.17 (a variant name is usable when exactly one type in scope has it).
- Rules 7.6 and 10.13 (a module is checked after the modules it imports).

## Why this plan exists

Plan 3c left out every imported declaration whose signature the entry module cannot type: library types (`Observation`, `Verdict`, `Hand`) and keyset types (`InputSource`, `PhysicalKey`). That leaves out `tap_or_hold`, `chordal`, `by_term` and the other decision functions.

Behind that gate are four gaps:
1. **Imported types cannot be referred to.** A type imported by name is `Entity::Imported`, which the type lowerer reports as `unknown_name`.
2. **Imported signatures are re-lowered from their written types with built-in types only** (`types::lower_builtin`).
3. **A library module has no `InputSource`.** Its `program_keyset` is `None`, so `self` and `Key(k)` in `tap_or_hold` and `chordal` are errors. A unit's errors fail its callables.
4. **Lowering writes each module's own type numbers into the IR** (`t.0`). Type 0 of the entry module and type 0 of `std.tap_hold` collide.

Imported modules are also checked after the entry module (`units::load` runs after `Checked::new`), so the entry module cannot use their results.

## Decisions made while planning (for the owner's review)

- **Mirrors (owner's choice).**
  - `UserType` gains `origin: Option<Origin>`, with `Origin { unit: UnitId, ty: TypeId }`. `origin` names the declaring module and the type's number there. A mirror of a mirror points to the declaring type, never to another mirror.
  - A module makes one mirror per declaring type it can reach:
    - every type exported by a module it imports;
    - every type that appears in an exported signature or in another mirrored type's parts, followed to a fixed point.
  - A mirror's `TypeDef` (variant values, fields) is the declaring type's, translated.
- **Names of mirrored types.**
  - A type imported by name (form 2) is `Entity::Type(mirror)`, and its variants enter `table.variants`.
  - `m.T` (form 1) is `Entity::Type(mirror)` through `qualified`. Its variants are written `m.T.V` (`qualified` on the type), and are not added unqualified.
  - A mirror reached only through a signature adds no name. Rule 7.17 counts "types in scope", and such a type is not in scope.
  - Cost if wrong: a program that writes `Held` after importing only `tap_or_hold` is rejected. Allowing it later changes no accepted program.
- **The opaque program keyset.**
  - A module that is not the entry module gets `program_keyset = Some(k)`, where `k` is a `KeysetInfo` with `opaque: true` and no keys, encoders, indicators or halves. Its `decl` is unused.
  - The patterns check treats a `match` on an opaque keyset's types as exhaustive only with a branch that matches any value (Rule 10.8). A `grid` on it reports `unknown_name` at the grid, as if no layout existed.
  - Rule 10.8's program-level errors (`half` on the program's types, widening and narrowing for an unrelated keyset) stay unimplemented, as today.
- **Translating a type into another module.** `Ty::Enum(t)` and `Ty::Record(t)` become the importer's mirror of `t`'s origin. `Ty::PhysicalKey`, `InputSource` and `Half` of the declaring module's opaque keyset become the importer's program keyset's, or `Ty::Error` when the importer has none. An entry module without `main` has no program keyset, and its diagnostics already stop there.
- **Order of checking.**
  - `units::load` runs before the entry module is checked, starting from the entry module's import list. It visits modules depth first and checks each module after the modules it imports.
  - Why:
    - **The importer needs the imported module's results.** A mirror's parts, an imported signature and an imported constant's value are what checking the imported module found. Today the entry module re-lowers written types with built-in types only, and it cannot do more: a written type in another module means what that module's own names say (its `Observation` is its declaration, not the importer's). Only that module's table resolves it.
    - **The specification assumes this order.** Rule 10.3: "the modules of a program can be ordered so that every module comes after the modules it imports (Rule 10.13), and each module can be type-checked after them (Rule 7.6)". Rule 7.6 types an exported declaration from its written signature, so its importers can rely on it.
    - **The order is Rule 10.13's module order.** It lists each module's imports first, in the order they are written, then the module itself. Depth first, in the order the imports are written, gives exactly that list. Residents and output mappings (later plans) start and apply in that order, so `Units::list` can serve them without a second ordering.
    - **Guarded parameters become exact** (below). They are a result of checking the imported module, like the types.
    - Alternative considered: keep checking the entry module first, and type imported signatures lazily by checking the imported module on first use. The entry module's names are resolved before its bodies are typed, so its mirrors would be made in the middle of typing, and the guarded maps would still come late. That splits one order into two for no gain.
  - A module on an import cycle is checked without the module that closes the cycle. That import is treated as unknown inside the unit, and the unit's errors stay hidden (Rule 9.1). The cycle error itself is Rule 10.3's and comes with user modules (Rule 10.2, later). Cost if wrong: none for `std`, which has no cycle.
  - Each module is parsed once. The units own the trees, and a module table's `imported` list refers to them.
- **Guarded parameters across libraries become exact.** A unit is checked with its imports' `guarded` maps. The conservative rule from plan 3c (every function-typed parameter counts as guarded) is removed.
- **Imported constants of user types.** Their compile-time values (`eval::Value::Variant`, `Record`) are translated into the importer's mirrors where `eval` reads them.
- **IR type numbers.** The entry module's types take `0..n`, then each unit's own types follow, in unit order. A mirror takes the number of its origin. `lower::Names` gains the numbering, and every `t.0` written into the IR goes through it.
- **A library's anonymous functions** are numbered after the entry module's, in unit order, and lowered. `Index.anons` is keyed by `(Option<UnitId>, u32)`. Today it is keyed by span start alone, which collides across modules. `std` has none today. Cost: none.
- **Conformance case fixes.**
  - TVs 3.2, 4.18, 4.19 and 8.1 use the simple `tap_or_hold(tap:, hold:, term:)` of ch. 5's Examples. Ch. 3's vocabulary says so.
  - Their cases import the library's, which needs `decide`, and list `needs = ["9.6"]`. They are rewritten to declare ch. 5's behavior and to drop the import and the `needs`. TV 5.7's new case does the same.
- **Open issue #63** (timers blocked behind an activation, against the made-up release of `become tap`) may decide a case's output order. If a chapter 9 case fails on that order, execution stops and asks the owner.
- **No specification change.**

## Global Constraints

- Compiler crates (`jobo-sema`, `jobo-ir`, `jobo-interp`): no `format!`, `write!`, print macros or `to_string` outside tests. No threads, files or clocks. They build for `wasm32-unknown-unknown`.
- A generic helper called with several closures takes `&mut dyn FnMut` or `&dyn Fn`.
- Diagnostics are data: a `DiagKind` and one renderer, `push_str` only.
- Each commit ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Stage by path.
- Conformance cases outside chapter 9 use no names from `std` (`docs/spec/README.md`).

## Review Focus

1. **One library type reached two ways is one type.** `import std.tap_hold.{Verdict, first_decided}` and `fn v() -> Verdict { first_decided(Tapped, Undecided); }` is accepted. The mirror made from the signature and the one made from the import are the same. Test: Task 2.
2. **A library type that carries the program's types.** In the entry module, `match o { OtherPressed(Key(K1)) => Held; _ => Undecided; }` on `Observation` types `K1` as the entry's key and checks exhaustiveness. Test: Task 2.
3. **A value built in one module and compared in another.** TV 9.16's `always_hold` returns the entry's `Held`, which `tap_or_hold` compares with its own `Held`. At run time the two must be equal. Tests: Task 3 (`a_verdict_from_the_entry_is_the_librarys`), Task 4 (TV 9.16).
4. **A library `match` on `InputSource` without a branch for any value** is an error in that unit. The declaration fails where it is used: `left_out` at the use, no panic. Test: Task 1.
5. **No program keyset in the importer.** A snippet without `main` that imports `tap_or_hold` and calls it does not panic, and gives only the diagnostics it gives today for missing hardware. Test: Task 2.

---

### Task 1: Libraries are checked first, with the program's types

**Files:**
- Modify: `crates/jobo-sema/src/{lib.rs,units.rs,modules.rs}`, `src/names/{mod.rs,keyset.rs}`, `src/patterns.rs`
- Test: `crates/jobo-sema/src/units.rs` (unit tests), `crates/jobo-sema/tests/library.rs`

**Interfaces:**
- Produces:
  - `units::load(imports: &[ast::Import], loader: &dyn Loader) -> Units`: units in dependency order, each module parsed once.
  - `Checked::new(module, imported: bool, units: &Units, loader, errors)`.
  - `KeysetInfo.opaque: bool`.
  - `ModuleTable.imported[m]` gives the module's `UnitId` (`unit: Option<UnitId>`, `None` for a module that failed to load or closes a cycle).

- [ ] **Step 1: Write the failing tests.**
  - In `units.rs`:
    - `imports_come_first`: entry imports `std.a`, which imports `std.b`. `paths` gives `[std.b, std.a]`.
    - `a_library_has_the_programs_input_source`: `std.a` is `export behavior b() involves await { match await { release(self) => (); }; }` together with `export fn k(s: InputSource) -> Bool { match s { Key(_) => true; _ => false; }; }`. The unit has no errors.
    - `a_library_names_no_key`: `export fn k(s: InputSource) -> Bool { s == Key(K0); }` gives `unknown_name` in the unit's errors.
    - `a_library_match_needs_a_catch_all`: `match s { Key(_) => true; }` gives `non_exhaustive` in the unit's errors.
  - In `tests/library.rs`:
    - `a_failing_library_declaration_is_left_out_at_its_use`: Review Focus 4. The entry calls the function of `a_library_match_needs_a_catch_all` from a keymap. The result is `left_out` at the call, and the program has no other errors.
    - `guards_pass_through_two_libraries`: `std.b` exports `behavior g(test p: (HostKey) -> Bool) involves await, p { match await { press(other _) if p(A) => (); }; }`, and `std.a` exports `behavior f(test p: (HostKey) -> Bool) involves await, p { become g(test: p); }`. In the entry, `K0 => f(test: noting)`, where `noting` writes a state. This gives `effect_not_allowed_here` at the argument.
    - `a_library_may_pass_a_writing_function_to_an_unguarded_parameter`: `std.b` exports `fn apply(f: (Int) -> Int, x: Int) -> Int involves f { f(x); }`. `std.a` calls it with its own function outside any guard. The unit has no errors. (Plan 3c's conservative rule rejected this.)
- [ ] **Step 2:** Run `cargo test -p jobo-sema units:: --test library`. Expected: failures (order `[std.a, std.b]`, `unknown_name` for `InputSource`).
- [ ] **Step 3:** Implement.
  - `units::load` walks the imports depth first. Each `Unit` keeps the `Imported` it parsed.
  - `names::import` takes the module from `units` instead of calling `modules::load` again.
  - `analyze` loads the units before `Checked::new` of the entry module, and passes them to the effects check through the `guarded` closure (it already exists). Each unit's effects check gets a closure over the units checked before it.
  - In `names::resolve`, a module with `imported == true` gets the opaque keyset as its program keyset.
  - In `patterns.rs`, a source or key type of an opaque keyset has no enumerable constructors, so only a catch-all covers it. `grid_keys` returns `None` for it after reporting.
- [ ] **Step 4:** Run `cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(sema): imported modules are checked first, against the program's types`.

### Task 2: Types across modules

**Files:**
- Modify: `crates/jobo-sema/src/names/mod.rs`, `src/types/{mod.rs,decls.rs}`, `src/infer/expr.rs`, `src/eval.rs`
- Create: `crates/jobo-sema/src/types/import.rs` (mirrors, and the translation of a unit's types)
- Test: `crates/jobo-sema/tests/library.rs`, `crates/jobo-sema/tests/tap_hold.rs` (new, which loads the real `std/tap_hold.jobo` and `std/behaviors.jobo` with `include_str!`)

**Interfaces:**
- Consumes: Task 1's `Units` in `Checked::new`.
- Produces:
  - `UserType.origin: Option<Origin>`, with `Origin { unit: UnitId, ty: TypeId }`.
  - `ModuleTable.mirrors: HashMap<Origin, TypeId>`.
  - `types::import::translate(units, unit: UnitId, ty: TyId, table: &ModuleTable, types: &mut Types) -> TyId`.
  - `typed.imported` holds the translated signatures, as today.
  - Removed: `types::{typeable, signature_is_typeable, lower_builtin}`, and the untypeable branch of `ModuleTable::qualified`.

- [ ] **Step 1: Write the failing tests.**
  - In `tests/library.rs`, with modules given as text:
    - `an_imported_type_and_its_variants`: `std.m` exports `type V = X | Y;` and `fn f(v: V) -> Bool { v == X; }`. The entry imports `{V, f}` and writes `const B = f(Y);`. It is accepted.
    - `a_type_reached_two_ways_is_one`: Review Focus 1, with `std.m` holding `Verdict` and `first_decided` as in Rule 9.5.
    - `a_variant_needs_its_type_in_scope`: the entry imports only `{f}` and writes `f(Y)`. This gives `unknown_name` at `Y`.
    - `a_variant_through_a_module`: `import std.m;` and `m.f(m.V.Y)`. It is accepted.
    - `an_imported_type_mismatch`: `std.m` also exports `type W = Z;`. `f(Z)` gives `type_mismatch`.
    - `an_imported_enum_must_be_covered`: in the entry, `match v { X => 1; }` gives `non_exhaustive`.
    - `an_imported_constant_of_a_library_type`: `std.m` exports `const D: V = Y;`. `const B = f(D);` is accepted. Task 3 runs it.
    - Update plan 3c's gate tests:
      - `an_import_whose_signature_names_a_library_type_is_left_out` and `…_input_source_is_left_out` are renamed to `…_is_usable` and expect `[]`.
  - In `tests/tap_hold.rs`, with `std.tap_hold` and `std.behaviors` from `std/`:
    - `a_tap_or_hold_key`: `K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: by_term)` is accepted.
    - `home_row_types`: Rule 9.5's `home_row`, with `hand` as a `match` on keys giving `LeftHand` and `RightHand`, is accepted.
    - `observation_carries_the_program_input_source`: Review Focus 2.
    - `a_decision_function_that_writes`: TV 9.19 gives `effect_not_allowed_here` on the keymap line.
    - `a_decision_function_of_the_wrong_type`: TV 9.20 gives `type_mismatch`.
    - `a_behavior_as_now`: TV 9.27 gives `type_mismatch`.
    - `linger_steps`: the tap dance of ch. 9's Examples, with `toggle` replaced by `noop()`, is accepted.
    - `no_program_keyset`: Review Focus 5. A module without `main` gives the same codes as without the import, and does not panic.
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test library --test tap_hold`. Expected: failures (`left_out`, `unknown_name`).
- [ ] **Step 3:** Implement `types/import.rs`.
  - Mirrors are made at name resolution. `names::resolve` adds the mirrors of every imported unit's exported types, and of the types their parts and the exported signatures reach. It follows the unit's own mirrors to their origins.
  - `types::lower_all` fills each mirror's `TypeDef` by translation.
  - `infer`: `imported_signature` translates the unit's `DeclTy` (`unit.checked.typed.decls[item]`), and an imported constant's type its declared type.
  - `eval`: an imported constant's value is translated by mapping each `Variant`/`Record` type through `mirrors`.
- [ ] **Step 4:** Run `cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(sema): types cross modules through mirrors`.

### Task 3: Lowering across modules

**Files:**
- Modify: `crates/jobo-sema/src/lower/{mod.rs,expr.rs,reach.rs}`
- Test: `crates/jobo-interp/tests/tap_hold.rs` (new; from source, with `std/` through `include_str!`, like `tests/functions.rs`'s `from_source`)

**Interfaces:**
- Consumes: Task 2.
- Produces:
  - `Names::type_number(t: TypeId) -> u32`, program-wide.
  - `Index.anons: HashMap<(Option<UnitId>, u32), u32>`.

- [ ] **Step 1: Write the failing tests.**
  - `a_tap`: TV 9.7's run gives `kb{A}`, `kb{}` at 100.
  - `a_hold_on_another_press`: TV 9.10's run.
  - `a_verdict_from_the_entry_is_the_librarys`: Review Focus 3, with TV 9.16's run.
  - `types_of_two_modules_do_not_collide`: the entry declares `type Mine = P | Q;` before anything else and uses it in a keymap condition, together with `th(by_term)`. TV 9.7's run still gives `kb{A}`, `kb{}`.
  - `a_linger_tap_dance`: TV 9.22's two runs.
  - `an_imported_constant_of_a_library_type_runs`: Task 2's `std.m`, with `K0 => if f(D) { A; } else { B; }`. A press and a release give `kb{B}`, `kb{}`. `f(D)` is false, since `D` is `Y`.
  - `a_library_anonymous_function_runs`: a text module `std.m` exports `fn pick() -> (Int) -> Int { fn(x: Int) -> Int { x + 1; }; }`, with a call that decides a keymap entry. Press and release give the expected key.
- [ ] **Step 2:** Run `cargo test -p jobo-interp --test tap_hold`. Expected: failures (`ir` is `None`, or wrong outputs).
- [ ] **Step 3:** Implement.
  - `type_number`: the entry module's own types first, then each unit's own types in unit order. A mirror takes its origin's number.
  - Use it in place of every `t.0` written into the IR, in `lower/expr.rs` and in `value()`.
  - Number a library's anonymous functions in `lower::lower` after the entry module's, for the reached callables, and lower them with their unit's `Names`.
- [ ] **Step 4:** Run `cargo test -p jobo-interp && cargo test -p jobo-sema`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(sema): library types and anonymous functions are lowered program-wide`.

### Task 4: Conformance

**Files:**
- Modify:
  - `conformance/ch03/tv-3-02.{toml,jobo}`, `conformance/ch04/tv-4-18.{toml,jobo}`, `conformance/ch04/tv-4-19.{toml,jobo}`, `conformance/ch08/tv-8-01.{toml,jobo}`: ch. 5's simple tap-hold, without the import and the `needs`.
  - `conformance/ch04/tv-4-20.toml`, `ch07/tv-7-59.toml`, `ch11/tv-11-16.toml`, `ch11/tv-11-27.toml`: drop `9.6` from `needs`.
  - `conformance/pending.toml`, `conformance/implemented.toml` (add `9.5`, `9.6`, `9.7` with a comment naming this plan).
- Create: the cases for TV 5.7, TVs 9.6–9.27, 9.36 and 9.38.

- [ ] **Step 1:** Write the cases from the vectors and chapter 9's setup paragraph:
  - every key not mentioned is a plain host key (`K1 => B`, …);
  - `hand` gives `LeftHand` for `K0` and `K1`;
  - `th(f)` is `tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: f)`;
  - the owner's Backspace and the tap dance are as in the Examples.

  TV 5.7 declares ch. 5's simple `tap_or_hold`. Remove the added ids from `pending.toml`.
- [ ] **Step 2:** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: `0 drifts`.
- [ ] **Step 3:** Run `cargo run -q -p jobo-cli -- conformance run`. Expected: `total 239 0 19`.
  - The 239 passed are the 210 of before, plus:
    - TVs 3.2, 7.59, 8.1 and 11.16, now runnable;
    - TV 5.7;
    - the 22 vectors 9.6–9.27;
    - TVs 9.36 and 9.38.
  - TVs 4.18–4.20 stay skipped (input boundary).
  - A failing case is a finding: fix the code it points to, not the case. An output order that turns on #63 stops execution for the owner.
- [ ] **Step 4:** Run the full checks:
  - `cargo fmt --all --check`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - the wasm32 clippy of the compiler crates and the runtime;
  - the thumb clippy of the runtime;
  - `cargo test --workspace`.

  Expected: clean.
- [ ] **Step 5:** Commit `test(conformance): the library's tap-hold cases`.
