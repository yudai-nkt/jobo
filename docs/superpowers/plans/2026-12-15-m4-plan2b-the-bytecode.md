# Milestone 4, Plan 2b: The Bytecode — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a lowered program can be written as bytecode, a sequence of bytes that a `no_std` reader without an allocator gives back unchanged, so the device can run the program from flash.

**Architecture:**
- **A new crate, `jobo-bytecode`** (`no_std`, no allocator, no dependencies). It holds the format, its constants and a zero-copy reader, `Bytecode`, over a byte slice. The device and plan 2c's interpreter depend on it alone.
- **The encoder and its inverse live in `jobo-ir`.**
  - `to_bytecode(&Program) -> Vec<u8>` writes the bytecode.
  - `from_bytecode(&Bytecode) -> Option<Program>` rebuilds the program from it. It exists for the tests and for tools.
  - The round trip `from_bytecode(to_bytecode(p)) == p` is the main test, run on every accepted conformance program.
- **The format is words.** The bytecode is a sequence of little-endian `u32` words. References are word offsets into its sections, and `NONE` (`u32::MAX`) stands for an absent reference. The reader checks every read against the bounds and returns `None` instead of panicking.

**Tech Stack:** Rust; `jobo-bytecode` (new), `jobo-ir`, `jobo-interp` (tests only).

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md), §5.2 (cited as "design §n"); the IR as plan 2a left it.

## Decisions made while planning (for the owner's review)

- **Crate split, Claude's call (design §10 left it to the builder).**
  - `jobo-bytecode` depends on nothing.
  - `jobo-ir` depends on `jobo-bytecode` for the format's constants.
  - The interpreter will depend on `jobo-bytecode` only, so the device never links the IR's `Vec`s.
- **Words, not bytes.**
  - Every field is a `u32`. That wastes some flash, which a 1 MB part does not notice.
  - In exchange, the reader is one bounds-checked read, there are no varints, and the encoder is easy to check against this document.
- **Constants go in a pool.**
  - A constant without a behavior inside is written with `Program::encode` (plan 2a), at its node's type.
  - A constant with a behavior inside (`bootloader`, `reset`, an output item as a behavior, a declared behavior with arguments) is written structurally, as in the format below.
  - Plan 2c turns structural behavior constants into its structure numbers.
- **The header reserves what later plans fill.**
  - The target MCU and bootloader are `0` for now (plan 6).
  - The storage sizes of design §5.3 are absent until plan 3, which bumps `VERSION`.
- **Symbols, scenarios and tests are not in the bytecode.** They are host-only.
- **Checksum:** CRC-32 (IEEE 802.3, the zlib one), over every word after the checksum word.
  - Small and well known: `crc32(b"123456789") == 0xCBF4_3926`.
  - Written bit by bit, without a table, to keep the device code small.
  - Alternatives weighed: none (a cut-short write goes unnoticed), Adler-32 or Fletcher (weak on short data), CRC-16 (1 in 65 536 misses, many variants), CRC-32C (as good, but less common in tools; Cortex-M4 has no instruction for it either), SHA-256 (guards against tampering, which is not the aim; much larger code). CRC-32 catches accidental damage and is in every language's standard tools.

## The format

> **Changed during execution.** The reference is now `docs/implementation/bytecode-format.md`. It differs from the draft below in these points:
> - refs are relative to the section they point into;
> - structural constants name their parts by ref;
> - a declared behavior's arguments carry their types;
> - wait outcomes are a fixed 3 words;
> - children come before parents;
> - value patterns carry their type;
> - two limits were added, `MAX_DEPTH` and `MAX_TYPE_NODES`.

All words are little-endian `u32`. A *ref* is a word offset from the start of the bytecode. `NONE = 0xFFFF_FFFF`.

**Header** (words 0–7, then the section table):

| word | content |
|---|---|
| 0 | `MAGIC = 0x4F42_4F4A` (the bytes `J O B O`) |
| 1 | `VERSION = 1` |
| 2 | length of the bytecode in words |
| 3 | CRC-32 of the bytes of words 4 to the end |
| 4 | target MCU (0: none) |
| 5 | target bootloader (0: none) |
| 6 | number of sections, `SECTIONS = 10` |
| 7 | reserved, 0 |
| 8 … | per section, in this order: its ref and its length in words |

**Sections**, in order (the table has ten entries; the tenth is reserved for the storage sizes of plan 3 and is `(0, 0)` until then):
1. **Info:** `keys, encoders, indicators, halves, deferral_capacity, behavior_data, keymap`.
2. **Types:** a count *n*, *n* refs, then each type: `[tag, …]`.
   - Tags 0–14: `Unit, Bool, Int, Duration, HostKey, Modifier, Consumer, HostLed, Intent, Output, Source, Key, Half, Behavior, Function`.
   - 15 `Enum`: `[15, id, nvariants, then per variant: nfields, field types…]`.
   - 16 `Record`: `[16, id, nfields, field types…]`.
   - 17 `Set`: `[17, elem]`.
   - 18 `Option`: `[18, inner]`.
3. **Constants:** a word pool.
   - A behavior-free constant is `words(ty)` words.
   - A behavior constant is `[0 Hold, output words(2)]`, `[1 Bootloader]`, `[2 Reset]`, or `[3 Decl, id, n, then per argument its constant]`, with each argument read at the behavior's parameter type.
   - Constants that contain behaviors inside records, options and variants nest the same way.
4. **Expressions:** a node pool. Each node is `[tag, ty, …]`. The ExprKind tags, in declaration order from 0:
   - `Const [ref]`, `Local [slot]`
   - `Call [func, n, args…]`, `CallValue [callee, n, args…]`
   - `Unary [op, x]`, `Binary [op, l, r]`, `Field [x, i]`
   - `Record [id, n, es…]`, `Variant [id, v, n, es…]`, `Set [n, es…]`
   - `If [c, t, o]`, `Match [head, n, then per arm: pattern, guard|NONE, body]`
   - `Block [n, stmts (3 words each)…, tail|NONE]`
   - `While [c, b]`, `For [var, start, end, body]`
   - `Coerce [kind, x]`, `Host [code]` (LED index, or `0x100` for suspended)
   - `Behavior [id, site, n, args…]`, `Intent [key, add, suppress]`, `Return [x]`
   - `SelfSource []`, `State [var]`, `BaseValue [var]`

   Operators and coercions are numbered in their enums' declaration order.
   **Statements** are not a section: they are inline in `Block` nodes and behavior blocks, always 3 words, `[tag, a, expr]`. Tags 0–9: `Let(slot), Assign(slot), Claim, End, Tap, Take, Write(var), Scoped(var), ScopedAdd(var), Eval`. An unused field is 0, and `Take`'s expr is `NONE`.
5. **Patterns:** a node pool.
   - `Wild [0]`, `Bind [1, slot]`, `Value [2, ty, constref]`
   - `Variant [3, id, v, n, subs…]`, `Record [4, id, n, subs…]`
   - `Some [5, sub]`, `None [6]`
   - `SourceKey [7, key]`, `SourceOfKey [8, sub]`, `Or [9, n, subs…]`
6. **Functions:** a count, refs, then each function: `[params, locals, result, body, local types…]`.
7. **Bindings:** the same form as functions.
8. **Behaviors:** a count, refs, then each behavior: `[params, locals, entry, nblocks, local types…, block refs…]`. A block is `[nstmts, stmts…, term]`, where the term is inline:
   - `Goto [0, b]`, `If [1, e, t, o]`
   - `Match [2, head, n, then per arm: pattern, guard|NONE, block]`
   - `Wait [3, deferring, n, then per arm: outcome, guard|NONE, block, then timeout: duration|NONE, guard|NONE, block]`
   - `Finish [4]`, `Become [5, tap, target]`, `Bootloader [6]`, `Reset [7]`

   Outcomes:
   - `Press [0, subject]`, `Release [1, subject]`
   - `Led [2, led, on]`, where `on` is 0 for off, 1 for on and 2 for either
   - `Suspend [3]`, `Resume [4]`, `Full [5]`

   Subjects:
   - `SelfSource [0]`
   - `Other [1, pattern|NONE]`, `Source [2, pattern]`, `Deferred [3, pattern|NONE]`

9. **States:** a count, then per state `[ty, constref]`.
10. **Reserved** for plan 3's storage sizes.

## Global Constraints

- `jobo-bytecode` is `#![no_std]`, uses no allocator and has no dependencies. It is a compiler crate in CLAUDE.md's sense:
  - no `format!`, `write!`, print macros or `to_string`;
  - a `clippy.toml` copied from `jobo-syntax`'s;
  - CI's wasm32 clippy step and thumbv7em clippy step both name it;
  - it never panics on any input: every read is checked.
- No behavior of the compiler or interpreter changes in this plan. Conformance stays 263 passed, 0 failed, 19 skipped.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, the wasm32 and thumbv7em clippy steps, `cargo fmt --all --check` and `cargo-deny check licenses bans sources` pass after every task.

## Review Focus

1. A garbled bytecode whose checksum was recomputed to match (a flipped word, a reference past the end, a count larger than the section): every reader method returns `None` or a value, and never panics (Task 4, test `garbled_bytecode_does_not_panic`).
2. Bytecode cut short, and one longer than its length word says (Task 1, tests `truncated_image_is_rejected` and `length_mismatch_is_rejected`).
3. A constant that holds a behavior inside a record or an option (Task 2, test `behavior_constants_round_trip`).
4. A `Block` with no tail, a `Match` arm without a guard, a `Wait` without a timeout, and a `Subject::Other(None)`: `NONE` round-trips to `None` (Tasks 2 and 3).
5. A program with no functions, behaviors or states besides the keymap: every count is 0 and the bytecode still validates (Task 2, test `a_minimal_program_round_trips`).

---

### Task 1: The `jobo-bytecode` crate, the header and the checksum

**Files:**
- Create: `crates/jobo-bytecode/{Cargo.toml,clippy.toml,src/lib.rs,src/format.rs,src/crc.rs}`
- Create: `docs/implementation/bytecode-format.md`: this plan's "The format" section, written as reference (English, no plan wording)
- Modify: `Cargo.toml` (workspace dependency `jobo-bytecode`), `.github/workflows/ci.yml` (add `-p jobo-bytecode` to the wasm32 step, and add it to the thumbv7em step)
- Test: `crates/jobo-bytecode/tests/header.rs`

**Interfaces:**
- Produces, in `jobo-bytecode`:
  - `pub const MAGIC: u32 = 0x4F42_4F4A; pub const VERSION: u32 = 1; pub const SECTIONS: u32 = 10; pub const NONE: u32 = u32::MAX; pub const HEADER: u32 = 8;`
  - `pub enum Section { Info, Types, Constants, Exprs, Patterns, Functions, Bindings, Behaviors, States, Reserved }`, in the table's order.
  - `pub fn crc32(bytes: &[u8]) -> u32`.
  - `pub enum BytecodeError { TooShort, Magic, Version, Length, Checksum, Section }`.
  - `pub struct Bytecode<'a>` with:
    - `pub fn new(bytes: &'a [u8]) -> Result<Bytecode<'a>, BytecodeError>`, which checks the magic, version, length (`bytes.len() == 4 * length`), checksum, and that every section lies within the bytecode;
    - `pub fn word(&self, at: u32) -> Option<u32>`;
    - `pub fn section(&self, s: Section) -> (u32, u32)`, its ref and length.
  - `pub struct Info { pub keys: u16, pub encoders: u16, pub indicators: u16, pub halves: u16, pub deferral_capacity: u32, pub behavior_data: u32, pub keymap: u32 }` and `Bytecode::info(&self) -> Option<Info>`.
  - A test helper (`pub fn seal(words: &mut [u32])`, which fills the length and checksum words) is exported, because `jobo-ir`'s encoder uses it too.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-bytecode/tests/header.rs`:
  - `crc32_known_value`: `crc32(b"123456789") == 0xCBF4_3926`.
  - `a_sealed_header_is_accepted`: build the words of bytecode whose sections are all empty except Info. Run `seal`, turn the words into bytes, call `Bytecode::new` and expect `Ok`; `info()` gives the Info words back.
  - `truncated_image_is_rejected`: the same bytes minus the last 4 give `Err(Length)`; fewer than `HEADER` words give `Err(TooShort)`.
  - `length_mismatch_is_rejected`: 4 extra zero bytes give `Err(Length)`.
  - `bad_magic_version_checksum_are_rejected`: change each word in turn, then reseal for the version case only, and expect `Magic`, `Version` and `Checksum` respectively.
  - `a_section_past_the_end_is_rejected`: a section ref + length beyond the length gives `Err(Section)`.
- [ ] **Step 2: Run** `cargo test -p jobo-bytecode`. Expected: FAIL (crate has no items).
- [ ] **Step 3: Implement** the crate as the interface says. Write `bytecode-format.md`. Add the CI steps.
- [ ] **Step 4: Run** `cargo test -p jobo-bytecode`, `cargo clippy -p jobo-bytecode --target thumbv7em-none-eabihf -- -D warnings`, and `cargo clippy -p jobo-bytecode --target wasm32-unknown-unknown -- -D warnings`. Expected: PASS, no warnings.
- [ ] **Step 5: Commit** `feat(bytecode): the bytecode crate, its header and checksum`.

### Task 2: Types, constants, expressions, patterns, functions and states

**Files:**
- Create: `crates/jobo-bytecode/src/{types.rs,expr.rs,pattern.rs,callable.rs}` (reader views)
- Create: `crates/jobo-ir/src/bytecode.rs` (`to_bytecode`, `from_bytecode`)
- Modify: `crates/jobo-ir/Cargo.toml` (depend on `jobo-bytecode`), `crates/jobo-ir/src/lib.rs` (`Program` derives `PartialEq`; export `to_bytecode`, `from_bytecode`)
- Test: `crates/jobo-ir/tests/bytecode.rs`

**Interfaces:**
- Consumes: Task 1's `Bytecode`, `Section`, `NONE`, `seal`.
- Produces, in `jobo-bytecode` (every method returns `Option`, `None` on anything out of bounds or ill-formed):
  - `pub struct Words<'a>`: a run of words.
    - `len(&self) -> u32`, `get(&self, i: u32) -> Option<u32>`;
    - it implements `Iterator<Item = u32>`.
  - `pub enum Ty<'a> { Unit, Bool, Int, Duration, HostKey, Modifier, Consumer, HostLed, Intent, Output, Source, Key, Half, Behavior, Function, Enum { id: u32, variants: Variants<'a> }, Record { id: u32, fields: Words<'a> }, Set(u32), Option(u32) }`, where `Variants<'a>` iterates `Words<'a>`.
    - `Bytecode::types_len()`, `Bytecode::ty(t: u32) -> Option<Ty<'a>>`.
  - `pub enum Expr<'a>`, mirroring `jobo_ir::ExprKind`:
    - variants as in the format above;
    - child expressions are refs (`u32`), lists are `Words<'a>`;
    - `Match` holds `Arms<'a>`, which yields `(pattern: u32, guard: Option<u32>, body: u32)`;
    - `Block` holds `Stmts<'a>`, which yields `Stmt { tag: u32, a: u32, expr: Option<u32> }`, and `Option<u32>`, the tail.
    - `Bytecode::expr(r: u32) -> Option<(u32 /* ty */, Expr<'a>)>`.
  - `pub enum Pattern<'a>`, likewise, and `Bytecode::pattern(r) -> Option<Pattern<'a>>`.
  - `pub struct Callable<'a> { pub params: u32, pub locals: u32, pub result: u32, pub body: u32, pub local_types: Words<'a> }`.
    - `Bytecode::functions_len()`, `function(i)`, `bindings_len()`, `binding(i)`.
  - `Bytecode::states_len()`, `state(i) -> Option<(u32 /* ty */, u32 /* constref */)>`.
  - `Bytecode::constant(r: u32, len: u32) -> Option<Words<'a>>` reads a behavior-free constant.
  - `pub enum BehaviorConst<'a> { Hold(Words<'a>), Bootloader, Reset, Decl { id: u32, args: ConstArgs<'a> } }` and `Bytecode::behavior_const(r) -> Option<BehaviorConst<'a>>`.
    - `ConstArgs` yields each argument's ref, at the declaration's parameter types.
- Produces, in `jobo-ir`: `pub fn to_bytecode(p: &Program) -> Vec<u8>` and `pub fn from_bytecode(code: &jobo_bytecode::Bytecode) -> Option<Program>`. The rebuilt program has the same `types`, `states`, `state_types`, functions, bindings and Info fields.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-ir/tests/bytecode.rs`. Each builds a `Program` by hand, then asserts `from_bytecode(&Bytecode::new(&to_bytecode(&p)).unwrap()) == Some(p)`:
  - `a_minimal_program_round_trips`: one keymap function returning `Const(Behavior(Bootloader))`; no states, behaviors or bindings.
  - `every_expression_round_trips`: a function per `ExprKind` variant (both `Block` with and without a tail, `Match` with and without a guard, every `UnOp`, `BinOp`, `CoerceKind` and `HostRead`).
  - `every_pattern_round_trips`: one `Match` whose arms hold every `Pattern` variant.
  - `behavior_constants_round_trip`: constants `Hold`, `Bootloader`, `Reset`, `Decl` with an `Int` and a nested `Decl` argument, and a record with a behavior field.
  - `states_and_bindings_round_trip`: two states (a `Set(Modifier)` and an enum) and one binding.
- [ ] **Step 2: Run** `cargo test -p jobo-ir --test bytecode`. Expected: FAIL, `to_bytecode` not found.
- [ ] **Step 3: Implement** the views in `jobo-bytecode` and both directions in `jobo-ir/src/bytecode.rs`.
  - `to_bytecode` writes each section into its own `Vec<u32>`, then lays them out after the header, adds each section's base to the refs inside it, and calls `seal`.
  - Behavior bodies are written empty until Task 3: `0` behaviors.
- [ ] **Step 4: Run** `cargo test -p jobo-ir` and the clippy steps of Task 1 for `jobo-bytecode`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(bytecode): types, constants, expressions, patterns, functions and states`.

### Task 3: Behaviors

**Files:**
- Create: `crates/jobo-bytecode/src/behavior.rs`
- Modify: `crates/jobo-ir/src/bytecode.rs`
- Test: `crates/jobo-ir/tests/bytecode.rs`

**Interfaces:**
- Consumes: Task 2's views.
- Produces, in `jobo-bytecode`:
  - `pub struct BehaviorView<'a> { pub params: u32, pub locals: u32, pub entry: u32, pub local_types: Words<'a>, blocks: Words<'a> }` with `blocks_len()` and `block(j) -> Option<BlockView<'a>>`.
  - `pub struct BlockView<'a> { pub stmts: Stmts<'a>, pub term: Term<'a> }`.
  - `pub enum Term<'a> { Goto(u32), If(u32, u32, u32), Match(u32, Arms<'a>), Wait { deferring: bool, outcomes: WaitArms<'a>, timeout: Option<(u32, Option<u32>, u32)> }, Finish, Become { tap: bool, target: u32 }, Bootloader, Reset }`.
  - `WaitArms<'a>` yields `(Outcome, Option<u32>, u32)`.
  - `pub enum Outcome { Press(Subject), Release(Subject), Led(u8, Option<bool>), Suspend, Resume, Full }` and `pub enum Subject { SelfSource, Other(Option<u32>), Source(u32), Deferred(Option<u32>) }`, where the `u32` are pattern refs.
  - `Bytecode::behaviors_len()`, `behavior(i) -> Option<BehaviorView<'a>>`.

- [ ] **Step 1: Write the failing tests:**
  - `every_term_round_trips`: one behavior with a block per `Term` variant (a `Wait` with and without a timeout, with a guard, with each `Outcome` and `Subject`).
  - `a_tap_hold_round_trips`: the IR of TV 7.64's program, compiled through `jobo-sema` in `crates/jobo-interp/tests/conformance_programs.rs`'s style. (`jobo-ir` cannot depend on `jobo-sema`, so this test lives in `crates/jobo-interp/tests/bytecode.rs`.)
- [ ] **Step 2: Run** them. Expected: FAIL; behaviors come back empty.
- [ ] **Step 3: Implement** behaviors in both directions.
- [ ] **Step 4: Run** `cargo test -p jobo-ir -p jobo-interp`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(bytecode): behaviors`.

### Task 4: Every conformance program round-trips; garbled bytecode

**Files:**
- Modify: `crates/jobo-interp/tests/conformance_programs.rs`
- Create: `crates/jobo-interp/tests/bytecode.rs` (if Task 3 did not)

- [ ] **Step 1: Write the tests:**
  - In `accepted_programs_run_without_a_fault`, after `validate`, require `from_bytecode(&Bytecode::new(&to_bytecode(&ir)).unwrap()) == Some(ir.clone())`. Push the file name to `failed` otherwise. Do the same for each test block's program (`a.tests`) where there is one.
  - `garbled_bytecode_does_not_panic` in `crates/jobo-interp/tests/bytecode.rs`: for the bytecode of three conformance programs (TVs 5.1, 7.64 and 8.19), and for every word index *i* past the header in turn, set word *i* to `i * 2654435761` (wrapping) and reseal with `jobo_bytecode::seal`. Then call `from_bytecode` and expect it to return without panicking. Its result may be `None` or another program.
- [ ] **Step 2: Run** `cargo test -p jobo-interp --test conformance_programs --test bytecode`. Expected: PASS if Tasks 2–3 are complete. Any failure is a bug in the encoder or reader: fix it there, test first.
- [ ] **Step 3: Run** the full verification of the Global Constraints. Expected: all pass, conformance 263/0/19.
- [ ] **Step 4: Commit** `test(bytecode): every conformance program round-trips; garbled bytecode`.

## After the tasks

Open the pull request with a review guide:
- **Must read:** `docs/implementation/bytecode-format.md`, the `jobo-bytecode` reader's API (`lib.rs`, the views) and its bounds checks.
- **Skim:** `jobo-ir/src/bytecode.rs`.
- **May skip:** the tests' hand-built programs.
