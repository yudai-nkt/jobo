# Group the crates by their constraints Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move the 14 crates under `crates/` into `embedded/`, `compiler/` and `tools/`, in one workspace, with CI selecting crates by directory (#131).

**Architecture:** A move with `git mv` and the path fixes it needs, in one commit that builds; then CLAUDE.md's rules in a second commit. No code changes beyond paths.

**Tech Stack:** Cargo workspace, GitHub Actions, bash.

**Spec:** `docs/superpowers/specs/2026-12-29-group-crates-design.md`

## Global Constraints

- Layout, verbatim from the design:
  - `crates/embedded/`: `jobo-runtime`, `jobo-interp`, `jobo-bytecode`, `jobo-boundary`, `jobo-delivery`, `jobo-device`, `jobo-usb`
  - `crates/compiler/`: `jobo-diag`, `jobo-syntax`, `jobo-sema`, `jobo-ir`, `jobo-scenario`
  - `crates/tools/`: `jobo-cli`, `jobo-conformance`
- Root `members = ["crates/*/*"]`.
- `docs/superpowers/` keeps its old paths.
- No `grep`, `rg` or `egrep` (CLAUDE.md, owner's rule): find paths with Python or ast-grep.
- Stage files by path. English in committed text. Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Every commit builds and passes the suite.

## Review Focus

- CI steps run only on GitHub: the `wasm32` step must still cover all 12 non-tool crates, and the `thumbv7em` step exactly the 7 embedded ones. Check the expanded command lists them.
- `jobo-cli`'s default engine path (`src/build.rs`, `CARGO_MANIFEST_DIR` + `../../engine/...`) is used at run time from the source tree: `cargo run -p jobo-cli -- build` without `--engine` must still find the engine.
- `jobo-sema`'s `builtins.rs` names `docs/spec/11-concrete-syntax.md` through `CARGO_MANIFEST_DIR`: check whether it is read at compile time or at run time, and that it still resolves.
- Docs outside `docs/superpowers/` that name `crates/jobo-…` (`conformance/README.md`, `docs/implementation/`, CLAUDE.md) all point at real paths.
- The clean-room hook and `deny.toml` name no crate path; confirm they still pass (`python3 .claude/hooks/test_clean_room.py`, `cargo deny check`).

---

### Task 1: Move the crates and fix every path

**Files:**
- Move: `crates/<crate>` → `crates/<group>/<crate>` for all 14
- Modify: `Cargo.toml` (members, `[workspace.dependencies]`), `engine/Cargo.toml` (7 paths), `.github/workflows/ci.yml`, `conformance/README.md`, `docs/implementation/*.md` that name `crates/jobo-…`
- Modify: every `include_str!` and `CARGO_MANIFEST_DIR` join that leaves its crate (about 40, listed by the scan in Step 2)

- [ ] **Step 1: Record the baseline**

Run: `cargo test --workspace 2>&1 | tail -n 3` and `cargo run -q -p jobo-cli -- conformance run | tail -n 1` and `cargo run -q -p jobo-cli -- conformance drift | tail -n 1`
Expected: 1210 tests passed; conformance 268 passed, 19 skipped; drift 0. Keep the numbers.

- [ ] **Step 2: Move**

`git mv` each crate into its group. Then list every path that leaves a crate with a Python scan of `crates/**` for `../` in `include_str!`, `env!("CARGO_MANIFEST_DIR")` joins and `concat!`, and of the repository (outside `docs/superpowers/`, `target/`, `.git/`) for `crates/jobo-`.

- [ ] **Step 3: Fix the paths**

- Each path from a crate to the repository root gains one `../`.
- A path from one crate to another (`../../jobo-cli/tests/programs/nape.jobo` from `jobo-sema`, `../../../jobo-cli/...` from `jobo-device`) goes through the other crate's group: `../../../tools/jobo-cli/...` etc.
- Root `Cargo.toml`: `members = ["crates/*/*"]`; `[workspace.dependencies]` paths to `crates/<group>/<crate>`.
- `engine/Cargo.toml`: `../crates/embedded/<crate>`.
- CI `wasm32` step: `cargo clippy --workspace --exclude jobo-cli --exclude jobo-conformance --target wasm32-unknown-unknown -- -D warnings`.
- CI `thumbv7em` step: the `-p` list built by the shell from `crates/embedded/*/` (basename of each directory), then `--target thumbv7em-none-eabihf -- -D warnings`.
- CI engine job: `crates/tools/jobo-cli/tests/programs/nape.jobo`.
- `conformance/README.md`, `docs/implementation/`: new paths.

- [ ] **Step 4: Verify**

Run, and compare with Step 1:
- `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo test --workspace`: 1210 passed.
- Conformance run and drift: 268 passed, 19 skipped; drift 0.
- The CI target steps, run locally as written in `ci.yml` (`wasm32`, `thumbv7em`): clean. Echo the `thumbv7em` command once to see its 7 `-p` flags.
- `engine/build.sh`; in `engine/`, `cargo clippy --release -- -D warnings`; `cargo run -q -p jobo-cli -- build` of `crates/tools/jobo-cli/tests/programs/nape.jobo`, `engine/bring-up/actions.jobo`, `engine/bring-up/deep.jobo`, without `--engine`: all write a UF2.
- `python3 .claude/hooks/test_clean_room.py` and `cargo deny check`: pass.
- The Step 2 scan again: no `crates/jobo-` left outside `docs/superpowers/`.
- `git status`: the moves show as renames (`R`).

- [ ] **Step 5: Commit**

```bash
git add -A crates Cargo.toml Cargo.lock engine/Cargo.toml engine/Cargo.lock .github/workflows/ci.yml conformance/README.md docs/implementation
git commit -m "refactor: group the crates into embedded, compiler and tools (#131)"
```

(`-A crates` stages the moves; the other paths are named one by one. Stage the lock files only if they changed.)

### Task 2: CLAUDE.md describes the directories

**Files:**
- Modify: `CLAUDE.md` ("Code size and the browser" and the engine paragraphs)

- [ ] **Step 1: Rewrite the crate lists by directory**

- The compiler's crates: "the crates in `crates/compiler/`" (and `jobo-interp`, which is in `crates/embedded/` and follows these rules too).
- The crates linked into the engine: "the crates in `crates/embedded/`", with their constraints as today.
- `crates/tools/`: exempt, as `jobo-conformance` and `jobo-cli` are today.
- Replace "add each new compiler crate to that step when it is created" with: a new crate goes in the directory whose constraints it is under, and CI's target steps cover it from there.
- Copying `jobo-syntax`'s `clippy.toml` to a new compiler crate stays.

- [ ] **Step 2: Verify**

Every path CLAUDE.md names exists (Python check over its backticked paths).

- [ ] **Step 3: Commit**

```bash
git add CLAUDE.md
git commit -m "docs: CLAUDE.md names the crate directories (#131)"
```
