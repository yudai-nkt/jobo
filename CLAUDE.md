# Jobo — guidance for coding agents

## Clean room

Jobo's runtime is linked into every user's firmware, a single binary. If
code under a copyleft license entered Jobo, every firmware built with Jobo
would be bound by that license. Jobo is therefore written from its own
specification (`docs/spec/`), never from copyleft keyboard firmware.

- **Never read the source code** of QMK, TMK, Vial or kanata (GPL or
  LGPL): not on GitHub or any other code host, not in a local checkout,
  not through a raw-file URL, an API or a clone. This includes the
  documentation files inside their source repositories.
- **Never read ChibiOS at all**, source or site: its RT and NIL kernels
  are GPL-3.0, and its reference documentation embeds source listings.
  Jobo's scheduling comes from its specification (ch. 5) and the
  synchronous-language literature, not from an RTOS kernel.
- **Documentation on its own host may be read**, for behavior and ideas
  (currently docs.qmk.fm). Never copy its text, or its code examples, into
  this repository, not even reworded closely. Describe behavior in Jobo's
  own terms.
- Permissively licensed projects (ZMK, RMK, Embassy, KMonad, keyberon:
  MIT or Apache-2.0) may be read. Code taken from them keeps its license
  notice.
- Search results are allowed; do not open a result that points at the
  source code above.
- Subagents follow the same rules; say so when dispatching one.

This is enforced in two places:

- `.claude/hooks/clean_room.py`, a `PreToolUse` hook on WebFetch, Bash,
  Read, Grep and Glob, blocks calls that point at that source. The names
  it blocks and the documentation hosts it allows are in
  `.claude/hooks/clean-room.toml`; add a project there when it should be
  covered. The hook catches mistakes; it cannot catch everything, so the
  rules above are what bind.
- `deny.toml` makes `cargo-deny` reject any dependency without a
  permissive license, Jobo's own crates included. CI runs it, along
  with the hook's tests.

Jobo itself is licensed under MIT OR Apache-2.0 (`LICENSE-MIT`,
`LICENSE-APACHE`).

## Code size and the browser

The compiler may later run in a browser, built for `wasm32`. The crates
are grouped by the rules they follow:

- `crates/compiler/`: the compiler's crates (`jobo-diag`,
  `jobo-syntax`, `jobo-sema`, `jobo-ir`, `jobo-scenario`), under the
  rules below.
- `crates/embedded/`: the crates linked into the engine (see below),
  under the rules below and more.
- `crates/tools/`: the tooling (`jobo-cli`, `jobo-conformance`),
  exempt.
- `crates/engine/`: the engine, a workspace of its own (below).

A new crate goes in the directory whose rules it follows; CI's target
steps cover it from there. Code in `crates/compiler/` and
`crates/embedded/` is written so that running in a browser stays
possible and the build stays small.

- **No code-generating macros.** No `macro_rules!` or procedural macros
  that expand to long code; `derive` of the standard traits is fine where
  it is used.
- **Generics that are compiled once.** A generic function called from
  many places with different closures is compiled once per closure. Take
  `&mut dyn FnMut` (or `&dyn Fn`) in such helpers, as the parser's item
  and list loops do, unless the call is on a measured hot path.
- **Few and small dependencies**, none with heavy build-time code
  generation, in these crates.
- **Diagnostics are data.** A diagnostic is a span and a typed kind
  (each phase's `DiagKind`, in `jobo-diag`'s `Diagnostic` envelope with
  its severity) holding the facts of the error; one renderer per phase
  turns it into text, with `push_str` only (helpers in `jobo-diag`'s
  `text`). These crates
  do not format: `crates/compiler/clippy.toml` and
  `crates/embedded/clippy.toml` forbid `format!`, `write!`,
  `format_args!` (so also `panic!` and `assert!` messages with
  arguments), the print macros and `to_string` for every crate below
  them (Clippy looks for the file in a crate's directory, then in its
  parents). Tests may format: a test file that does starts with
  `#![allow(clippy::disallowed_macros)]` (and
  `clippy::disallowed_methods` for `to_string`).
- **Only what `wasm32-unknown-unknown` has.** No threads, processes,
  files or clocks in the compiler's core; where the native build needs
  one (the parser's big-stack thread), keep a `cfg(target_family =
  "wasm")` path without it.

CI builds every crate outside `crates/tools/` for
`wasm32-unknown-unknown`.

The crates in `crates/embedded/` are linked into the engine, the
prebuilt part of every firmware (`docs/implementation/engine.md`): the
runtime (`jobo-runtime`), the interpreter (`jobo-interp`), the
bytecode reader (`jobo-bytecode`), the input boundary
(`jobo-boundary`), delivery (`jobo-delivery`), USB HID (`jobo-usb`) and
the engine's main loop (`jobo-device`). They are `#![no_std]` without an allocator: the caller
passes their storage as slices, sized from the program's bounds (Rule
7.27). The interpreter and the reader never panic, whatever the
bytecode holds; the boundary never panics, whatever its readings,
delivery whatever it is told, and `jobo-usb` and `jobo-device` whatever
the bytecode or the engine binary holds. CI also builds them for
`thumbv7em-none-eabihf`.

A panic marks a bug of Jobo itself, never a defect of a firmware
([#114](https://github.com/yudai-nkt/jobo/issues/114)). A program that
is wrong, or that does not fit its engine, is a compile error or a
start-up status (`jobo_device::Status`), never a panic. The runtime
panics only when something Jobo guarantees fails: the bounds the
compiler computed (Rule 7.27), a check sema made (such as Rule 5.13),
the layout the bytecode writer produced, or the order of time its
caller keeps. Flash damage that the checksum misses is treated the
same. A new check in these crates follows the same line.

The engine itself is the `crates/engine/` workspace, separate from
the compiler's so that `cargo test` does not build Embassy (the root
manifest excludes it until Cargo can set a target per package,
[#130](https://github.com/yudai-nkt/jobo/issues/130)): build it with
`crates/engine/build.sh`, and run clippy from inside `crates/engine/`
so that its `.cargo/config.toml` applies. Everything that can be
decided without the hardware belongs in `crates/embedded/`, where it is
tested on the host; the engine only reads pins, talks USB and waits.
`unsafe` is allowed only in `crates/engine/src/flash.rs` and
`crates/engine/src/stack.rs`.

## Worktrees

Parallel work uses lane, whose worktrees live under `.lane/trees/`.

<!-- lane:protocol -->
## Context memory

- Before editing a file, read `.lane/memory/<path>/` if it exists, or run `lane why <path>`.
- Record non-obvious findings with `lane note add <path> -a <anchor> "..."`.
- Do not edit `.lane/` by hand; landing manages it.
- Land with `lane merge`, or `lane push` where trunk is protected, then `lane prune` once it merges.
- Detailed workflow lives in `.claude/skills/lane/SKILL.md`. `lane install skill` writes it under `.agents/` with a link from `.claude/skills/`; if it is ever reinstalled, move it back into `.claude/skills/lane/` and remove `.agents/`.
<!-- /lane:protocol -->
