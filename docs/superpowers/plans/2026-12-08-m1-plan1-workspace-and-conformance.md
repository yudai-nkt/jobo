# Milestone 1, Plan 1: Workspace and Conformance Infrastructure — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Cargo workspace with CI, and a conformance-suite infrastructure that reads the specification's test vectors and reports drift between them and the suite's case files.

**Architecture:** Two crates. `jobo-conformance` (library) reads `docs/spec/*.md` into `SpecVector`s, loads TOML case files into `Case`s, and compares the two (`drift::check`). `jobo-cli` (binary `jobo`) exposes `jobo conformance drift` and `jobo conformance list-vectors`. No compiler exists yet; every vector starts on the pending list.

**Tech Stack:** Rust stable 1.100, edition 2024; `serde` (derive), `toml`; GitHub Actions.

**Spec:** [docs/superpowers/specs/2026-12-08-jobo-compiler-design.md](../specs/2026-12-08-jobo-compiler-design.md) (§5.1, §6, §7), with the test-vector notation of [docs/spec/02-notation.md](../../spec/02-notation.md) ("Test vectors").

## Global Constraints

- Rust stable, edition 2024, toolchain pinned in `rust-toolchain.toml` to `1.100`.
- Dependencies: few and common (`serde`, `toml`); no others in this plan (no `clap`, no `anyhow`, no `regex`).
- Code is plain: no macros of our own, no lifetime-heavy APIs; owned `String`s are fine.
- `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- Documents, comments and commit messages in English (American spelling).
- Never commit the repository-root `README.md` (untracked, owner-managed). Stage files by path; never `git add -A` or `git add .`.
- Never use `grep`, `rg`, `egrep` or similar to search; use the editor's tools, `ast-grep`, or short Python scripts.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. A Follows-from sentence that wraps across lines, or is followed by a parenthetical containing numbers (TV 4.29: "Rules 3.15, 4.22. (The tap of `G` at 60–70 …)"), must yield exactly its rules — tested in Task 2.
2. Parentheses that are syntax (`step(E0, cw)`, `led(Caps, on)`, `ind(CapsInd, on)`, `bootloader(RightHalf)`) must survive cell normalization, while spaced explanations (`— (deferred by K0)`, `(timer)`) are removed — tested in Task 3.
3. Spec files with CRLF line endings or trailing spaces must parse the same — tested in Task 2.
4. Two case files for one vector, and a file whose name disagrees with its `id`, must be reported, not silently merged — tested in Task 4 and Task 5.
5. A vector that is both on the pending list and has a file, and an allowlist entry for a table that now parses, must be reported — tested in Task 5.

---

## File structure

```
Cargo.toml                         workspace manifest
rust-toolchain.toml
.gitignore                         /target
.github/workflows/ci.yml
crates/jobo-conformance/
  Cargo.toml
  src/lib.rs                       module declarations, re-exports, Error
  src/num.rs                       SpecNum (rule and vector numbers)
  src/spec.rs                      reading test vectors from docs/spec
  src/table.rs                     dynamic tables: Row, Table, normalization
  src/case.rs                      case files: Case, Kind, StaticExpect, loading, validation
  src/lists.rs                     pending.toml, drift-allowlist.toml, implemented.toml
  src/drift.rs                     Drift and check()
  tests/fixtures/…                 small fake spec and case trees for drift tests
crates/jobo-cli/
  Cargo.toml
  src/main.rs                      `jobo conformance drift|list-vectors`
conformance/
  README.md                        layout and case format
  pending.toml                     every vector, initially
  drift-allowlist.toml             empty, initially
  implemented.toml                 no rules, initially
```

---

### Task 1: Workspace, toolchain and CI

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `.gitignore`, `.github/workflows/ci.yml`
- Create: `crates/jobo-conformance/Cargo.toml`, `crates/jobo-conformance/src/lib.rs`
- Create: `crates/jobo-cli/Cargo.toml`, `crates/jobo-cli/src/main.rs`

**Interfaces:**
- Produces: workspace members `crates/jobo-conformance` (lib, package `jobo-conformance`) and `crates/jobo-cli` (package `jobo-cli`, binary `jobo`); `jobo_conformance::Error`.

- [ ] **Step 1: Write the workspace files**

`Cargo.toml`: `[workspace] members = ["crates/*"]`, `resolver = "3"`; `[workspace.package] edition = "2024"`, `rust-version = "1.100"`; `[workspace.dependencies] serde = { version = "1", features = ["derive"] }`, `toml = "0.9"` (or the current major); `[workspace.lints.clippy] all = "warn"`. Each crate uses `edition.workspace = true` and `[lints] workspace = true`.

`rust-toolchain.toml`:
```toml
[toolchain]
channel = "1.100"
components = ["rustfmt", "clippy"]
```

`.gitignore`: `/target`.

- [ ] **Step 2: Define the error type in `crates/jobo-conformance/src/lib.rs`**

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error { pub message: String }
impl std::fmt::Display for Error { /* writes message */ }
impl std::error::Error for Error {}
```
Plus a unit test `error_displays_message` asserting `Error { message: "x".into() }.to_string() == "x"`.

- [ ] **Step 3: Write `crates/jobo-cli/src/main.rs`** printing a usage line and exiting with status 2 when given no recognized subcommand (subcommands come in Task 6).

- [ ] **Step 4: Write `.github/workflows/ci.yml`**

On `push` to `main` and on `pull_request`. One job on `ubuntu-latest`: checkout; `rustup show` (installs the pinned toolchain); `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`. (Task 6 adds the drift step.)

- [ ] **Step 5: Verify locally**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
Expected: all pass; one test (`error_displays_message`) runs.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml rust-toolchain.toml .gitignore .github/workflows/ci.yml crates/jobo-conformance crates/jobo-cli
git commit -m "build: add the Cargo workspace and CI"
```

---

### Task 2: Reading test vectors from the specification

**Files:**
- Create: `crates/jobo-conformance/src/num.rs`, `crates/jobo-conformance/src/spec.rs`
- Modify: `crates/jobo-conformance/src/lib.rs` (declare modules, re-export)

**Interfaces:**
- Consumes: `Error` (Task 1); `Table` and `table::parse_table` (Task 3) — in this task `SpecVector.table` is filled by a stub returning `None`; Task 3 replaces it.
- Produces:
  - `num::SpecNum { pub chapter: u8, pub number: u8 }`: `Copy, Eq, Ord, Hash, Debug`; `FromStr` for `"5.10"`; `Display` writes `"5.10"`; serde (de)serializes as that string.
  - `num::Kind { Static, Dynamic, TestBlock }`: `Copy, Eq, Debug`; serde names `"static"`, `"dynamic"`, `"test-block"`; the heading's `test block` maps to `TestBlock`. Case files (Task 4) use the same type.
  - `spec::SpecVector { pub id: SpecNum, pub title: String, pub kind: Kind, pub follows_from: Vec<SpecNum>, pub table: Option<Table>, pub file: String, pub line: usize }`
  - `spec::parse_chapter(text: &str, file: &str) -> Result<Vec<SpecVector>, Error>`
  - `spec::read_spec(spec_dir: &std::path::Path) -> Result<Vec<SpecVector>, Error>` — reads every `NN-*.md` (two digits) in name order, concatenates results, and errors on a duplicate vector id.

Heading form, from ch. 2: `### TV <ch>.<n> — <title> *(<kind>)*`, kind one of `static`, `dynamic`, `test block`. A vector's body runs to the next line starting with `### ` or `## `. Line endings are normalized (`\r\n` → `\n`) and trailing spaces ignored before parsing.

Follows-from: join the body's lines with single spaces; take the text after `Follows from:` up to the first `.` that is followed by whitespace or ends the text (a `.` between digits does not end it). In that text, every number `a.b`, and every range `a.b–c.d` or `a.b–d` (en dash), not immediately preceded by `TV `, is a rule; ranges expand to every number in between, within one chapter. Order of the result: as written, ranges expanded in place, duplicates removed.

- [ ] **Step 1: Write the failing tests** (in `spec.rs`, `#[cfg(test)]`)

```rust
fn spec_dir() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec") }

#[test] fn reads_every_vector() {
    let v = read_spec(&spec_dir()).unwrap();
    assert_eq!(v.len(), 365);
    let count = |k| v.iter().filter(|x| x.kind == k).count();
    assert_eq!((count(Kind::Static), count(Kind::Dynamic), count(Kind::TestBlock)), (209, 144, 12));
}
#[test] fn follows_from_plain() {   // TV 5.6
    let v = find("5.6"); assert_eq!(nums(&v.follows_from), ["5.5", "5.6", "5.7", "5.10"]);
}
#[test] fn follows_from_range() {   // TV 11.1: "Rules 11.1–11.21."
    let v = find("11.1"); assert_eq!(v.follows_from.len(), 21);
    assert_eq!(v.follows_from[0].to_string(), "11.1"); assert_eq!(v.follows_from[20].to_string(), "11.21");
}
#[test] fn follows_from_stops_at_sentence_end() {   // TV 4.29
    let v = find("4.29"); assert_eq!(nums(&v.follows_from), ["3.15", "4.22"]);
}
#[test] fn crlf_and_trailing_spaces_parse_the_same() {
    let text = "### TV 3.1 — A name *(static)*  \r\n\r\nFollows from: Rule 3.1.  \r\n";
    let v = parse_chapter(text, "x.md").unwrap();
    assert_eq!(v[0].kind, Kind::Static); assert_eq!(nums(&v[0].follows_from), ["3.1"]);
}
#[test] fn kind_test_block() { assert_eq!(find("6.38").kind, Kind::TestBlock); }
#[test] fn duplicate_ids_are_an_error() {
    let text = "### TV 3.1 — a *(static)*\nFollows from: Rule 3.1.\n### TV 3.1 — b *(static)*\nFollows from: Rule 3.1.\n";
    assert!(parse_chapter(text, "x.md").is_err());
}
#[test] fn spec_num_round_trips() { assert_eq!("5.10".parse::<SpecNum>().unwrap().to_string(), "5.10"); }
```
(`find(id)` reads the spec and returns the vector; `nums` maps to strings.)

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p jobo-conformance spec::`
Expected: FAIL to compile (`read_spec` not defined).

- [ ] **Step 3: Implement `SpecNum`, `Kind`, `parse_chapter` and `read_spec`** by hand-written string scanning (no `regex` crate).

- [ ] **Step 4: Run the tests**

Run: `cargo test -p jobo-conformance spec::`
Expected: PASS (8 tests).

- [ ] **Step 5: Commit**

```bash
git add crates/jobo-conformance/src
git commit -m "feat(conformance): read test vectors from the specification"
```

---

### Task 3: Dynamic tables

**Files:**
- Create: `crates/jobo-conformance/src/table.rs`
- Modify: `crates/jobo-conformance/src/spec.rs` (fill `SpecVector.table` for dynamic vectors)

**Interfaces:**
- Produces:
  - `table::Row { pub t: String, pub input: Option<String>, pub outputs: Vec<String> }` — `Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize`; shared with case files (Task 4), where `input` may be absent and `outputs` defaults to empty.
  - `table::Table { Rows(Vec<Row>), Unparseable(String) }` — the `String` says why.
  - `table::parse_table(lines: &[&str]) -> Table` — `lines` are the table's lines, header first.
  - `table::normalize_cell(cell: &str) -> String`
  - `table::split_outputs(cell: &str) -> Vec<String>`

Rules, from ch. 2 "Tables":
- A table is the first block of consecutive lines starting with `|` in a dynamic vector's body; the second line is the alignment row and is skipped. A dynamic vector with no table gets `table: None`.
- The header must be exactly three columns: `t (ms)`, `input`, and `expected output` or `committed output`. Any other header is `Unparseable("columns: …")`.
- `normalize_cell`: remove backticks; remove every parenthesized group that starts the cell or follows whitespace, together with the whitespace before it (a group directly after an identifier, as in `step(E0, cw)`, stays); collapse runs of whitespace to one space; trim.
- After normalization, `—` or an empty cell means none: `input: None`, or no outputs.
- The `t` cell must be a decimal number (digits, optionally `.` and digits); anything else (a range `0–50`, `—`) makes the whole table `Unparseable("time …")`, except the special table whose only row is `— | — | —`, which is `Rows(vec![])` (a run with no input).
- `split_outputs` splits on commas that are outside `{}` and `()`, trimming each part.

- [ ] **Step 1: Write the failing tests** (in `table.rs`)

```rust
#[test] fn tv_5_6_rows() {
    let v = spec_vector("5.6");
    let Some(Table::Rows(rows)) = v.table else { panic!() };
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0], Row { t: "0".into(), input: Some("press K0".into()), outputs: vec![] });
    assert_eq!(rows[2].outputs, ["kb{LShift}", "kb{LShift, B}", "kb{LShift}"]);
}
#[test] fn syntax_parentheses_stay() {
    assert_eq!(normalize_cell(" step(E0, cw) "), "step(E0, cw)");
    assert_eq!(normalize_cell("led(Caps, on)"), "led(Caps, on)");
    assert_eq!(split_outputs("ind(CapsInd, on), bootloader(RightHalf)"), ["ind(CapsInd, on)", "bootloader(RightHalf)"]);
}
#[test] fn explanations_are_removed() {
    assert_eq!(normalize_cell("— (deferred by K0)"), "—");
    assert_eq!(normalize_cell("(timer)"), "");
    assert_eq!(normalize_cell("release K1 (made up)"), "release K1");
}
#[test] fn timer_row_has_no_input() {
    let rows = rows_of("5.11");
    assert!(rows.iter().any(|r| r.input.is_none()));
}
#[test] fn extra_columns_are_unparseable() { assert!(matches!(spec_vector("4.28").table, Some(Table::Unparseable(_)))); }
#[test] fn time_ranges_are_unparseable() { assert!(matches!(spec_vector("9.6").table, Some(Table::Unparseable(_)))); }
#[test] fn fractional_times_parse() {
    let t = parse_table(&["| t (ms) | input | expected output |", "|---:|---|---|", "| 50.5 | press K0 | — |"]);
    assert!(matches!(t, Table::Rows(ref r) if r[0].t == "50.5"));
}
#[test] fn empty_run_table() {
    let t = parse_table(&["| t (ms) | input | expected output |", "|---:|---|---|", "| — | — | — |"]);
    assert_eq!(t, Table::Rows(vec![]));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p jobo-conformance table::`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `table.rs` and call `parse_table` from `spec.rs` for dynamic vectors**

- [ ] **Step 4: Run all tests**

Run: `cargo test -p jobo-conformance`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/jobo-conformance/src
git commit -m "feat(conformance): read dynamic tables"
```

---

### Task 4: Case files

**Files:**
- Create: `crates/jobo-conformance/src/case.rs`
- Modify: `crates/jobo-conformance/Cargo.toml` (`serde`, `toml` from the workspace), `src/lib.rs`

**Interfaces:**
- Consumes: `SpecNum`, `Kind` (Task 2); `Row` (Task 3).
- Produces:
  - `case::Verdict { Accepted, Warning, Error }` — serde names `"accepted"`, `"warning"`, `"error"`.
  - `case::StaticExpect { pub verdict: Verdict, #[serde(default)] pub warnings: Vec<String>, pub findings: Option<u32> }`
  - `case::TestBlockExpect { pub passes: bool }`
  - `case::Case { pub id: SpecNum, pub kind: Kind, pub follows_from: Vec<SpecNum>, #[serde(default)] pub boundary_only: bool, pub program: String, #[serde(rename = "static")] pub static_expect: Option<StaticExpect>, pub rows: Option<Vec<Row>>, pub test_block: Option<TestBlockExpect> }` — `#[serde(deny_unknown_fields)]`.
  - `case::Case::validate(&self) -> Result<(), Error>`: a static case has `static` and no `rows`/`test_block`; a dynamic case has `rows` (possibly empty) and neither of the others; a test-block case has `test_block` only; `program` is not empty.
  - `case::expected_path(id: SpecNum) -> String` — `"ch05/tv-5-06.toml"` for `5.6` (chapter two digits, number two digits).
  - `case::load_cases(dir: &Path) -> Result<Vec<(String, Case)>, Error>` — reads every `*.toml` under `dir/chNN/`, returns each with its path relative to `dir`; errors if a file fails to parse or validate, if its path differs from `expected_path(case.id)`, or if two files have the same id. Files at `dir`'s top level (`pending.toml` and the others) are not cases.

Example file (also the one used in the README):
```toml
id = "5.6"
kind = "dynamic"
follows_from = ["5.5", "5.6", "5.7", "5.10"]
program = """
…complete program…
"""

[[rows]]
t = "0"
input = "press K0"

[[rows]]
t = "70"
input = "release K1"
outputs = ["kb{LShift}", "kb{LShift, B}", "kb{LShift}"]
```

- [ ] **Step 1: Write the failing tests** (in `case.rs`, using `tempfile`-free temp dirs under `std::env::temp_dir()` with a unique name per test)

```rust
#[test] fn parses_dynamic_case() { let c: Case = toml::from_str(EXAMPLE).unwrap(); c.validate().unwrap(); assert_eq!(c.rows.unwrap()[1].outputs.len(), 3); }
#[test] fn static_case_needs_static_section() { /* kind = "static", no [static] → validate() is Err */ }
#[test] fn unknown_field_is_rejected() { /* extra key `expect = 1` → toml::from_str is Err */ }
#[test] fn expected_path_pads() { assert_eq!(expected_path("5.6".parse().unwrap()), "ch05/tv-5-06.toml"); assert_eq!(expected_path("11.27".parse().unwrap()), "ch11/tv-11-27.toml"); }
#[test] fn misnamed_file_is_an_error() { /* write EXAMPLE to ch05/tv-5-07.toml → load_cases is Err mentioning both paths */ }
#[test] fn duplicate_id_is_an_error() { /* EXAMPLE in ch05/tv-5-06.toml and, with id changed only in a copy named ch05/tv-5-06b.toml → Err */ }
```
(The duplicate case is caught by the path rule or the id rule; the test asserts only that loading fails.)

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p jobo-conformance case::`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `case.rs`**

- [ ] **Step 4: Run all tests**

Run: `cargo test -p jobo-conformance`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/jobo-conformance
git commit -m "feat(conformance): load and validate case files"
```

---

### Task 5: Lists and the drift check

**Files:**
- Create: `crates/jobo-conformance/src/lists.rs`, `crates/jobo-conformance/src/drift.rs`
- Create: `crates/jobo-conformance/tests/drift.rs`, fixtures under `crates/jobo-conformance/tests/fixtures/`
- Modify: `src/lib.rs`

**Interfaces:**
- Consumes: `SpecVector`, `read_spec` (Task 2), `Table` (Task 3), `Case`, `load_cases` (Task 4).
- Produces:
  - `lists::Pending { pub vectors: Vec<SpecNum> }` — file `pending.toml`: `vectors = ["3.1", …]`.
  - `lists::Allowlist { pub entry: Vec<AllowEntry> }`, `AllowEntry { pub id: SpecNum, pub reason: String }` — file `drift-allowlist.toml`: `[[entry]]` tables.
  - `lists::Implemented { pub rules: Vec<SpecNum> }` — file `implemented.toml`: `rules = []`. (Read by later plans; loaded and validated here so the file exists and parses.)
  - `lists::load_lists(dir: &Path) -> Result<(Pending, Allowlist, Implemented), Error>` — each file is required.
  - `drift::Drift` (`Debug, PartialEq`), variants: `MissingCase(SpecNum)`, `UnknownVector { path: String, id: SpecNum }`, `PendingButPresent(SpecNum)`, `PendingUnknown(SpecNum)`, `KindMismatch { id: SpecNum, spec: Kind, case: Kind }`, `FollowsFromMismatch { id: SpecNum, spec: Vec<SpecNum>, case: Vec<SpecNum> }`, `RowsMismatch { id: SpecNum, row: usize, spec: Option<Row>, case: Option<Row> }`, `UnparseableNotAllowed { id: SpecNum, reason: String }`, `StaleAllowEntry(SpecNum)`. `Display` gives one line each, naming the vector.
  - `drift::check(spec: &[SpecVector], cases: &[(String, Case)], pending: &Pending, allow: &Allowlist) -> Vec<Drift>`, sorted by vector id.
  - `drift::check_tree(spec_dir: &Path, conformance_dir: &Path) -> Result<Vec<Drift>, Error>` — reads, loads and checks.

Semantics (design §6.4):
- each spec vector has a case or is pending (else `MissingCase`); each case and each pending id names a spec vector (else `UnknownVector` / `PendingUnknown`); pending and present together is `PendingButPresent`;
- for a vector with a case: kinds equal; `follows_from` equal as lists; for a dynamic vector whose table is `Rows`, rows compared index by index (a missing row on either side is reported with `None`); a spec table that is `Unparseable` and whose id is not allowlisted is `UnparseableNotAllowed` (rows are then not compared);
- an allowlist entry is stale if its vector does not exist, is not dynamic, or has a table that parses.

- [ ] **Step 1: Write the failing tests** in `tests/drift.rs`, against fixture trees: `tests/fixtures/spec/03-a.md` holding three small vectors (`3.1` static, `3.2` dynamic with a two-row table, `3.3` dynamic with a time range), and one conformance tree per test under `tests/fixtures/<name>/`.

```rust
#[test] fn clean_tree_has_no_drift()            // 3.1 and 3.2 have matching cases, 3.3 pending   → vec![]
#[test] fn missing_case_is_reported()           // 3.2 neither present nor pending                → [MissingCase(3.2)]
#[test] fn pending_and_present_is_reported()    // 3.1 has a case and is pending                  → [PendingButPresent(3.1)]
#[test] fn changed_row_is_reported()            // 3.2's case changes row 1's outputs              → [RowsMismatch { row: 1, .. }]
#[test] fn follows_from_mismatch_is_reported()  // 3.1's case lists ["3.2"]                       → [FollowsFromMismatch { .. }]
#[test] fn unparseable_table_needs_allowlist()  // 3.3 has a case, not allowlisted                → [UnparseableNotAllowed { .. }]; allowlisted → []
#[test] fn stale_allowlist_entry_is_reported()  // allowlist names 3.2, whose table parses        → [StaleAllowEntry(3.2)]
#[test] fn real_tree_reads() { /* check_tree on docs/spec and conformance/ returns Ok (its contents are Task 6's) */ }
```
Each test asserts the exact `Vec<Drift>`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p jobo-conformance --test drift`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `lists.rs` and `drift.rs`**

- [ ] **Step 4: Run all tests**

Run: `cargo test -p jobo-conformance`
Expected: PASS except `real_tree_reads`, which needs Task 6's files (mark it `#[ignore]` until Task 6 and remove the mark there).

- [ ] **Step 5: Commit**

```bash
git add crates/jobo-conformance
git commit -m "feat(conformance): check drift between the suite and the specification"
```

---

### Task 6: The `jobo conformance` command and the initial suite

**Files:**
- Modify: `crates/jobo-cli/src/main.rs`, `crates/jobo-cli/Cargo.toml` (depends on `jobo-conformance`)
- Create: `conformance/README.md`, `conformance/pending.toml`, `conformance/drift-allowlist.toml`, `conformance/implemented.toml`
- Modify: `.github/workflows/ci.yml`, `crates/jobo-conformance/tests/drift.rs` (un-ignore `real_tree_reads`)

**Interfaces:**
- Consumes: `read_spec` (Task 2), `check_tree` (Task 5).
- Produces: `jobo conformance drift [--root DIR]` — prints each drift on its own line and a final count; exit status 0 with no drift, 1 with drift, 2 on a usage or read error. `jobo conformance list-vectors [--root DIR]` — prints every vector id, one per line, in order. `--root` defaults to the current directory; the spec is `ROOT/docs/spec`, the suite `ROOT/conformance`. Arguments are parsed by hand from `std::env::args`.

- [ ] **Step 1: Write the failing test** in `crates/jobo-cli/tests/cli.rs`

```rust
#[test] fn list_vectors_prints_365_lines() { /* run env!("CARGO_BIN_EXE_jobo") with ["conformance", "list-vectors", "--root", <repo root>] → status 0, 365 lines, first "3.1" */ }
#[test] fn drift_on_repo_is_clean() { /* ["conformance", "drift", "--root", <repo root>] → status 0 */ }
#[test] fn unknown_subcommand_exits_2() { /* ["frobnicate"] → status 2 */ }
```
(The first vector of the specification is TV 3.1; check with `list-vectors` once implemented and adjust the assertion only if the specification says otherwise.)

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p jobo-cli`
Expected: FAIL (`list-vectors` not implemented).

- [ ] **Step 3: Implement the subcommands**

- [ ] **Step 4: Create the suite's files**

`conformance/pending.toml`: every vector, generated once with `cargo run -q -p jobo-cli -- conformance list-vectors` and written as `vectors = [ … ]`, one id per line. `conformance/drift-allowlist.toml`: a comment explaining entries, no entries. `conformance/implemented.toml`: a comment saying it mirrors `docs/implementation/order.md`, and `rules = []`.

`conformance/README.md` (English, short): what the suite is (design §6), the layout (`chNN/tv-N-MM.toml`), the case format with the example from Task 4, the meaning of the three list files, and how to run `jobo conformance drift`. It states that a case's `program` is complete, with chapter defaults and the vector's setup expanded, and that rows use the syntax of a test-block line (Rule 11.21).

- [ ] **Step 5: Add the drift step to CI**: after the tests, `cargo run -q -p jobo-cli -- conformance drift`.

- [ ] **Step 6: Run everything**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo run -q -p jobo-cli -- conformance drift`
Expected: all pass; the drift command prints `0 drifts`.

- [ ] **Step 7: Commit**

```bash
git add crates/jobo-cli crates/jobo-conformance/tests conformance .github/workflows/ci.yml
git commit -m "feat(cli): add jobo conformance drift and the initial suite"
```

---

## After the plan

Open one pull request for the branch (`feat/conformance-infrastructure`), with a review guide: must read — `conformance/README.md` (the case format the owner will review in later plans) and the drift rules (Task 5's semantics); skim — the CLI; may skip — workspace and CI files. CI must be green before the owner is asked to merge.
