# Milestone 1, Plan 2: Syntax — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A lexer and parser for the whole grammar of ch. 11, `jobo check` reporting syntax errors, and a conformance case runner that passes the ch. 11 static vectors that are about syntax.

**Architecture:** A new crate `jobo-syntax` (hand-written lexer and recursive-descent parser, syntax tree with spans, diagnostics). `jobo-conformance` gains a case runner that selects cases by `implemented.toml` and compares verdicts through a `Checker` trait; `jobo-cli` implements the trait with `jobo-syntax` and adds `jobo check` and `jobo conformance run`.

**Tech Stack:** Rust 1.100, edition 2024; no new dependencies.

**Spec:** [docs/superpowers/specs/2026-12-08-jobo-compiler-design.md](../specs/2026-12-08-jobo-compiler-design.md) (design), [docs/spec/11-concrete-syntax.md](../../spec/11-concrete-syntax.md) (the grammar this plan implements), [roadmap](2026-12-08-milestone-1-roadmap.md) (plan 2's row).

## Global Constraints

- Follow `CLAUDE.md` (clean room): never read the source of QMK, TMK, Vial, kanata or ChibiOS. The parser is written from ch. 11 alone.
- Never use `grep`, `rg` or similar; use LSP, ast-grep, Python or awk.
- Committed text in English (American spelling). Stage files by path; never commit the root `README.md`.
- No new dependencies (design §7). Plain Rust; no macros beyond `derive`, no parser generators.
- Every commit passes `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo run -q -p jobo-cli -- conformance drift`. From Task 6 on, also `cargo run -q -p jobo-cli -- conformance run`.
- A rule that cannot be implemented as written, or a spec example that does not parse for a reason in the specification, goes to the owner (design §8); the code does not work around the specification.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Decisions this plan makes (Claude's calls)

1. **The whole grammar is parsed**, not only step 1's constructs. `order.md` allows either; TV 11.1 needs the whole grammar, and gating features belongs to semantic analysis (Rule 7.26, plan 3).
2. **`if` stays an `If` node** in the tree; semantic analysis treats it as the `match` of Rule 11.15.
3. **Comment attachment (Rule 11.3) is implemented for doc comments only.** Attachment of other comments serves a formatter, which is a non-goal (design §2); no verdict depends on it. It is listed as deferred in the pull request.
4. **Nesting depth is limited to 256** (code `nesting_too_deep`), so that hostile input cannot overflow the stack. No realistic program comes near it.
5. **A static case may state `error_line`**: the line of the first diagnostic. Every error case of this plan states it, so a mistake in a hand-written complete program cannot pass for the error the vector is about.
6. **TV 11.1 is a case with `spec_examples` instead of `program`**: the runner reads the code blocks of chapters 3–11 as the vector says. Vectors whose verdict is a syntax error are listed in the case, each with a reason.
7. **The simulated MCU is named `HostSim`** (`std.mcu.HostSim`, design §5.4). Case programs name it now; plan 3 provides it.
8. **Diagnostic codes** are snake_case names of this implementation (`missing_semicolon`); the suite does not depend on them (it compares verdicts and lines).

## Review Focus

1. **Deeply nested input** (`((((…` 100 000 times) — expect a `nesting_too_deep` diagnostic, not a stack overflow. Test in Task 2.
2. **Unfinished programs** (every prefix of a valid file, as an editor sees while typing) — expect termination with diagnostics and no panic. Test in Task 5.
3. **Windows line endings and tabs** — expect line numbers counted per `\n`, `\r\n` as one break, columns in characters. Test in Task 1.
4. **Multi-byte UTF-8 in code** (`é`, `日本語`, a byte-order mark) — expect one `non_ascii` diagnostic per run of such characters at the right line, no panic slicing inside a character, and a message naming the byte-order mark. Test in Task 1.
5. **Files that are not UTF-8, or do not exist** — `jobo check` reports `invalid_utf8` with a line, or a read error with exit code 2; never a panic. Test in Task 6.

---

## File structure

```
crates/jobo-syntax/
  Cargo.toml
  src/lib.rs           public API: parse_module, parse_bytes, parse_expr, parse_fragment
  src/span.rs          Span, LineIndex
  src/diag.rs          Diagnostic, Code
  src/token.rs         TokenKind, Keyword, Token
  src/lexer.rs         lex (Rules 11.2–11.6)
  src/ast.rs           the syntax tree
  src/sexpr.rs         an S-expression rendering of expressions, patterns, types and grids, for tests
  src/parser/mod.rs    Parser: cursor, expect, recovery, depth
  src/parser/expr.rs   expressions, blocks, statements (Rules 11.13–11.15)
  src/parser/item.rs   module, imports, annotations, declarations, types (Rules 11.8–11.12)
  src/parser/pattern.rs patterns, match, waits, grids (Rules 11.16, 11.17)
  src/parser/decl.rs   keymaps, bases, layers, chains, residents, binds, mappings (Rules 11.18, 11.19)
  src/parser/parts.rs  hardware, keyset, board, connector parts (Rule 11.20)
  src/parser/test_block.rs  test blocks (Rule 11.21)
  src/fragment.rs      parse_fragment, for TV 11.1
  tests/common/mod.rs  helpers: codes, first_error, accepts, expr
  tests/lexer.rs, tests/expr.rs, tests/items.rs, tests/patterns.rs, tests/parts.rs
crates/jobo-conformance/src/run.rs        case selection, Checker, Report
crates/jobo-conformance/src/examples.rs   code blocks of the specification (TV 11.1)
crates/jobo-cli/src/main.rs               + `check`, `conformance run`
conformance/ch11/tv-11-NN.toml            the cases (Tasks 7, 8)
```

The tree's Rust shape is the builder's (design §11). Later plans read it from the code.

---

### Task 1: Crate, spans, diagnostics and the lexer

**Files:**
- Create: `crates/jobo-syntax/{Cargo.toml, src/lib.rs, src/span.rs, src/diag.rs, src/token.rs, src/lexer.rs}`, `crates/jobo-syntax/tests/lexer.rs`

**Interfaces:**
- Produces:
  - `pub struct Span { pub start: u32, pub end: u32 }` (byte offsets, Copy).
  - `pub struct LineIndex` with `LineIndex::new(src: &str) -> Self` and `fn line_col(&self, offset: u32) -> (u32, u32)` — 1-based line and column; the column counts characters; `\n` ends a line, so `\r\n` counts once.
  - `pub enum Code { NonAscii, InvalidUtf8, UnclosedComment, BadLiteral, LiteralTooLarge, UnexpectedChar, … }` (Task 2 onward add variants), `Display` as snake_case (`non_ascii`).
  - `pub struct Diagnostic { pub code: Code, pub span: Span, pub message: String }`.
  - `pub enum TokenKind { UpperName, LowerName, Keyword(Keyword), Int(u64), Duration(u64 /* µs */), Underscore, Ellipsis, Punct(Punct), Eof }`; `Keyword` has the 45 reserved words of Rule 11.5; `Punct` the punctuation of Rule 11.3.
  - `pub struct Token { pub kind: TokenKind, pub span: Span, pub trivia_before: bool }` — `trivia_before` is true when whitespace or a comment precedes it (grid cells, Rule 11.17).
  - `pub struct Comment { pub span: Span, pub doc: bool }`.
  - `pub struct LexOptions { pub ellipsis: bool }` (`…` becomes `Ellipsis` instead of `non_ascii`; only for TV 11.1).
  - `pub fn lex(src: &str, opts: LexOptions) -> Lexed`, `pub struct Lexed { pub tokens: Vec<Token>, pub comments: Vec<Comment>, pub diagnostics: Vec<Diagnostic> }`. The last token is `Eof`.

Values the spec pins: `Int.MAX` = 2³¹ − 1 (Rule 7.8); `Duration.MAX` = 2⁶³ − 1 µs (Rule 7.9); units `us`, `ms`, `s`; `_` between digits only (`1__0` and `10_` are `bad_literal`). Contextual keywords are `LowerName` tokens. A lone `_` is `Underscore`; `_x` is a `LowerName`. Exactly `///` starts a doc comment; `////` is a line comment. Block comments nest.

- [ ] **Step 1: Write the failing tests** in `tests/lexer.rs`:

```rust
use jobo_syntax::{lex, Code, LexOptions, LineIndex, TokenKind};

fn kinds(src: &str) -> Vec<TokenKind> { lex(src, LexOptions::default()).tokens.into_iter().map(|t| t.kind).collect() }
fn codes(src: &str) -> Vec<Code> { lex(src, LexOptions::default()).diagnostics.into_iter().map(|d| d.code).collect() }

#[test] fn longest_token() { /* "#{" one token; ":=" one token; "Set<L>=" ends with ">=" */ }
#[test] fn literals() {
    assert_eq!(kinds("2_000")[0], TokenKind::Int(2000));
    assert_eq!(kinds("1s")[0], TokenKind::Duration(1_000_000));
    assert_eq!(kinds("500us")[0], TokenKind::Duration(500));
}
#[test] fn tv_11_5_bad_unit() { assert_eq!(codes("200m"), [Code::BadLiteral]); assert_eq!(codes("5msx"), [Code::BadLiteral]); }
#[test] fn int_max() { assert!(codes("2147483647").is_empty()); assert_eq!(codes("2147483648"), [Code::LiteralTooLarge]); }
#[test] fn duration_max() { assert_eq!(codes("9223372036855s"), [Code::LiteralTooLarge]); }
#[test] fn tv_11_3_non_ascii() {
    let l = lex("const Térm = 200ms;   // 日本語", LexOptions::default());
    assert_eq!(l.diagnostics.len(), 1);
    assert_eq!(l.diagnostics[0].code, Code::NonAscii);
}
#[test] fn byte_order_mark() { let l = lex("\u{feff}const A = 1;", LexOptions::default()); assert!(l.diagnostics[0].message.contains("byte order mark")); }
#[test] fn multibyte_run_is_one_diagnostic() { assert_eq!(codes("const 日本語 = 1;"), [Code::NonAscii]); }
#[test] fn tv_11_25_unclosed() { assert_eq!(codes("const T = 1;\n/* rest\nconst S = 2;"), [Code::UnclosedComment]); }
#[test] fn nested_block_comment() { assert!(codes("/* a /* b */ c */").is_empty()); }
#[test] fn doc_comments() { /* "/// d" doc; "//// x" not doc; "// x" not doc */ }
#[test] fn reserved_and_contextual() { /* "tap" Keyword(Tap); "press" LowerName; "_" Underscore; "_x" LowerName */ }
#[test] fn trivia_before() { /* in "f(a) g", "(" has false, "g" has true; a comment counts as trivia */ }
#[test] fn ellipsis_option() { assert_eq!(codes("…"), [Code::NonAscii]); assert!(lex("…", LexOptions { ellipsis: true }).diagnostics.is_empty()); }
#[test] fn line_index_crlf_and_chars() {
    let src = "a\r\nb\n  é x";
    let li = LineIndex::new(src);
    assert_eq!(li.line_col(src.find('b').unwrap() as u32), (2, 1));
    assert_eq!(li.line_col(src.find('x').unwrap() as u32), (3, 5));
}
```

Fill in the bodies marked `/* … */` with the assertions their comments state.

- [ ] **Step 2: Run, expect failure** — `cargo test -p jobo-syntax --test lexer`: does not compile (crate missing).
- [ ] **Step 3: Implement** the crate (add to the workspace via `crates/*`; `[lints] workspace = true`, `license.workspace = true` as the other crates). A run of consecutive non-ASCII characters outside comments yields one `non_ascii` diagnostic; a character that starts no token (`$`, `\`, `?`, a control character) yields `unexpected_char`. After an error the lexer continues.
- [ ] **Step 4: Run, expect pass** — `cargo test -p jobo-syntax --test lexer`.
- [ ] **Step 5: Commit** — `feat(syntax): lexer for ch. 11 (Rules 11.2–11.6)`.

---

### Task 2: Parser core, expressions, blocks and statements

**Files:**
- Create: `src/ast.rs`, `src/sexpr.rs`, `src/parser/mod.rs`, `src/parser/expr.rs`, `tests/common/mod.rs`, `tests/expr.rs`
- Modify: `src/lib.rs`, `src/diag.rs`

**Interfaces:**
- Consumes: `lex`, `Token`, `Diagnostic`, `Code` (Task 1).
- Produces:
  - `pub struct Parse<T> { pub tree: T, pub diagnostics: Vec<Diagnostic> }` (lexer diagnostics first, then parser ones, in source order).
  - `pub fn parse_expr(src: &str) -> Parse<ast::Expr>`.
  - `pub fn sexpr_expr(e: &ast::Expr) -> String` in `sexpr.rs`.
  - New codes: `UnexpectedToken`, `MissingSemicolon`, `ExtraSemicolon`, `ChainedComparison`, `ListOutsideHardware`, `RecordInHead`, `NotAPlace`, `ReservedWord`, `NestingTooDeep`, `UnclosedDelimiter`.
  - `tests/common/mod.rs`: `codes(src) -> Vec<Code>`, `first_error(src) -> (Code, u32 /* line */)`, `accepts(src)` (panics with the diagnostics), `expr(src) -> String` (`sexpr_expr` of `parse_expr`). Module-level helpers parse with `parse_module` once Task 3 adds it; until then `codes`, `first_error` and `accepts` wrap `parse_expr`.

The S-expression form, enough for the tests of this plan: a name or literal as written (`1`, `200ms`, `A`, `self`, `()`); a binary or prefix operator `(op a b)` / `(op a)`; a call `(call f a (tap: A))`; a field `(. x f)`; a set `#(a b)`; a list `[a b]`; a record `(record T (count: 1))`; a block `{a b}` (items in order); `(if c {…} {…})`; parentheses leave no trace.

Parsing rules this task implements (Rules 11.13–11.15):
- Precedence and associativity exactly as Rule 11.14's table; level 7 is non-associative: a second comparison operator is `chained_comparison`.
- `HeadExpr`: parsing with a "no record literal" flag that `()`, `[]` and `{}` reset; a record literal where it is forbidden is not parsed, so the `{` begins the following braces (TV 11.21 then fails where the branches are read; the diagnostic is reported there).
- A record literal is `TypePath {` where the path ends with an upper name.
- `[…]` outside a hardware, keyset, board or connector declaration is `list_outside_hardware` (the parser carries a flag; Task 5 sets it).
- Block items: `Annotation* Stmt ;`. After an item, a token other than `;` is `missing_semicolon`, reported as a zero-width span at the end of the item's last token. A `;` where an item should start is `extra_semicolon`.
- An assignment: parse an expression; if an assignment operator follows, the expression must be a place (`lower(.label)*`), else `not_a_place`.
- A reserved word where a name is expected is `reserved_word` (TV 11.26).
- Recovery: skip to the next `;` or the `}` that closes the current braces, at the current depth.
- Depth: each nested expression, block or type increments a counter; past 256, `nesting_too_deep` once, and parsing of that subtree stops.

- [ ] **Step 1: Write the failing tests** in `tests/expr.rs`:

```rust
mod common; use common::*; use jobo_syntax::Code;

#[test] fn tv_11_2_sum() { assert_eq!(expr("1 + 2 * 3 - 4"), "(- (+ 1 (* 2 3)) 4)"); }
#[test] fn tv_11_2_sets() { assert_eq!(expr("#{A, B} | #{C} & #{A, C} - #{C}"), "(| #(A B) (& #(C) (- #(A C) #(C))))"); }
#[test] fn not_in_reads_prefix_first() { assert_eq!(expr("!l in layers"), "(in (! l) layers)"); }
#[test] fn tv_11_12_chained() { assert_eq!(codes("0 < n < 10"), [Code::ChainedComparison]); }
#[test] fn calls_and_labels() { assert_eq!(expr("f(a, tap: A).x"), "(. (call f a (tap: A)) x)"); }
#[test] fn tv_11_20_list() { assert_eq!(codes("[D0, D1]"), [Code::ListOutsideHardware]); }
#[test] fn tv_11_7_line_breaks() {
    let one = expr("if l in layers { base_value(layers) - #{l}; } else { base_value(layers) | #{l}; }");
    let many = expr("if l in layers\n    { base_value(layers) - #{l}; }\n  else\n    { base_value(layers) | #{l}; }");
    assert_eq!(one, many);
}
#[test] fn block_value_and_statements() { accepts("{ var total = 0; let step = 1; total += step; scoped layers |= #{l}; return; }"); }
#[test] fn tv_11_6_missing_semicolon() { assert_eq!(first_error("{\n  { (); }\n  tap A;\n}"), (Code::MissingSemicolon, 2)); }
#[test] fn extra_semicolon() { assert_eq!(codes("{ a;; }"), [Code::ExtraSemicolon]); }
#[test] fn not_a_place() { assert_eq!(codes("{ f(x) := 1; }"), [Code::NotAPlace]); }
#[test] fn tv_11_26_reserved() { assert_eq!(codes("{ let tap = 1; tap; }")[0], Code::ReservedWord); }
#[test] fn else_if() { accepts("if a { 1; } else if b { 2; } else { 3; }"); }
#[test] fn negative_literal_and_unit() { assert_eq!(expr("-1"), "(- 1)"); assert_eq!(expr("()"), "()"); }
#[test] fn annotated_paren() { accepts("@expect(unreachable) (x)"); }
#[test] fn anon_fn() { accepts("fn (k: HostKey) -> Bool { true; }"); }
#[test] fn for_range() { accepts("for i in 0..8 { total += i; }"); }
#[test] fn deep_nesting() {
    let src = "(".repeat(100_000);
    assert!(codes(&src).contains(&Code::NestingTooDeep));
}
```

- [ ] **Step 2: Run, expect failure** — `cargo test -p jobo-syntax --test expr`: does not compile.
- [ ] **Step 3: Implement** `ast.rs`, `parser/mod.rs`, `parser/expr.rs`, `sexpr.rs`, `parse_expr`. (`match`, waits and grids come in Task 4; until then `match` is `unexpected_token`.)
- [ ] **Step 4: Run, expect pass** — `cargo test -p jobo-syntax`.
- [ ] **Step 5: Commit** — `feat(syntax): expressions, blocks and statements (Rules 11.13–11.15)`.

---

### Task 3: Modules, imports, annotations, types and declarations

**Files:**
- Create: `src/parser/item.rs`, `tests/items.rs`
- Modify: `src/ast.rs`, `src/lib.rs`, `src/diag.rs`, `src/sexpr.rs`, `tests/common/mod.rs`

**Interfaces:**
- Consumes: Task 2's parser.
- Produces:
  - `pub fn parse_module(src: &str) -> Parse<ast::Module>`; `pub fn parse_bytes(bytes: &[u8]) -> Parse<ast::Module>` (invalid UTF-8 gives one `invalid_utf8` diagnostic at the first bad byte and an empty module).
  - `ast::Module { imports, items }`; each declaration carries `doc: Option<Span>` (the doc comments directly before it, Rule 11.3), as do variants, record fields and parameters.
  - `pub fn sexpr_type(t: &ast::Type) -> String` (`Set<Layer>` → `(Set Layer)`, `(HostKey) -> Bool` → `(fn (HostKey) Bool)`, `()` → `()`).
  - New codes: `WrongCase`, `UnknownAnnotation`, `PromoteNotOnMain`, `ImportAfterDeclaration`, `EmptyEffects`.
  - `tests/common` helpers switch to `parse_module`.

Rules: 11.8 (imports first; an `import` after a top-level item is `import_after_declaration`), 11.9 (annotation names `expect` and `promote` only; `@promote` only directly before `main`), 11.10 (types; `()` then `->` is a function type; leading `|`), 11.11, 11.12 (params with labels, `const` params, `involves` with at least one effect, else `empty_effects`). A declared name of the wrong case is `wrong_case`, with the case the declaration needs in the message (Rule 11.4's table). `base` and `layer` begin a declaration only when a lower name follows.

- [ ] **Step 1: Write the failing tests** in `tests/items.rs`:

```rust
mod common; use common::*; use jobo_syntax::{parse_module, sexpr_type, Code};

#[test] fn tv_11_8_leading_bar() { accepts("type Observation =\n  | OtherPressed(InputSource)\n  | OtherReleased(InputSource)\n  | TermEnded\n  | SelfReleased;"); }
#[test] fn record_type_and_generic() { accepts("type Tap = { count: Int, last: Option<HostKey>, };"); }
#[test] fn fn_type() { /* sexpr_type of `(HostKey) -> Bool` is "(fn (HostKey) Bool)"; of `()` is "()" */ }
#[test] fn tv_11_9_body_is_block() { assert_eq!(first_error("fn double(x: Int) -> Int = x * 2;").0, Code::UnexpectedToken); }
#[test] fn tv_11_18_wrong_case() { assert_eq!(codes("type layer = nav | sym;")[0], Code::WrongCase); }
#[test] fn tv_11_19_reserved_label() { accepts("behavior pick(tap t: Behavior, keys ks: Set<PhysicalKey>) { tap t; }"); }
#[test] fn tv_11_23_unknown_annotation() { assert_eq!(codes("@allow(unreachable)\nfn f() -> Int { 0; }"), [Code::UnknownAnnotation]); }
#[test] fn tv_11_24_promote_on_fn() { assert_eq!(codes("@promote(all)\nfn f() -> Int { 0; }"), [Code::PromoteNotOnMain]); }
#[test] fn promote_on_main() { accepts("@promote(all)\nmain = Firmware { hardware: Pad, keymap: keys };"); }
#[test] fn imports() { accepts("import std.us;\nimport std.tap_hold.{Hand, tap_or_hold,};\nconst A1 = 1;"); }
#[test] fn import_after_declaration() { assert_eq!(codes("const A1 = 1;\nimport std.us;"), [Code::ImportAfterDeclaration]); }
#[test] fn effects() { accepts("export behavior momentary(l: Layer) involves await, writes { scoped layers |= #{l}; }"); assert_eq!(codes("fn f() involves { 0; }"), [Code::EmptyEffects]); }
#[test] fn tv_11_4_doc_comment() {
    let p = parse_module("/* a /* nested */ comment */\n/// The tapping term.\nconst Term = 200ms; // trailing\nconst Short = /* inline */ 150ms;");
    assert!(p.diagnostics.is_empty());
    // the first declaration's doc span covers "/// The tapping term."; the second has none
}
#[test] fn state_and_const_param() { accepts("state layers: Set<Layer> = #{};\nfn f(const n: Int) -> Int { n; }"); }
#[test] fn base_as_state_name() { accepts("state layer: Int = 0;"); }
#[test] fn empty_module() { accepts(""); accepts("// only a comment\n"); }
#[test] fn invalid_utf8() { let p = jobo_syntax::parse_bytes(b"const A = 1;\n\xff"); assert_eq!(p.diagnostics[0].code, Code::InvalidUtf8); }
```

- [ ] **Step 2: Run, expect failure** — `cargo test -p jobo-syntax --test items`.
- [ ] **Step 3: Implement** `parser/item.rs` and the API.
- [ ] **Step 4: Run, expect pass** — `cargo test -p jobo-syntax`.
- [ ] **Step 5: Commit** — `feat(syntax): modules, imports, annotations, types and declarations (Rules 11.8–11.12)`.

---

### Task 4: Patterns, `match`, waits, grids, keymaps and the other declarations

**Files:**
- Create: `src/parser/pattern.rs`, `src/parser/decl.rs`, `tests/patterns.rs`
- Modify: `src/ast.rs`, `src/parser/expr.rs`, `src/parser/item.rs`, `src/diag.rs`, `src/sexpr.rs`

**Interfaces:**
- Consumes: Tasks 2–3.
- Produces: `pub fn sexpr_pattern(p: &ast::Pattern) -> String`; grids in `sexpr_expr` as `(grid NAME? (row c1 c2 …) …)` with `_` for a gap. New codes: `GridCell`, `OutcomeSubject`, `LetInBranch`.

Rules: 11.16 (patterns; a lower name binds, a value path matches), 11.17 (branches with guards; a branch body that is a `let`/`var` is `let_in_branch`; `match await deferring?`; outcomes; after `press(`/`release(`, `other` and `deferred` are keywords; a second subject is `outcome_subject`; grid rows split into cells by `trivia_before` at depth 0; a cell that is not a gap or a cell expression is `grid_cell`, with `(…)` suggested in the message), 11.18 (both keymap forms, `BlockParam`, `chain … over Expr` where `over` takes a full expression), 11.19.

- [ ] **Step 1: Write the failing tests** in `tests/patterns.rs`:

```rust
mod common; use common::*; use jobo_syntax::{parse_expr, sexpr_expr, Code};

#[test] fn patterns() { accepts("fn f(o: Option<Int>) -> Int { match o { Some(x) if x > 0 => x; Some(-1) | None => 0; _ => 1; }; }"); }
#[test] fn record_pattern() { accepts("fn f(t: Tap) -> Int { match t { Tap { count } => count; Tap { count: n, last: _ } => n; }; }"); }
#[test] fn tv_11_21_record_in_head() {
    accepts("fn f() -> Int { match (Tap { count: 1 }) { Tap { count } => count; }; }");
    assert!(!codes("fn g() -> Int { match Tap { count: 1 } { Tap { count } => count; }; }").is_empty());
}
#[test] fn tv_11_13_if_without_else() { accepts("fn f(l: Layer) -> Int {\n  if l == Nav { return 1; };\n  0;\n}"); }
#[test] fn wait() { accepts("behavior b() { match await deferring { release(self) => tap Backspace; press(other Key(k)) if k != K0 => become LShift; after(200ms) | full => (); led(Caps, on) => (); suspend => (); }; }"); }
#[test] fn other_is_keyword() { accepts("behavior b() { match await { press(other) => (); release(deferred _) => (); }; }"); }
#[test] fn tv_11_29_two_subjects() { assert_eq!(codes("behavior b() { match await { press(self, K0) => (); }; }")[0], Code::OutcomeSubject); }
#[test] fn let_in_branch() { assert_eq!(codes("fn f(x: Int) -> Int { match x { _ => let y = 1; }; }")[0], Code::LetInBranch); }
#[test] fn tv_11_15_operator_cell() { assert_eq!(codes("base main_keys {\n  grid { A LCtrl + C; };\n}")[0], Code::GridCell); }
#[test] fn tv_11_16_call_is_one_cell() {
    let e = parse_expr("match src { grid { tap_or_hold(tap: A, hold: LCtrl, term: 200ms, decide: by_term)  (LShift + B); }; }").tree;
    assert_eq!(sexpr_expr(&e).matches("(row ").count(), 1);
    assert!(sexpr_expr(&e).contains("(row (call tap_or_hold (tap: A) (hold: LCtrl) (term: 200ms) (decide: by_term)) (+ LShift B))"));
}
#[test] fn grid_cells_and_gaps() { /* sexpr of `match s { grid ansi { Q W _ toggle(Game).x; }; }` contains "(grid ansi (row Q W _ (. (call toggle Game) x)))"; `f (a)` with a space is two cells */ }
#[test] fn keymap_forms() {
    accepts("keymap keys { K0 => A; E0.cw => VolumeUp; _ => None; }");
    accepts("keymap keys(src) = chain layers {\n  Sym => sym_keys(src);\n  Nav => nav_keys(src);\n} over main_keys(src);");
    accepts("layer nav(src: Ortho.InputSource) { _ => None; }");
}
#[test] fn over_takes_full_expression() { accepts("keymap keys(src) = chain layers { Nav => n(src); } over match alpha { _ => m(src); };"); }
#[test] fn resident_bind_mapping() {
    accepts("resident watch { loop { match await { press(other _) => (); }; }; }");
    accepts("resident typing = track_typing(idle: 150ms);");
    accepts("bind CapsInd = host.caps_lock;");
    accepts("mapping swap(c, mods,) { if c == Kb(A) { Kb(B); } else { c; }; }");
}
```

- [ ] **Step 2: Run, expect failure** — `cargo test -p jobo-syntax --test patterns`.
- [ ] **Step 3: Implement** `parser/pattern.rs` and `parser/decl.rs`; hook `match` and `chain` into the expression parser.
- [ ] **Step 4: Run, expect pass** — `cargo test -p jobo-syntax`.
- [ ] **Step 5: Commit** — `feat(syntax): patterns, match, waits, grids, keymaps and bindings (Rules 11.16–11.19)`.

---

### Task 5: Hardware parts, test blocks, and robustness

**Files:**
- Create: `src/parser/parts.rs`, `src/parser/test_block.rs`, `tests/parts.rs`
- Modify: `src/ast.rs`, `src/parser/item.rs`, `src/diag.rs`

**Interfaces:**
- Consumes: Tasks 2–4.
- Produces: new codes `RowOutsideSection`, `DuplicateTest`. Lists `[…]` are allowed inside the four hardware declarations (argument or setting value).

Rules: 11.20 (a part is told apart by its first tokens in the order the rule gives; a row directly in a declaration is `row_outside_section`), 11.21 (test items; inputs and expected outputs; contextual keywords), and the module check that test names are unique (`duplicate_test` at the second).

- [ ] **Step 1: Write the failing tests** in `tests/parts.rs`:

```rust
mod common; use common::*; use jobo_syntax::Code;

const CH4_PAD: &str = "hardware Pad {\n  board: SomeBoard;\n  keys {\n    K0 = direct(D2, active: Low);\n    K1 = direct(D3, active: Low);\n    K2 = direct(D4, active: Low);\n    K3 = direct(D5, active: Low);\n    KE = direct(D8, active: Low);\n  };\n  encoder E0 = encoder(a: D6, b: D7, resolution: 4);\n  indicator CapsInd = led(D9, lit: High);\n  layout {\n    K0 K1 KE;\n    K2 K3 _;\n  };\n  debounce: debounce(press: eager(5ms), release: eager(5ms));\n  host: usb();\n}";

#[test] fn ch4_first_example() { accepts(CH4_PAD); }
#[test] fn board_and_connector() {
    accepts("export connector FootprintX {\n  positions { p0: Io; vcc: Power; gnd: Ground; };\n}");
    accepts("export board SomeBoard implements FootprintX {\n  mcu: mcu.SomeMcu;\n  pins { D2 = P0_02; };\n  FootprintX { p0 = D2; };\n  reserved: [P0_10, P0_11];\n}");
}
#[test] fn matrix_and_halves() {
    accepts("hardware H {\n  matrix Mx = matrix(rows: [R0, R1], cols: [C0, C1], diodes: ColToRow);\n  keys { Mx { K00 K01; K10 K11; }; Kx = direct(D9, active: Low); };\n  halves { LeftHalf: SomeBoard; RightHalf: SomeBoard; link: serial(LeftHalf.D1, RightHalf.D1); host_half: LeftHalf; };\n  boot_keys: #{K00};\n}");
}
#[test] fn keyset() { accepts("keyset Pad {\n  keys { K0 K1; };\n  indicator NavInd;\n  encoder E0;\n  layout { K0 K1; };\n}"); }
#[test] fn tv_11_28_row_outside_section() { assert_eq!(first_error("hardware Pad {\n  board SomeBoard;\n}"), (Code::RowOutsideSection, 2)); }
#[test] fn test_block() { accepts("test tap_quickly {\n  0ms    press K1;\n  120ms  release K1   expect kb{A}, kb{};\n  130ms  step(E0, cw) expect cc{VolumeUp}, cc{},;\n  140ms  led(Caps, on) expect ind(CapsInd, on);\n  150ms  suspend expect bootloader(RightHalf), reset;\n}"); }
#[test] fn scenario_settings() { accepts("test t {\n  keyset Ortho;\n  keymap keys;\n  deferral_capacity 4;\n  0ms press K0;\n}\ntest u { assert 1 + 1 == 2; }"); }
#[test] fn tv_11_22_duplicate_test() { assert_eq!(first_error("test tap_quickly { 0ms press K1; 120ms release K1 expect kb{A}, kb{}; }\ntest tap_quickly { assert true; }"), (Code::DuplicateTest, 2)); }
const TV_11_27: &str = "…"; // TV 11.27's program, copied verbatim from ch. 11

#[test] fn tv_11_27_many_kinds() { accepts(TV_11_27); }
#[test] fn every_prefix_terminates() {
    // An editor sees every prefix of a file while it is typed.
    for end in 0..TV_11_27.len() {
        let p = jobo_syntax::parse_module(&TV_11_27[..end]); // must return, never panic
        let _ = p;
    }
}
```

- [ ] **Step 2: Run, expect failure** — `cargo test -p jobo-syntax --test parts`.
- [ ] **Step 3: Implement** `parser/parts.rs`, `parser/test_block.rs`, the duplicate-test check.
- [ ] **Step 4: Run, expect pass** — `cargo test -p jobo-syntax`.
- [ ] **Step 5: Commit** — `feat(syntax): hardware parts and test blocks (Rules 11.20, 11.21)`.

---

### Task 6: `jobo check` and the case runner

**Files:**
- Create: `crates/jobo-conformance/src/run.rs`, `crates/jobo-conformance/tests/run.rs`
- Modify: `crates/jobo-conformance/src/{case.rs, lib.rs}`, `crates/jobo-cli/{Cargo.toml, src/main.rs, tests/cli.rs}`, root `Cargo.toml` (workspace dep `jobo-syntax`), `.github/workflows/ci.yml`, `conformance/README.md`

**Interfaces:**
- Consumes: `parse_bytes`, `parse_module`, `LineIndex`, `Diagnostic` (Tasks 1–5); `load_cases`, `load_lists`, `Implemented` (plan 1).
- Produces:
  - `StaticExpect` gains `#[serde(default)] pub error_line: Option<u32>`; `validate` rejects it unless the verdict is `error`.
  - `Case.program` becomes `Option<String>`, and `Case` gains `pub spec_examples: Option<SpecExamples>`; `validate` requires exactly one of them, and `spec_examples` only on a static case.
  - `pub struct SpecExamples { #[serde(default)] pub exclude: Vec<Excluded> }`, `pub struct Excluded { pub id: SpecNum, pub reason: String }` (both `deny_unknown_fields`).
  - In `run.rs`:
    ```rust
    pub struct CheckOutcome { pub verdict: Verdict, pub first_error_line: Option<u32>, pub warnings: Vec<String>, pub notes: Vec<String> }
    pub trait Checker {
        fn check_program(&self, program: &str) -> CheckOutcome;
        fn check_examples(&self, blocks: &[ExampleBlock]) -> CheckOutcome; // Task 7 fills it in
    }
    pub enum CaseResult { Passed, Failed(String), Skipped(String) }
    pub struct Report { pub results: Vec<(SpecNum, CaseResult)> }
    pub fn run_suite(root: &Path, checker: &dyn Checker) -> Result<Report, Error>;
    ```
    `Report` implements `Display`: one line per failure (`TV 11.6: expected error at line 4, got error at line 5`) and per skip with its reason, then a table of passed / failed / skipped per chapter.
  - CLI: `jobo check <file>` and `jobo conformance run [--root DIR]`.

Selection and comparison:
- A case is **skipped** when a rule on its `follows_from` line is not in `implemented.toml` (reason names the missing rules), when it is dynamic or a test block (reason: "runner for this kind comes in plan 5" / "test blocks are a later item"), or when its `[static]` states `findings` (reason: "finding counts are checked from plan 3").
- Otherwise it **passes** when the verdict matches, the warnings match as sets, and, if `error_line` is given, `first_error_line` equals it; else it **fails** with what differed and the checker's notes.
- `ExampleBlock` is Task 7's type; in this task, declare it in `examples.rs` with its fields (`file: String, line: usize, vector: Option<SpecNum>, text: String`) and leave `example_blocks` to Task 7. `run_suite` calls `check_examples` only for a case with `spec_examples`.

`jobo check <file>`: reads bytes, `parse_bytes`, prints each diagnostic as `<file>:<line>:<col>: error[<code>]: <message>`, then `<n> error(s)` or `accepted`. Exit 0 when accepted, 1 on any error, 2 on a usage or read error. The CLI's `Checker` maps no diagnostics to `accepted`, any to `error` with the first diagnostic's line.

- [ ] **Step 1: Write the failing tests.** In `crates/jobo-conformance/tests/run.rs`, with a temporary tree (as `tests/drift.rs` builds one) and a fake `Checker` that returns a fixed outcome per program text:

```rust
#[test] fn passes_when_verdict_and_line_match() { /* case error, error_line 3; checker says error at 3 → Passed */ }
#[test] fn fails_on_wrong_line() { /* checker says error at 4 → Failed mentioning "line 3" and "line 4" */ }
#[test] fn fails_on_wrong_verdict() { /* expected accepted, got error → Failed */ }
#[test] fn skips_unimplemented_rules() { /* implemented = [11.6]; follows_from [11.6, 7.5] → Skipped mentioning "7.5" */ }
#[test] fn skips_dynamic_and_findings() { /* a dynamic case and a static case with findings → both Skipped */ }
#[test] fn error_line_only_on_errors() { /* validate rejects error_line with verdict accepted */ }
#[test] fn program_xor_spec_examples() { /* validate rejects both and neither */ }
#[test] fn report_counts_per_chapter() { /* Display contains "ch11" with the counts */ }
```

In `crates/jobo-cli/tests/cli.rs`:

```rust
#[test] fn check_accepts() { /* temp file "const A1 = 1;\n" → exit 0, stdout "accepted" */ }
#[test] fn check_reports_line() { /* "const A = 1;\nconst D2 = 200m;\n" → exit 1, stdout contains ":2:12: error[bad_literal]" */ }
#[test] fn check_invalid_utf8() { /* bytes b"\xff" → exit 1, stdout contains "error[invalid_utf8]" */ }
#[test] fn check_missing_file() { /* → exit 2, stderr names the file */ }
#[test] fn conformance_run_on_empty_suite() { /* repository root as it is → exit 0 */ }
```

- [ ] **Step 2: Run, expect failure** — `cargo test -p jobo-conformance --test run` and `cargo test -p jobo-cli`.
- [ ] **Step 3: Implement** the case changes, `run.rs`, the CLI commands, and add to CI after the drift step:
  ```yaml
      - name: Conformance cases
        run: cargo run -q -p jobo-cli -- conformance run
  ```
  Update `conformance/README.md`: `error_line`, `spec_examples`, and a "Running the cases" section (selection, skipped reasons, exit codes).
- [ ] **Step 4: Run, expect pass** — `cargo test --workspace`, then `cargo run -q -p jobo-cli -- conformance run` → exit 0 with all counts zero.
- [ ] **Step 5: Commit** — `feat: jobo check and the conformance case runner`.

---

### Task 7: Fragments and TV 11.1 (the examples parse)

**Files:**
- Create: `crates/jobo-syntax/src/fragment.rs`, `crates/jobo-syntax/tests/fragment.rs`, `crates/jobo-conformance/src/examples.rs` (fill in), `conformance/ch11/tv-11-01.toml`
- Modify: `crates/jobo-syntax/src/{lib.rs, parser/*.rs}`, `crates/jobo-cli/src/main.rs`, `conformance/pending.toml`

**Interfaces:**
- Consumes: Tasks 1–6.
- Produces:
  - `pub enum FragmentKind { Module, Items, MatchItems, Parts, Expr, Type, Pattern }` and `pub fn parse_fragment(src: &str) -> Result<FragmentKind, Vec<Diagnostic>>`: lexes with `ellipsis: true` and tries, in this order, a module, the items of a block, the items of a `match` body, the parts of a hardware declaration, one expression, one type, one pattern; it returns the first reading with no diagnostics, or the module reading's diagnostics.
  - `…` is accepted, only with `ellipsis: true`, as: an item in any braces (with or without a following `;`), a top-level item, an expression, a grid cell, a pattern, a part, and an element of any comma-separated list. Anywhere else it is `unexpected_token`.
  - `pub fn example_blocks(spec_dir: &Path) -> Result<Vec<ExampleBlock>, Error>`: the fenced code blocks of `03-*.md` to `11-*.md` whose info string is not `text`, `ebnf` or `mermaid`, outside any `## Negative examples` section; `vector` is the `### TV a.b` section the block is in, if any; a block containing lines of the form `// <path>.jobo` is split into one block per such file, each with the line of its first line.
  - The CLI `Checker::check_examples` parses each block with `parse_fragment`, skipping those whose vector the case excludes; it returns `accepted` when all parse, else `error` with one note per failing block (`docs/spec/07-…md:123 (TV 7.4): <first diagnostic>`).

- [ ] **Step 1: Write the failing tests.** `crates/jobo-syntax/tests/fragment.rs`:

```rust
use jobo_syntax::{parse_fragment, FragmentKind};
#[test] fn item_fragment() { assert_eq!(parse_fragment("keys { K0 = direct(D2, active: Low); };"), Ok(FragmentKind::Parts)); }
#[test] fn expr_fragment() { assert_eq!(parse_fragment("#{A} | #{B}"), Ok(FragmentKind::Expr)); }
#[test] fn ellipsis_item() { assert_eq!(parse_fragment("hardware PadX {\n  keys {\n    K0 = direct(FootprintX.p3, active: Low);\n    …\n  };\n}"), Ok(FragmentKind::Module)); }
#[test] fn ellipsis_in_args() { assert!(parse_fragment("f(a, …)").is_ok()); }
#[test] fn not_jobo() { assert!(parse_fragment("press K0 → kb{A}").is_err()); }
```

and in `crates/jobo-conformance/src/examples.rs` unit tests against the real `docs/spec`: the number of blocks is at least 280; no block's text contains a line starting with "```"; every block of a `### TV` section has its `vector`; TV 10.1's block is split into four modules.

- [ ] **Step 2: Run, expect failure** — `cargo test -p jobo-syntax --test fragment`, `cargo test -p jobo-conformance examples`.
- [ ] **Step 3: Implement** `fragment.rs`, the ellipsis positions, `example_blocks`, `check_examples`.
- [ ] **Step 4: Write `conformance/ch11/tv-11-01.toml`** and remove `11.1` from `pending.toml`:

```toml
id = "11.1"
kind = "static"
follows_from = ["11.1", "11.2", "11.3", "11.4", "11.5", "11.6", "11.7", "11.8", "11.9", "11.10", "11.11", "11.12", "11.13", "11.14", "11.15", "11.16", "11.17", "11.18", "11.19", "11.20", "11.21"]

# Vectors whose expected verdict is a syntax error (TV 11.1 excludes them).
[[spec_examples.exclude]]
id = "11.3"
reason = "non-ASCII character in code"
# … one entry per vector, see the list below

[static]
verdict = "accepted"
```

  Initial exclusions, from ch. 11: 11.3, 11.5, 11.6, 11.9, 11.12, 11.15, 11.18, 11.20, 11.21, 11.22, 11.23, 11.24, 11.25, 11.26, 11.28, 11.29; from ch. 10: 10.32. Not excluded, since their errors are not syntax errors: 11.11, 11.14, 11.17.

- [ ] **Step 5: Triage.** Temporarily set `rules = ["11.1", …, "11.21"]` in `implemented.toml` and run `cargo run -q -p jobo-cli -- conformance run`. For each failing block decide, and ledger the decision:
  - a parser bug → fix with a failing test first, in the test file of the rule's task;
  - a fragment form `parse_fragment` does not try, or a place for `…` not listed → extend it, with a test in `tests/fragment.rs`;
  - a vector of another chapter whose verdict is a syntax error by ch. 11 → add an `exclude` entry with the reason;
  - a block that is not a valid program for a reason in the specification (a typo, a construct no rule defines) → **stop and bring the list to the owner** (design §8). The fixes go to `docs/spec/` in their own pull request, merged before this one.

  Restore `implemented.toml` (Task 8 sets it for good).
- [ ] **Step 6: Run, expect pass** — with the temporary `implemented.toml`, `conformance run` reports TV 11.1 passed; `cargo test --workspace`; `conformance drift` clean.
- [ ] **Step 7: Commit** — `feat: TV 11.1, every example of the specification parses`.

---

### Task 8: The ch. 11 syntax cases

**Files:**
- Create: `conformance/ch11/tv-11-NN.toml` for the vectors below
- Modify: `conformance/pending.toml`, `conformance/implemented.toml`

**Interfaces:**
- Consumes: Tasks 6–7 (case format with `error_line`, the runner).

Each program is **complete** (design §6.1), built from ch. 11's test-vector defaults: imports first (the prelude's `import std.mcu;`, then the vector's), then the vector's code, then the prelude declarations the vector does not provide itself. A vector that declares its own hardware (TV 11.27) or needs another layout (TVs 11.15, 11.16: one row of three keys, one row of two keys) replaces `Pad`; the board stays. A vector that uses `Layer`, `layers` or ch. 8's blocks (TV 11.7) adds ch. 8's declarations; one that uses the standard library adds its import. The prelude, exact:

```
import std.mcu;

board SomeBoard {
  mcu: mcu.HostSim;
  pins {
    D0 = P0; D1 = P1; D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6;
    D7 = P7; D8 = P8; D9 = P9; D10 = P10; D11 = P11; D12 = P12; D13 = P13;
    D14 = P14; D15 = P15; D16 = P16; D17 = P17; D18 = P18; D19 = P19; D20 = P20;
  };
}

hardware Pad {
  board: SomeBoard;
  keys {
    K0 = direct(D2, active: Low);
    K1 = direct(D3, active: Low);
    K2 = direct(D4, active: Low);
    K3 = direct(D5, active: Low);
    KE = direct(D8, active: Low);
  };
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);
  indicator CapsInd = led(D9, lit: High);
  layout {
    K0 K1 KE;
    K2 K3 _;
  };
  debounce: debounce(press: eager(5ms), release: eager(5ms));
  host: usb();
}

bind CapsInd = host.caps_lock;

keymap keys { _ => A; }

main = Firmware { hardware: Pad, keymap: keys };
```

(The on-board LED of ch. 4's default board is left out; ch. 4's cases add it when they need it.)

| TV | verdict | `error_line` is the line of |
|---|---|---|
| 11.2 | accepted | |
| 11.3 | error | `const Térm` |
| 11.4 | accepted | |
| 11.5 | error | `const D2 = 200m;` |
| 11.6 | error | the `}` that closes the `match` |
| 11.7 | accepted | |
| 11.8 | accepted | |
| 11.9 | error | `fn double … = x * 2;` |
| 11.10 | accepted | |
| 11.12 | error | `0 < n < 10` |
| 11.13 | accepted | |
| 11.15 | error | the grid row |
| 11.16 | accepted | |
| 11.18 | error | `type layer` |
| 11.19 | accepted | |
| 11.20 | error | `const Pins = [D0, D1];` |
| 11.21 | error | `fn g` |
| 11.22 | error | the second `test tap_quickly` |
| 11.23 | error | `@allow(unreachable)` |
| 11.24 | error | `@promote(all)` |
| 11.25 | error | `/* the rest is commented out` |
| 11.26 | error | `let tap = 1;` |
| 11.27 | accepted | |
| 11.28 | error | `board SomeBoard;` |
| 11.29 | error | `press(self, K0)` |

TVs 11.11, 11.14 and 11.17 are errors found by semantic analysis; they stay pending for plan 3.

- [ ] **Step 1: Write the case files** and remove their ids from `pending.toml`. Set `implemented.toml` to `rules = ["11.1", …, "11.22"]` (all of Rules 11.1–11.22), with a comment that plan 3 adds the rest of step 1.
- [ ] **Step 2: Run** — `cargo run -q -p jobo-cli -- conformance drift` → no drift. `cargo run -q -p jobo-cli -- conformance run` → ch11: 24 passed, 0 failed, 2 skipped (TV 11.10 needs Rule 7.5, TV 11.24 needs Rule 10.11). A case that fails is a parser bug (fix it with a failing test first in its task's test file) or a mistake in the case (fix the case); for each, ledger which.
- [ ] **Step 3: Check each `jobo check`** on two of the error cases by hand (paste the program into a file) and confirm the message names what the vector says.
- [ ] **Step 4: Commit** — `test(conformance): the ch. 11 syntax cases`.

---

## After the last task

Final review by a fresh reviewer (most capable model), then a pull request whose review guide lists:

- **Must read:** the decisions above (whole grammar, `error_line`, TV 11.1 as `spec_examples`, `HostSim`), the case table of Task 8 and its counts, and any specification issues found in Task 7.
- **Skim:** `conformance/README.md`, two case files, `jobo check` output.
- **May skip:** the parser's code (covered by tests and the reviewer).
