# Structured diagnostics — design

A small change, before plan 3 (semantic analysis).

## Intent

`jobo-syntax` builds each diagnostic's message with `format!` at the
point of the error (59 sites, 26 codes). The compiler's core should
instead report *what* went wrong as data, and turn it into text in one
place:

- Plan 3 adds many more diagnostics; they should start in the structured
  form rather than add `format!` sites to convert later.
- One renderer serves the CLI, a future browser build, and later
  translations or an editor integration.
- It keeps open the option of a browser build without `core::fmt`
  (undecided; see the browser notes in `CLAUDE.md`). This change does not
  decide it.

## Goals

- A diagnostic is a typed value: a `Span` and a `DiagKind` enum whose
  variants carry the facts of the error (the token found, what was
  expected, the limit exceeded), not text.
- One renderer, `Diagnostic::render(&self, src: &str) -> String`, written
  with `push_str` only. Its output is **identical, character for
  character,** to today's messages, so the existing tests, `jobo check`
  output and the conformance suite check the change.
- `jobo-syntax` no longer formats: clippy forbids `format!`, `write!`,
  `writeln!`, the print macros, `dbg!` and `ToString::to_string` in it
  (`crates/jobo-syntax/clippy.toml`). `impl Display` for `Code` and
  `TokenKind` are removed.
- `sexpr` (the S-expression printer used only by tests) moves to
  `crates/jobo-syntax/tests/common/`.

## Non-goals

- Panics. Their messages also pull in `core::fmt`; whether to remove that
  (nightly `panic_immediate_abort`, or `no_std`) is the owner's open
  decision. No panic lints here.
- New or reworded messages, translations, notes or fix suggestions.
- Semantic analysis's diagnostics (plan 3 follows this pattern).

## Approaches

1. **A typed enum per message shape** (chosen by the owner). Each variant
   names one kind of error and holds its facts; the renderer matches on
   it. The compiler checks that every variant is rendered, and a message
   cannot be built with the wrong facts.
2. `Code` plus a list of arguments, with a text template per code. Fewer
   types, but arguments are untyped and a template can disagree with its
   arguments at run time.

## Design

- **`Diagnostic { span: Span, kind: DiagKind }`**, with
  `fn code(&self) -> Code` derived from the kind. `Code` and its
  snake_case names stay as the coarse, stable category (`error[code]`);
  several kinds share `UnexpectedToken`.
- **Source text by span.** A variant does not copy source text. Text that
  is the diagnostic's own span (the name in `` `Foo`: a type has an upper
  name``, the literal in `` `200m` is not a literal``) is sliced from
  `src` by the renderer; other text gets its own `Span` field (the grid
  row around a bad cell, the token found after a missing `;`).
- **`Expected { what: What, found: Found }`** replaces the many
  "expected X, found Y" sites. `What` is an enum of the things the parser
  expects: a punctuation, a word (`in`, `over`, `->`), or a syntactic
  class (a declaration, a pattern, a test line…). The `what: &str`
  parameters of the name helpers (`parse_name`, `parse_cased_name`,
  `parse_value_path`, `expect_eof`) become a `NameRole` enum
  (a behavior, a keymap, an indicator…), about 30 variants.
  `Found { kind: TokenKind, span: Span }` renders a name as its text and
  other tokens as today's `TokenKind` descriptions.
- **The other variants** are one per fixed message (compound assignment
  with its operator, chained comparison, record in head, unknown
  annotation, duplicate test…), carrying only what the message mentions.
- **Rendering** lives in `crates/jobo-syntax/src/diag/render.rs`: `push_str`,
  `char::escape_debug` for the character in "unexpected character", and a
  small decimal writer for the nesting limit.
- **Callers.** `jobo check` and the conformance checker call
  `render(src)`; tests use a helper in `tests/common` that renders every
  diagnostic of a parse.

## Left to the plan and the builder

Variant names and grouping, the exact `What` and `NameRole` variants
(read off today's message strings), and the order of the conversion.
