# Group the crates by their constraints (#131)

## Intent

CLAUDE.md puts Jobo's crates under three sets of constraints, but
`crates/` is flat: only CLAUDE.md's lists say which crate is under
which. Every plan that adds a crate also has to add it to CI's
`wasm32` and `thumbv7em` steps by name. Grouping the crates into
directories makes the directory state the constraints, and lets CI
select the crates by directory.

## Goals

- Three directories under `crates/`, one per set of constraints.
- CI's target steps cover a new crate by where it is placed, with no
  list to update.
- The root manifest's `members` is `["crates/*/*"]`.

## Non-goals

- Folding `engine/` into the root workspace: that waits for
  per-package-target (#130).
- Renaming crates.
- Rewriting the paths in `docs/superpowers/`: plans and designs are
  records of their time.
- Splitting `tools/` into user-facing tools and developer tools:
  revisit when a language server or a formatter is added, with
  `jobo conformance`'s place in the CLI.

## Layout (decided with the owner)

| Directory | Crates | Constraints |
|---|---|---|
| `crates/embedded/` | `jobo-runtime`, `jobo-interp`, `jobo-bytecode`, `jobo-boundary`, `jobo-delivery`, `jobo-device`, `jobo-usb` | linked into the engine: `#![no_std]`, no allocator, never panics; also the compiler crates' rules |
| `crates/compiler/` | `jobo-diag`, `jobo-syntax`, `jobo-sema`, `jobo-ir`, `jobo-scenario` | builds for `wasm32`; no `format!`; few dependencies |
| `crates/tools/` | `jobo-cli`, `jobo-conformance` | none |

The owner chose `embedded` over `engine-linked` (long, and close to
`engine/`) and `runtime` (clashes with `jobo-runtime`). Each crate keeps
its directory name, `jobo-…`, under its group.

## Approaches

- **One workspace, three directories** (chosen).
- **Three workspaces:** rejected in #131. The embedded crates' tests
  depend on compiler crates, there would be three lock files and three
  lint runs, and the engine cannot join a workspace before #130.

## The change

- Move each crate with `git mv`, and fix every path in the same commit,
  so that every commit builds. Git records the moves as renames.
- Root `Cargo.toml`: `members` and `[workspace.dependencies]` paths.
  The crates' own `path = "../jobo-…"` dependencies stay: each points
  into the same group.
- `engine/Cargo.toml`: its seven `../crates/…` paths.
- Paths relative to a crate (`include_str!`, `CARGO_MANIFEST_DIR`
  joins) gain one `../`.
- CI:
  - the `wasm32` step builds the crates under `crates/compiler/` and
    `crates/embedded/`, listed by the shell (the final review: an
    `--exclude` list would need a new tool crate's name);
  - the `thumbv7em` step builds the crates under `crates/embedded/`,
    listed by the shell;
  - the engine job's `jobo build` loop uses `nape.jobo`'s new path.
- CLAUDE.md describes the three directories. Its rule for a new
  crate says which directory it goes in, instead of "add it to CI's
  list".
- `conformance/README.md` and `docs/implementation/` use the new
  paths.

## Done when

- `cargo test --workspace` passes with the same count (1210).
- Conformance: 268 passed, 19 skipped; drift 0.
- `engine/build.sh`, clippy in `engine/`, and `jobo build` of `nape`,
  `actions` and `deep` pass.
- CI passes.

## Left to the builder

- How the shell lists `crates/embedded/*` in CI.
- The order of edits within the one commit.
