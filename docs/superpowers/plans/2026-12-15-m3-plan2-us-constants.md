# Milestone 3, plan 2: host-layout constants — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rule 9.3 is implemented: the cases of TVs 9.3, 9.4, 9.5 and 7.57 pass.

**Architecture:** most of Rule 9.3 works already.
- `std/us.jobo` and `std/jis.jobo` exist, generated from ch. 9's tables and drift-checked (PR #58).
- Imported constants keep the value their own module computed (plan 3d), and key intents run (milestone 1).
- One check is missing: importing by name a declaration that shadows a built-in constant (Rule 7.17).
- So the plan adds that check, then the four cases.

**Tech Stack:** Rust (`jobo-sema`); conformance cases.

**Spec:** `docs/spec/`.
- Rule 9.3: the `us` and `jis` modules.
- Rule 7.17: a declaration that shadows a built-in constant is used qualified from other modules; importing it by name (form 2 of Rule 10.3) is a static error.
- Rule 3.12: a key intent that adds and suppresses one modifier, formed in a compile-time context, is an error.
- TVs 9.3, 9.4, 9.5, 7.57.

## What was found while planning

Each vector's code was run on `main` (04e12f9):
- **TV 9.3** (`K0 => us.Plus`): `jobo run` gives `kb{LShift, Equal}` and `kb{}`, as the table says.
- **TV 9.4** (`jis.Colon`, `jis.Plus`, `LShift` held): `jobo run` with the table's rows as expectations passes.
- **TV 9.5** (`LShift + jis.Colon`): `intent_conflict` at the expression.
- **TV 7.57** (`import std.us.{Comma};`): **accepted**, against Rule 7.17.

So TVs 9.3–9.5 pending was a matter of Rule 9.3 not being in `implemented.toml`, not of code.

## Decisions made while planning (for the owner's review)

- **TV 9.4 (`jis`) is in this plan**, though the roadmap left it out.
  - The roadmap followed `order.md`, which puts `jis` last because of its cost. That cost is gone: the module exists, and the vector passes unchanged.
  - Rule 9.3 covers both modules, so marking it implemented with `jis` left out would be untrue.
  - The roadmap's non-goal line is updated.
  - Cost: none.
- **A new error, `shadowing_import`**, at the name in braces. It applies when the imported declaration's name is a built-in constant's (`builtins::constant(name)` is `Some`).
  - The `us` names it hits are `Minus`, `Equal`, `LeftBracket`, `RightBracket`, `Backslash`, `Semicolon`, `Grave`, `Quote`, `Comma`, `Period` and `Slash`.
  - `import std.us;` with `us.Comma` stays accepted.
- **Variants brought in with an imported type** are not checked here. Rule 7.17's sentence is about importing a declaration by name, and no standard library type has a variant named like a built-in constant. Cost: a future library type with such a variant, imported by name, would bring it in unqualified.
- **The `shadowed_builtin` warning and `@expect(shadowed_builtin)` in `std/us.jobo` and `std/jis.jobo`** come with plan 3a (warnings and warning control). Cost: none until then.
- **No specification change.**

## Global Constraints

- `jobo-sema` does not format: no `format!`, `write!`, print macros or `to_string` outside tests. It is wasm32-friendly.
- Diagnostics are data: a span and a typed `DiagKind`, rendered with `push_str`.

## Review Focus

1. `import std.us.{Exclamation};` (a name that is not a built-in) stays accepted, and the constant works unqualified.
2. `import std.us.{Comma};` gives one error, at `Comma`. Later uses of `Comma` in the module then mean the built-in host key, with no second error.
3. `import std.jis.{Colon};` is accepted: `Colon` is not a built-in constant's name.

---

### Task 1: Importing a shadowing declaration by name is an error

**Files:**
- Modify: `crates/jobo-sema/src/names/mod.rs` (`import`, form 2)
- Modify: `crates/jobo-sema/src/diag/{mod.rs,render.rs}`
- Test: `crates/jobo-sema/tests/names.rs`

- [ ] **Step 1: Write the failing tests** in `crates/jobo-sema/tests/names.rs`. Follow that file's helpers.
  - `a_shadowing_constant_is_not_imported_by_name`:
    - `import std.us.{Comma};` gives `[("shadowing_import", "Comma")]` as (code, text at the span);
    - `import std.us.{Comma, Plus};\nconst X = Plus;\nconst Y = Comma;` gives the same single diagnostic. `Y` is then the host key `Comma`.
  - `a_qualified_use_or_another_name_is_fine`: `import std.us;\nconst X = us.Comma;`, `import std.us.{Exclamation};\nconst X = Exclamation;` and `import std.jis.{Colon};\nconst X = Colon;` give no diagnostic.
- [ ] **Step 2: Run them and see them fail**

  Run: `cargo test -p jobo-sema --test names`
  Expected: `a_shadowing_constant_is_not_imported_by_name` fails with no diagnostic. The other test passes.
- [ ] **Step 3: Implement**
  - In `import`'s loop over the names in braces, once the entity is found, report `DiagKind::ShadowingImport` at `n.span` and `continue` when `builtins::constant(&n.text)` is `Some`. The name is then not entered, so the built-in stays in scope.
  - Message: "`Comma` shadows a built-in constant in its own module, so it is used qualified (`us.Comma`) and cannot be imported by name (Rule 7.17)". The qualifier is the import path's last name.
- [ ] **Step 4: Run them and see them pass**

  Run: `cargo test -p jobo-sema`
  Expected: all pass.
- [ ] **Step 5: Commit**: `feat(sema): a shadowing declaration is not imported by name (Rule 7.17)`.

### Task 2: The cases of Rule 9.3

**Files:**
- Create: `conformance/ch09/tv-9-{03,04,05}.{toml,jobo}`, `conformance/ch07/tv-7-57.{toml,jobo}`
- Modify: `conformance/implemented.toml` (`"9.3"`, with a comment naming milestone 3, plan 2), `conformance/pending.toml` (remove 9.3, 9.4, 9.5, 7.57), `docs/superpowers/plans/2026-12-14-milestone-3-roadmap.md` (TV 9.4 is in plan 2)

- [ ] **Step 1: Write the cases.**
  - TVs 9.3 and 9.4 are complete dynamic programs with ch. 9's defaults, as `tv-9-01.jobo`. TV 9.3 imports `std.us`, and TV 9.4 imports `std.jis`. The rows are the vectors' tables.
  - TV 9.5 is a complete static program: `base main_keys { K0 => LShift + jis.Colon; _ => B; }` and a keymap over it, with `//~ error` on the entry's line.
  - TV 7.57 is a module: `import std.us.{Comma};  //~ error`.
  - `follows_from` is each vector's line. TV 9.5 needs `8.5` for its base.
- [ ] **Step 2: Run the suite**

  Run: `cargo run -q -p jobo-cli -- conformance run` and `cargo run -q -p jobo-cli -- conformance drift`
  Expected: 261 passed, 0 failed, 19 skipped (257 + 4); 0 drifts.
- [ ] **Step 3: Run every check**

  Run: `cargo fmt --check`; `cargo clippy --workspace --all-targets`; the wasm32 and thumb clippy builds; `cargo test --workspace`.
  Expected: all pass.
- [ ] **Step 4: Commit**: `test(conformance): host-layout constants; TVs 9.3–9.5, 7.57`.
