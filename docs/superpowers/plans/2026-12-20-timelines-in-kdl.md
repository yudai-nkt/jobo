# Timelines in KDL Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One syntax, a KDL v2 subset with times in bare milliseconds,
for the specification's dynamic vectors, `scenario` blocks, the
conformance runner and `jobo run`, read by one parser in `jobo-syntax`.

**Architecture:** `jobo-syntax` gets a reader of KDL-subset nodes on
Jobo's lexer, with two modes: *scenario* (typed `at` nodes, for
programs and `jobo run`) and *vector* (a generic node tree, names checked
against ch. 2's vocabulary, for the specification). `scenario` blocks
replace scenario lines in `test`. The conformance runner reads a
dynamic vector's timelines from the specification's ` ```kdl ` blocks;
case files become KDL metadata without rows. A tooling test checks every
timeline with the `kdl` crate.

**Tech Stack:** Rust 1.100, `jobo-syntax`, `jobo-sema`, `jobo-ir`,
`jobo-conformance`, `jobo-cli`; `kdl` 6.7 (Apache-2.0) in
`jobo-conformance` only.

**Spec:** `docs/superpowers/specs/2026-12-19-kdl-timelines-design.md`
(issue #77). Running vector nodes is out of scope (#127).

## Global Constraints

- Work on the branch `feat/kdl-timelines`, cut from
  `docs/kdl-timelines-design` (which holds the design and this plan) on
  `main`. One PR, a draft until the owner reviews it; the specification's
  commits come first. CI is green at the PR's head, not at every commit
  (the drift check fails between Task 3 and Task 9).
- Compiler crates (`jobo-syntax`, `jobo-sema`, `jobo-ir`, …): no
  `format!`, `write!`, print macros or `to_string`; `&mut dyn FnMut` for
  helpers; no new dependency; build for `wasm32-unknown-unknown`.
- `kdl` is a dependency of `jobo-conformance` only (workspace
  dependency, `default-features = false, features = ["span"]` if that
  builds, else default). `cargo deny check` passes.
- "No KDL dialect": nothing the `kdl` crate rejects, or reads as a
  different node tree, may be accepted (Task 10 enforces it).
- Times: milliseconds, `IntLit` without `_`, optionally `.` and 1–3
  digits, no trivia inside; stored as `u64` microseconds.
- `at` times strictly increasing; inputs before the one `expect`.
- Conformance counts after Task 9 equal the counts recorded in Task 0
  (passed, failed, skipped, per chapter).
- No grep/rg; search with the LSP, `ast-grep` or Python. Never read QMK,
  TMK, Vial, kanata or ChibiOS sources.
- English in committed text; commits end with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- `cargo fmt` and `cargo clippy --workspace --all-targets -- -D
  warnings` before every commit.

## Review Focus

1. Two nodes on one line without `;` (`press K0 release K0`): a syntax
   error, never one node with three arguments read as two events.
   Test in Task 4.
2. Times at the edge: `at 0.5` = 500 µs, `at 25.001` = 25 001 µs;
   `at 1.0001`, `at 1_000`, `at 1 .5`, `at -1` are errors. Test in
   Task 4.
3. The same time in two `at` nodes, or a smaller one later: Rule 6.12's
   order error, at the second `at`. Test in Task 6.
4. A vector node in a `scenario` or in `jobo run`'s input: an error that
   names it as vector notation; a conformance case that runs a timeline
   with one fails, not skips. Tests in Tasks 5 and 9.
5. `jobo run`'s output read back as its input: exit 0 and the same
   output. Test in Task 8.

---

### Task 0: Baseline

- [ ] **Step 1:** On the new branch, run
  `cargo run -q -p jobo-cli -- conformance run > /tmp/before.txt` (use
  the scratchpad) and keep the per-chapter counts in the ledger. They
  are the target of Task 9.

### Task 1: Specification — the rules

**Files:** `docs/spec/02-notation.md`, `docs/spec/06-effects.md`,
`docs/spec/11-concrete-syntax.md`, `docs/spec/10-program-structure.md`
(references to test blocks with scenarios).

- [ ] **Step 1:** Rule 11.21 rewritten: `TestBlock ::= "test" LowerName
  "{" ("assert" Expr ";")* "}"`, a new `ScenarioBlock ::= "scenario"
  LowerName "{" (ScenarioPart ";")* Timeline "}"` with `ScenarioPart`
  = `keyset`, `keymap`, `deferral_capacity` as today, and the
  `Timeline` grammar of the design (§ Grammar), with the prose of the
  design's "Shape" (times, one `at` per time, inputs then one `expect`,
  node ends, comments, the empty timeline). `scenario` joins `test` in
  the list of item keywords; the contextual words gain `at`. The
  *Reading* and *Consequences* paragraphs use the timeline.
- [ ] **Step 2:** Rule 6.12 split into "Test blocks" (assertions) and a
  new rule right after it, "Scenarios", with today's scenario text
  unchanged in meaning; "the same timestamp" errors now say "an `at`
  time not greater than the one before". Existing rules are not
  renumbered: the scenario rule is Rule 6.13 (Rule 6.12 is the
  chapter's last), Rule 6.12 refers to it, and every reference
  that means scenarios points to it.
- [ ] **Step 3:** Ch. 2: "Tables" becomes "Timelines": a dynamic vector
  has one ` ```kdl ` block per run; the node table of the design; `//`
  comments replace words in parentheses; ranges and repetitions are
  written out. Then a section "Vector notation" defining `physical`,
  `arrives=`, `delivered` (with `from=`/`to=`, and windows measured
  from the previous delivery), `either`/`outcome`, and the nodes the
  pending ch. 4 vectors need (link events, host connection, `protocol
  boot|report`, the start state, a discarded arrival). Each node: its
  form, what it means, one example. This list is what the PR's review
  guide puts under *must read*.
- [ ] **Step 4:** TV 11.1: ` ```kdl ` blocks are read as timelines in
  vector notation (ch. 2), not as modules.
- [ ] **Step 5:** Commit: `docs(spec): timelines in KDL and scenario
  blocks (#77)`.

### Task 2: Specification — the vectors, by script

**Files:** every chapter with dynamic vectors; the script stays in the
scratchpad.

- [ ] **Step 1:** Write a Python script that, for each table under a
  dynamic vector (reuse the column logic of
  `crates/jobo-conformance/src/table.rs`: `t (ms) | input | expected
  output`), emits a ` ```kdl ` block: one `at` per time (merging rows of
  one time in order), inputs mapped per the design's node table
  (`step(E0, cw)` → `step E0 cw`, `kb{LShift, A}` → `kb LShift A`,
  `kb{}` → `kb`), outputs in one `expect`, words in parentheses as a
  `//` comment on that `at`'s line, `—` rows with outputs as `at` with
  `expect` only, `— | — | —` as an empty block. Rows it cannot map
  (ranges, `at` outputs, extra columns) are printed for Task 3, not
  guessed.
- [ ] **Step 2:** Run it over chapters 3 and 5–10 and the plain ch. 4
  tables; replace the tables in place. Fractions stay as written
  (`40.2`).
- [ ] **Step 3:** Code blocks of test-block vectors with scenarios (TVs
  6.36–6.38, 6.40, 6.41, 10.27, 10.30, and the others the script finds
  with a `Duration` line inside `test`) become `scenario` blocks with
  timelines; assertion-only blocks stay `test`.
- [ ] **Step 4:** Check by eye against `git diff`: three vectors per
  chapter, and every vector with two runs. Commit: `docs(spec): dynamic
  vectors as timelines`.

### Task 3: Specification — ch. 4 by hand, and prose

- [ ] **Step 1:** Convert, with the vector notation of Task 1, the
  allowlisted vectors (4.18, 4.20, 4.23, 4.27, 4.28, 4.29, 4.38, 4.41)
  and the pending ones (4.24–4.26, 4.30, 4.37, 4.39, 4.40, 4.43, 4.44)
  and the rows Task 2 printed. A node the notation lacks goes back into
  ch. 2 (Task 1's section) in this commit. Prose that the timeline
  cannot say stays prose under the block.
- [ ] **Step 2:** Prose names of outputs and inputs in every chapter:
  `kb{A}` → `kb A`, `kb{}` → `kb` (write "the empty report `kb`" where
  a bare `kb` would read oddly), `cc{…}`, `ind(…)`, `step(…)`,
  `led(…)` likewise. Rule 4.22's `protocol(boot)` becomes `protocol
  boot`. Jobo code in the chapters is left alone: only the notation
  of inputs and outputs changes.
- [ ] **Step 3:** Commit: `docs(spec): ch. 4's vectors in vector
  notation; outputs named as nodes`.

### Task 4: `jobo-syntax` — the node reader and scenario mode

**Files:**
- Create: `crates/jobo-syntax/src/parser/timeline.rs`
- Modify: `crates/jobo-syntax/src/ast.rs`, `src/lib.rs`, `src/parser/mod.rs`,
  `src/diag/mod.rs`, `src/diag/render.rs`
- Test: `crates/jobo-syntax/tests/timeline.rs`

**Interfaces:**
- Produces:
  ```rust
  pub enum TimelineMode { Scenario, Vector }
  pub fn parse_timeline(src: &str, mode: TimelineMode) -> Parse<ast::Timeline>;
  // ast
  pub struct Timeline { pub nodes: Vec<Node>, pub ats: Vec<At>, pub span: Span }
  pub struct Node { pub name: Name, pub args: Vec<NodeValue>,
                    pub props: Vec<(Name, NodeValue)>,
                    pub children: Option<Vec<Node>>, pub span: Span }
  pub enum NodeValue { Word(Expr /* a ValuePath */), Time { micros: u64, span: Span } }
  pub struct At { pub time: u64 /* µs */, pub time_span: Span,
                  pub inputs: Vec<TestInput>, pub expect: Vec<Expected>, pub span: Span }
  ```
  `TestInput` and `Expected` stay as they are. `ats` is filled in
  scenario mode only; `nodes` always.
- New `DiagKind`s: `NodeEnd` (two nodes without `;`, newline or `}`
  between them), `BadTime` (fraction of more than three digits, `_`,
  trivia inside), `UnknownNode { vector: bool }` (`vector` when the name
  is vector notation used in scenario mode), `NodeShape` (wrong
  arguments or children for a known node), `AtOrder` is *not* here:
  order is sema's (Rule 6.12).

- [ ] **Step 1: Write the failing tests** in `tests/timeline.rs`:

```rust
#[test] fn ats_inputs_and_expect() {
    let p = parse_timeline("at 0 { press K0 }\nat 200 {\n  release K0\n  expect { kb A; kb }\n}", TimelineMode::Scenario);
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.tree.ats.len(), 2);
    assert_eq!(p.tree.ats[1].time, 200_000);
    assert_eq!(p.tree.ats[1].inputs.len(), 1);
    assert_eq!(p.tree.ats[1].expect.len(), 2); // kb A, then the empty kb
}
#[test] fn fractional_times() { /* at 0.5 → 500; at 25.001 → 25_001 */ }
#[test] fn bad_times() { /* "at 1.0001", "at 1_000", "at 1 .5", "at 1. 5", "at -1": each one diagnostic, BadTime except -1 (expected a time) */ }
#[test] fn two_nodes_on_one_line_are_an_error() {
    let p = parse_timeline("at 0 { press K0 release K1 }", TimelineMode::Scenario);
    assert!(matches!(p.diagnostics[0].kind, DiagKind::NodeEnd));
}
#[test] fn semicolons_and_newlines_end_nodes() { /* "at 0 { press K0; release K1 }" and the two-line form give the same ats */ }
#[test] fn every_input_and_output_shape() { /* step E0 cw, led Caps on, suspend, resume, cc VolumeUp, cc, ind CapsInd off, bootloader, bootloader RightHalf, reset, kb std.A */ }
#[test] fn expect_is_last_and_single() { /* expect before an input, two expects, empty expect, empty at: NodeShape */ }
#[test] fn empty_timeline() { /* "" and a comment only: no ats, no diagnostics */ }
#[test] fn comments() { /* // and /* */ between and inside nodes */ }
```

- [ ] **Step 2:** `cargo test -p jobo-syntax --test timeline`. Expected:
  fails to compile (`parse_timeline` missing).
- [ ] **Step 3:** Implement. The reader is generic: a node is a name
  (lower name or keyword-as-word), then arguments (`ValuePath` or a
  time), `name=value` properties (vector mode only; in scenario mode
  `NodeShape`), then an optional `{ … }` of children, then an end.
  An end is `;`, a following `}`, the end of input, or a newline in
  `src[prev.end..next.start]` (comments count as trivia, so a `//`
  comment's newline ends the node). A time is `Int` alone, or `Int`
  `.` `Int` with the three spans adjacent and the fraction's text 1–3
  digits; an `Int` whose text has `_` is `BadTime`. In scenario mode the
  generic nodes are then checked into `At`s: top-level nodes must be
  `at`; children inputs, then at most one `expect` with at least one
  output, last. Errors recover to the next node end.
- [ ] **Step 4:** Run the tests. Expected: PASS. Then `cargo test -p
  jobo-syntax`: PASS. `cargo build -p jobo-syntax --target
  wasm32-unknown-unknown`: OK.
- [ ] **Step 5:** Commit `feat(syntax): read timelines (#77)`.

### Task 5: `jobo-syntax` — vector mode

**Files:** `src/parser/timeline.rs`, `tests/timeline.rs`.

**Interfaces:** `pub const VECTOR_NODES: &[&str]` in
`parser/timeline.rs`, re-exported: the vector-notation node names of
ch. 2 (Task 1, Step 3), exactly.

- [ ] **Step 1: Failing tests:**
  - `vector_nodes_parse_in_vector_mode`: TV 4.18's and TV 4.38's blocks
    from the converted ch. 4, read with `TimelineMode::Vector`: no
    diagnostics, `nodes` has the `physical` and `either` nodes.
  - `vector_nodes_are_named_in_scenario_mode`: `physical 0 { closes K0 }`
    in scenario mode → `UnknownNode { vector: true }`, rendered message
    contains "vector notation".
  - `unknown_names_are_errors_in_both_modes`: `wiggle K0` →
    `UnknownNode { vector: false }`.
  - `every_spec_block_reads`: every ` ```kdl ` block in `docs/spec`
    (path from `CARGO_MANIFEST_DIR`), vector mode, no diagnostics.
- [ ] **Step 2:** Run; expected FAIL (vector mode accepts nothing yet).
- [ ] **Step 3:** Implement: in vector mode, every node's name must be
  in the scenario vocabulary or `VECTOR_NODES`; shapes are not checked
  beyond that (the notation is not run, #127). `ats` stays empty.
- [ ] **Step 4:** Run; PASS. Commit `feat(syntax): vector notation in
  timelines`.

### Task 6: `scenario` blocks; `test` holds assertions; sema

**Files:**
- Modify: `crates/jobo-syntax/src/ast.rs` (`TopItem::Scenario(ScenarioBlock)`;
  `TestItem` loses `Line`, `Keyset`, `KeymapName`, `KeymapBody`,
  `DeferralCapacity`), `parser/test_block.rs` (renamed
  `parser/tests_and_scenarios.rs` if it reads better), `parser/item.rs`,
  `lexer/token.rs` (`Keyword::Scenario`), `lib.rs` (remove
  `parse_scenario`).
- Modify: `crates/jobo-sema/src/test_blocks.rs`,
  `crates/jobo-sema/src/scenario.rs`.
- Test: `crates/jobo-syntax/tests/items.rs`, `crates/jobo-sema/tests/test_blocks.rs`,
  `crates/jobo-sema/tests/scenario.rs`, and every test whose program
  holds scenario lines (list in Step 5).

**Interfaces:**
- `pub struct ScenarioBlock { pub name: Name, pub parts: Vec<ScenarioPart>, pub timeline: Timeline, pub span: Span }`
- `pub enum ScenarioPart { Keyset(Type), KeymapName(Expr), KeymapBody(MatchBody), DeferralCapacity(u64), Elided }`
- `jobo_sema::scenario(symbols: &Symbols, src: &str) -> Result<Scenario, Vec<Line>>`
  keeps its signature; `src` is now a timeline (scenario mode).
- `pub(crate) fn lines(symbols, ats: &[At], fallback: Span, out) -> Vec<ScenarioLine>`:
  an `at` with *n* inputs gives *n* `ScenarioLine`s at its time, the
  `expect` on the last (one line with no input if it has none). The IR
  and `jobo-scenario` do not change.

- [ ] **Step 1: Failing tests:**
  - syntax: `a_scenario_block` (parts then timeline; `timeline.span`
    starts at the first `at`), `scenario_parts_after_the_timeline_are_an_error`,
    `a_test_with_a_time_is_an_error` (`test t { 0ms press K0; }` →
    expected `assert`).
  - sema: `two_inputs_in_one_at_are_two_lines` (`at 50 { release K0;
    press K1 }` → lines at 50 000 µs, release then press, expect on the
    second); `an_at_time_not_greater_is_an_error` (`at 10 {…}` twice →
    `TimeOrder` at the second `at`'s time span, and `at 10` after
    `at 20`); `same_time_order_is_still_checked` (`at 50 { press K1;
    release K0 }` → `SameTimeOrder`); the existing alternation tests,
    rewritten.
- [ ] **Step 2:** Run `cargo test -p jobo-syntax -p jobo-sema`. Expected:
  compile errors / FAIL.
- [ ] **Step 3:** Implement. `TimeOrder` now fires for `≤`, at the `at`'s
  time span; `MixedTest` goes (a `test` cannot hold scenario parts any
  more: it is a syntax error). `Feature::TestBlock` `LeftOut` for
  `jobo run` input holding scenario parts disappears with them.
- [ ] **Step 4:** Rewrite the scenario strings in tests with a scratch
  script (lines → timelines, as Task 2 does for tables), then fix what
  it misses by hand. Files: `crates/jobo-syntax/tests/{fragment,items,lexer,messages,parts}.rs`,
  `crates/jobo-sema/tests/{eval,hardware,infer,scenario,spin,test_blocks}.rs`,
  `crates/jobo-scenario/tests/{behaviors_on_bytecode,functions,library,scenario,test_blocks}.rs`,
  `crates/jobo-cli/tests/cli.rs`, `crates/jobo-conformance/tests/run.rs`,
  the conformance programs with scenario tests (`conformance/ch03/tv-3-29.jobo`,
  `tv-3-30`, `ch04/tv-4-13`, `ch06/tv-6-36`, `tv-6-37`, `tv-6-40`,
  `tv-6-41`, `ch07/tv-7-15`, `tv-7-16`, `ch10/tv-10-32`,
  `ch11/tv-11-03`, `-04`, `-05`, `-22`, `-25`, `-27`), and any
  `crates/jobo-cli/tests/programs/*.jobo` the compiler now rejects.
  A test that asserted a diagnostic's column moves to the timeline's
  position of the same token.
- [ ] **Step 5:** `cargo test --workspace`. Expected: all pass except
  `jobo-conformance` drift and run tests that read tables (Task 9).
  Record which fail in the ledger.
- [ ] **Step 6:** Commit `feat: scenario blocks with timelines; test
  blocks hold assertions (#77)`.

### Task 7: `jobo test` and diagnostics in the CLI

- [ ] **Step 1:** Failing test in `crates/jobo-cli/tests/cli.rs`:
  `jobo_test_runs_a_scenario_block` (a program with one `scenario`
  that passes and one that misses an output: output names both, exit
  1), and `a_mismatch_points_at_the_at_node` (the mismatch line names
  the `at` time in ms, e.g. `at 120`).
- [ ] **Step 2:** Run; FAIL. **Step 3:** Make `crates/jobo-cli/src/test.rs`
  list scenarios by their block name, and write times in mismatches in
  ms as timelines do (`120`, `25.001`) via one helper
  `fn ms(micros: u64) -> String` in `jobo-cli`.
- [ ] **Step 4:** PASS. Commit `feat(cli): jobo test runs scenario blocks`.

### Task 8: `jobo run`: timeline in, timeline out

**Files:** `crates/jobo-cli/src/run.rs`, `crates/jobo-cli/src/timeline.rs`
(new), `crates/jobo-cli/tests/cli.rs`.

**Interfaces:** `pub fn write_timeline(lines: &[(u64, Vec<String>, Vec<String>)]) -> String`
in `timeline.rs`: (time µs, inputs as node text, outputs as node text) →
KDL text, one `at` per time, `at T { input }` on one line when it has
one input and no output, the multi-line form otherwise.

- [ ] **Step 1: Failing tests:**
  - `run_records_a_timeline`: input `at 0 { press K0 }\nat 120 { release K0 }`
    on a program `K0 => A` → stdout is exactly
    `"at 0 { press K0 }\nat 120 {\n    release K0\n    expect { kb A; kb }\n}\n"`,
    exit 0.
  - `timer_outputs_get_their_own_at`: tap-hold held to 200 with no input
    at 200 → an `at 200 { expect { kb LCtrl } }` node appears.
  - `run_output_reads_back` (Review Focus 5): feed the output of the
    first test back in → exit 0, same stdout.
  - `a_wrong_expect_exits_1`, and `vector_notation_is_refused`
    (`physical 0 { closes K0 }` → exit 1, stderr names vector notation).
- [ ] **Step 2:** FAIL. **Step 3:** Implement: parse with
  `jobo_sema::scenario`, run as today, then write the inputs given and
  the outputs observed with `write_timeline`. Replace the usage line's
  `<inputs|->` with `<timeline|->`. **Step 4:** PASS. Commit
  `feat(cli): jobo run reads and writes timelines (#77)`.

### Task 9: Conformance — cases in KDL, timelines from the specification

**Files:**
- Modify: `crates/jobo-conformance/src/{case,spec,run,drift,lists,lib,examples}.rs`;
  delete `src/table.rs` and `conformance/drift-allowlist.toml`.
- Modify: `crates/jobo-conformance/Cargo.toml` (`kdl`), root `Cargo.toml`.
- Convert: `conformance/ch*/tv-*.toml` → `tv-*.kdl` by a scratch script;
  `conformance/README.md`; compiler design §6.1, §6.4
  (`docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`).
- Test: `crates/jobo-conformance/tests/run.rs`, unit tests in each module.

**Interfaces:**
- `SpecVector.tables: Vec<Table>` → `SpecVector.timelines: Vec<SpecTimeline>`,
  `pub struct SpecTimeline { pub text: String, pub line: usize }` (the
  block's body and its first line in the chapter).
- `Case` (read with `kdl`): `id`, `kind`, `follows_from`, `needs`,
  `waits_for`, `boundary_only`, `static` (`verdict` property, child
  `warnings` with arguments, `findings` property), `test_block`
  (`passes` property), `spec_examples` (children `exclude id reason`).
  No `runs`. The same validation rules as today's `Case::validate`.
- `Checker::run_dynamic(program, timeline: &str)`: the doc says "a
  timeline (Rule 11.21)". `scenario_of` is deleted.

- [ ] **Step 1: Failing tests:**
  - `case.rs`: `parses_dynamic_case_kdl`, `static_case_kdl`,
    `unknown_node_is_rejected`, `runs_are_rejected` (a `run` node in a
    case file is an error: runs live in the specification).
  - `spec.rs`: `every_kdl_block_is_a_timeline` (TV 5.3 has two
    timelines, in order), `blocks_outside_dynamic_vectors_are_ignored`.
  - `run.rs` (tests): `a_dynamic_case_runs_the_spec_timelines` with a
    fake `Checker` that records the timelines it was given;
    `a_vector_node_in_a_run_case_fails` (Review Focus 4: a case without
    `waits_for` whose timeline has `physical` → `Failed`, not `Skipped`).
  - `drift.rs`: `a_dynamic_vector_without_a_timeline_is_drift` (unless
    it states its outputs in words, as TV 8.38: keep today's rule), and
    the existing pending/id/kind/follows_from tests on KDL cases.
  - `examples.rs`: `kdl_blocks_are_not_modules`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement; convert the case files
  with the script (`git mv` then rewrite, so history follows); drop
  `serde`/`toml` from `case.rs` (lists stay TOML). The CLI's checker
  parses a timeline with `jobo_sema::scenario`; a `BadScenario`
  carries the syntax error, so vector notation in a case that runs
  fails with it.
- [ ] **Step 4:** `cargo run -q -p jobo-cli -- conformance drift`:
  no drift. `cargo run -q -p jobo-cli -- conformance run`: the counts
  equal Task 0's, chapter by chapter. `cargo test --workspace`: PASS.
- [ ] **Step 5:** Commit `feat(conformance): case files in KDL; runs
  read from the specification (#77)`.

### Task 10: KDL check

**Files:** `crates/jobo-conformance/tests/kdl.rs`.

- [ ] **Step 1: Write the tests** (they pass or fail on the data, so
  first break one block by hand, e.g. `kb{A}` in a scratch copy, to see
  each fail):
  - `every_timeline_is_kdl`: every ` ```kdl ` block of `docs/spec`, every
    `conformance/**/*.kdl`, and the timeline span of every `scenario` in
    `conformance/**/*.jobo`, `std/**/*.jobo` and
    `crates/jobo-cli/tests/programs/*.jobo` (found with
    `jobo_syntax::parse_module`) parse with `kdl::KdlDocument::parse_v2`.
  - `both_parsers_read_the_same_tree`: for each timeline above, the
    `kdl` tree (names, arguments as strings or numbers, properties,
    children) equals `jobo_syntax::parse_timeline(…, Vector).tree.nodes`
    mapped the same way; times compare as `f64` ms against `micros /
    1000`.
- [ ] **Step 2:** Run; PASS on the real data, FAIL on the broken copy.
- [ ] **Step 3:** Commit `test(conformance): every timeline is KDL and
  reads the same in both parsers`.

### Task 11: Documents and finish

- [ ] **Step 1:** `CLAUDE.md` (if it mentions scenario lines),
  `docs/implementation/` pages that show `jobo run` input,
  `engine/bring-up/` programs if they hold scenarios, `jobo --help`
  text. Each updated; nothing else.
- [ ] **Step 2:** Full CI locally: fmt, clippy, `cargo test
  --workspace`, wasm build of the compiler crates, `cargo deny check`,
  conformance drift and run. Commit `docs: timelines in the guides`.
- [ ] **Step 3:** PR with the review guide: *must read* — ch. 2's
  vector notation (every node), Rule 11.21 and the scenario rule, the
  converted ch. 4 vectors; *skim* — the script-converted vectors (with
  the sample list from Task 2), parser and sema; *may skip* — the case
  file conversion and the rewritten test strings.
