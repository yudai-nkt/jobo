# Structured diagnostics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `jobo-syntax` reports diagnostics as typed data and renders them
to text in one `push_str`-only renderer, with output identical to today's.

**Architecture:** A characterization test pins every message the lexer
and parser produce today. `Diagnostic { span, message: String }` becomes
`Diagnostic { span, kind: DiagKind }`; `render(src)` reproduces the pinned
text. Then clippy forbids formatting in `jobo-syntax`.

**Tech Stack:** Rust (workspace), clippy `disallowed-macros` /
`disallowed-methods`.

**Spec:** `docs/superpowers/specs/2026-12-09-structured-diagnostics-design.md`

## Global Constraints

- Rendered messages are identical, character for character, to today's.
- No `format!`, `write!`, `writeln!`, print macros, `dbg!` or
  `ToString::to_string` in `crates/jobo-syntax/src` after Task 4; no
  `impl Display` there.
- Panics are out of scope: no panic lints, no change to panic messages.
- `jobo-syntax` still passes `cargo clippy -p jobo-syntax --target
  wasm32-unknown-unknown -- -D warnings`.
- Code style per `CLAUDE.md` "Code size and the browser" (no
  code-generating macros, `&mut dyn FnMut` in multi-site helpers).
- Never `grep`/`rg`; use Python or awk to search. Stage files by path.

## Review Focus

1. Escaping of the character in "unexpected character" and the text in
   the non-ASCII message: `"`, `'`, `\`, non-printable characters and
   combining marks must render exactly as `{:?}` did (char Debug does not
   escape `"`; `char::escape_debug` does).
2. Text sliced by span where the old code sliced a different range: the
   grid cell (trimmed, extends past the diagnostic span), the record in a
   head, the row outside a section.
3. `render` given a span outside `src` (a mismatched source) must not
   panic; it renders the slice as empty.
4. `parse_bytes` on invalid UTF-8: `jobo check` renders against a lossy
   copy of the bytes; only `InvalidUtf8` is produced there.
5. TV 11.1 notes: fragments render against the block's own text.

Each has a case in Task 1's table or a test in Task 3.

---

### Task 1: Pin today's messages

**Files:**
- Create: `crates/jobo-syntax/tests/messages.rs`

**Interfaces:**
- Produces: `fn rendered(entry: Entry, src: &str) -> Vec<String>` local to
  the test file, each line `"{code}: {message}"`; Task 3 changes only its
  body.

- [ ] **Step 1: Write the table test.** `enum Entry { Module, Expr,
  Fragment, Bytes }`. One `#[test] fn every_message()` iterating a
  `&[(Entry, &str, &[&str])]` table, asserting `rendered(entry, src) ==
  expected` with the source in the failure message. Cover **every
  diagnostic site** in `crates/jobo-syntax/src` (59; list them with
  `python3` over `self.error(`, `p.error(`, `Diagnostic::new(`), every
  distinct `what` argument of `parse_name`, `parse_cased_name`,
  `parse_value_path` and `expect_eof`, and the Review Focus inputs: an
  unexpected `"`, `'` and `\`, `é\u{301}`, U+200B, a BOM, a grid cell with
  surrounding spaces, a record in a match head, a row outside a section,
  invalid UTF-8 via `parse_bytes`, one `…` fragment error.
- [ ] **Step 2: Fill the expected lines from the current output.** Run
  with empty expectations, copy each actual line into the table, and read
  every line against the source of its site.
- [ ] **Step 3: Run.** `cargo test -p jobo-syntax --test messages` —
  Expected: PASS.
- [ ] **Step 4: Commit** `test(syntax): pin every diagnostic message`.

### Task 2: S-expressions move to the tests

**Files:**
- Move: `crates/jobo-syntax/src/sexpr.rs` → `crates/jobo-syntax/tests/common/sexpr.rs`
- Modify: `crates/jobo-syntax/src/lib.rs` (drop `mod sexpr` and its
  `pub use`), `tests/common/mod.rs` (`pub mod sexpr; pub use
  sexpr::{sexpr_expr, sexpr_pattern, sexpr_type};`), `tests/items.rs`,
  `tests/patterns.rs` and any other importer.

- [ ] **Step 1:** Move the file; its `use crate::ast::*` becomes
  `use jobo_syntax::ast::*`. If an AST field it reads is `pub(crate)`,
  make it `pub`.
- [ ] **Step 2: Run.** `cargo test -p jobo-syntax` — Expected: all pass,
  same test count as before.
- [ ] **Step 3: Commit** `refactor(syntax): S-expression printer lives with the tests`.

### Task 3: Typed diagnostics and the renderer

**Files:**
- Move: `crates/jobo-syntax/src/diag.rs` → `src/diag/mod.rs`
- Create: `src/diag/render.rs`
- Modify: every diagnostic site in `src/lexer/mod.rs`, `src/lib.rs`,
  `src/parser/*.rs`; `src/lexer/token.rs` (drop `impl Display for
  TokenKind`); `crates/jobo-cli/src/check.rs`; tests that read `.code` or
  `.message` (`tests/common/mod.rs`, `tests/expr.rs`, `tests/lexer.rs`,
  `tests/messages.rs`).

**Interfaces:**
- Produces (exported from `jobo_syntax`):
  - `pub struct Diagnostic { pub span: Span, pub kind: DiagKind }` with
    `pub fn new(span: Span, kind: DiagKind) -> Self`,
    `pub fn code(&self) -> Code`,
    `pub fn render(&self, src: &str) -> String` (the message only).
  - `pub enum DiagKind` — one variant per message shape; fields are the
    facts, never `String`. Text that is the diagnostic's own span is
    sliced from `src`; other text is a `Span` field (`GridCell { cell:
    Span, row: Span }`, `MissingSemicolon { found: Found, after_item:
    bool }`). Merge sites whose text is the same shape (the type-name
    case error is `WrongCase { role: NameRole::Type, upper: true }`).
  - `pub enum What` — what "expected X" names: `Punct(Punct)`,
    `Name(NameRole)`, `EndOf(Part)` (`Part::{Expression, Pattern,
    Type}`), `Choice(Choice)` (`Choice::{OnOff, CwCcw}`), and one
    variant per remaining phrase (a declaration, `in`, …).
  - `pub enum NameRole` — every `what` string the name helpers receive
    today; those helpers take `NameRole` instead of `&str`.
  - `pub struct Found { pub kind: TokenKind, pub span: Span }` — renders a
    name as `` `text` ``, other tokens as today's `TokenKind` description.
  - `Code` keeps `as_str`; `impl Display for Code` is removed.
- Consumes: Task 1's table (unchanged expectations).

- [ ] **Step 1: Point the tests at the new API.** `rendered` in
  `tests/messages.rs` becomes `d.code().as_str()` + `": "` +
  `d.render(src)` (for `Entry::Bytes`, render against
  `String::from_utf8_lossy`). In `tests/common`, `.code` → `.code()`, and
  `accepts`/`expr_accepts` show rendered messages instead of `{:#?}`. Add
  to `tests/messages.rs`:
  `#[test] fn render_with_a_foreign_source_does_not_panic()` — every
  diagnostic of a module with a grid-cell error and an unknown name,
  rendered against `""`, returns without panicking.
- [ ] **Step 2: Run.** `cargo test -p jobo-syntax --test messages` —
  Expected: does not compile (`code()`, `render` missing).
- [ ] **Step 3: Implement the types in `src/diag/mod.rs` and
  `render(&self, src: &str) -> String` in `src/diag/render.rs`**, with
  `push_str`/`push` only: slices via `src.get(range).unwrap_or("")`;
  the unexpected character as `'` + `char::escape_debug` + `'` except
  that `"` stays unescaped (char Debug); the non-ASCII text as `"` +
  per-char `escape_debug` + `"` (str Debug escapes every
  grapheme-extending char, as per-char `escape_debug` does; the text
  holds no ASCII); a small decimal writer for `NestingTooDeep { limit:
  u32 }`. `TokenKind` gets `pub(crate) fn describe(self, out: &mut
  String)` replacing its `Display`.
- [ ] **Step 4: Convert every site** to `DiagKind`. The parser's `error`
  becomes `error(&mut self, span: Span, kind: DiagKind)`; the lexer's
  likewise. `describe(t)` becomes `found(t) -> Found`.
- [ ] **Step 5: Update `jobo-cli`.** `check.rs` renders with
  `d.code().as_str()` and `d.render(src)` (lossy text of the file's
  bytes; the TV 11.1 notes render against `b.text`).
- [ ] **Step 6: Run.** `cargo test --workspace` — Expected: all pass,
  `messages` unchanged. `cargo run -q -p jobo-cli -- conformance run` —
  Expected: ch11 24 passed, 0 failed, 2 skipped.
- [ ] **Step 7: Commit** `refactor(syntax): diagnostics as typed data, rendered in one place`.

### Task 4: No formatting in jobo-syntax

**Files:**
- Create: `crates/jobo-syntax/clippy.toml`
- Modify: the remaining `format!`/`.to_string()` in `src/` (lexer, expr,
  parser `mod.rs`, `span.rs`); `CLAUDE.md` ("Code size and the browser").

- [ ] **Step 1: Write `clippy.toml`:**

```toml
# The compiler's core reports diagnostics as data (`DiagKind`) and
# renders them with `push_str`; it does not format.
disallowed-macros = [
  "std::format", "alloc::format", "std::write", "std::writeln",
  "std::print", "std::println", "std::eprint", "std::eprintln", "std::dbg",
]
disallowed-methods = ["alloc::string::ToString::to_string"]
```

- [ ] **Step 2: Run.** `cargo clippy -p jobo-syntax --all-targets -- -D
  warnings` — Expected: FAIL, naming the remaining uses (tests are
  included; if test code is flagged, allow it in the test files with
  `#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]`).
- [ ] **Step 3: Replace them** (`to_owned()`, `String::from`, `push_str`).
- [ ] **Step 4: CLAUDE.md:** under "Code size and the browser", add a
  bullet: diagnostics are data (`DiagKind`), rendered in one
  `push_str`-only renderer; no formatting in the compiler's crates,
  enforced by each crate's `clippy.toml` (copy it to new compiler crates).
- [ ] **Step 5: Run.** `cargo fmt --check && cargo clippy --workspace
  --all-targets -- -D warnings && cargo clippy -p jobo-syntax --target
  wasm32-unknown-unknown -- -D warnings && cargo test --workspace` —
  Expected: clean, all pass.
- [ ] **Step 6: Commit** `build(syntax): clippy forbids formatting in jobo-syntax`.
