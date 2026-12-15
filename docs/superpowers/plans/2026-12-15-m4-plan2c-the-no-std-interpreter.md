# Milestone 4, Plan 2c: The `no_std` Interpreter — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the interpreter runs a program from its bytecode, in storage its caller gives, without `std` or an allocator; every conformance case and test block runs through it.

**Architecture:**
- **Behavior structures.** The compiler lists every *shape* a behavior value can have: which behavior is at the root and which shapes are nested in its arguments. The list goes into the bytecode. A behavior value is then one structure number and its data words, `1 + behavior_data` words in all, as plan 2a sized it.
- **Values are words.** The interpreter keeps every value in its layout (plan 2a): locals in a frame, temporaries on a value stack. Shared state in the runtime is words too.
- **The runtime hands a behavior over by asking, not by value.** `Behaviors::start` says where the behavior comes from: the keymap, or what the activation's code became. The runtime no longer carries behavior values or state values of the interpreter's type.
- **A host crate, `jobo-scenario`**, takes the scenario driver and the test runner out of `jobo-interp`. It encodes the program and runs the bytecode, so the host takes the device's path (design §2, anti-goals).

**Tech Stack:** Rust; `jobo-interp` (becomes `no_std`), `jobo-runtime`, `jobo-bytecode`, `jobo-ir`, `jobo-sema`, `jobo-scenario` (new), `jobo-cli`.

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md), §4.3, §5.1, §5.2, §5.8 (cited as "design §n"); `docs/implementation/bytecode-format.md`; the IR as plans 2a and 2b left it.

## Decisions made while planning (for the owner's review)

- **Structures are listed at compile time.** The alternative weighed was a tag word per nested behavior: simpler, but it breaks plan 2a's bound of `1 + behavior_data` words. Listing them keeps the bound.
  - **A structure** is one of: `Hold` (an output item used as a behavior, Rule 3.7), `Bootloader`, `Reset`, or `Decl { id, children }`. `children` holds one structure per behavior position in the arguments, or `NONE` where the value has none there (an `Option` that is `None`, an enumeration variant without one).
  - **Structures 0, 1 and 2 are always `Hold`, `Bootloader` and `Reset`.** Others are numbered after them; a structure's children have smaller numbers.
  - **Sema's flow analysis (plan 2a) lists them.** For each construction site, it takes every combination of what each position can hold. It does the same for each behavior constant. Equal shapes share one number.
  - **The list can grow as a product.** It is in practice small: the standard library's behaviors pass their parameters along and build nothing from them. A new format limit, `MAX_STRUCTURES = 4096`, stops the listing. Plan 3 reports a program that reaches it, with `MAX_DEPTH` and `MAX_TYPE_NODES`. Until then, such a program faults at run time when it builds a value whose structure is missing.
- **A behavior value's words**: `[structure, data…]`, padded with zeros to `1 + behavior_data`.
  - The data is, argument by argument: the argument's *skeleton* (its layout with each nested `Behavior` taking no words), then the data of each behavior nested in it, in position order.
  - The structure table stores each structure's data length, so every offset follows from the structure.
  - This is exactly what plan 2a's bound counts (`data_words` and `positions` in `structures.rs`).
- **Behavior constants stay structural in the bytecode** (plan 2b's form). The interpreter builds their words with the same code that builds a value from a construction, so packing has one implementation. `Program::encode` keeps not encoding behaviors.
- **Layouts in the format crate.** `jobo-bytecode` computes each type's words, skeleton and positions in one pass, since a type's components have smaller ids. It holds the cardinalities of the built-in enumerable types as constants. A test checks them against `jobo_ir::builtin_constants`.
- **Format change: a Structures section.** It goes before Reserved, so `SECTIONS = 11`, and `VERSION = 2`.
- **The runtime's interface changes:**
  - `Behaviors::keymap`, `Behaviors::successor` and `type Behavior` go.
  - `start` takes `from: Start`, either `Start::Keymap` or `Start::Successor`. The interpreter evaluates the keymap inside `start`, with the state seen through the reaction; nothing changes the state between the two.
  - `type Value` goes. Shared state is words: `State` takes each variable's offset, and scoped writes and adds keep their words in a slice the caller gives.
  - A scoped add is a bitwise OR. Only sets are added to (Rule 8.8), and a set is a bit set.
- **Storage the caller gives the interpreter** (`jobo_interp::Storage`):
  - one frame per activation, of `frame_words` words, and one slot of metadata per activation;
  - a value stack;
  - a layout table, one entry per type;
  - a nesting limit (`max_depth`), so a call cycle in damaged bytecode faults instead of overflowing the Rust stack. Jobo has no recursion (Rule 7.16), so a correct program never reaches it.

  `jobo_interp::Sizes::of(&Bytecode)` gives the frame size and the number of types. The host gives generous fixed sizes for the rest (activations, claims, stack, depth) until plan 3 computes the bounds.
- **Storage running out is a `Fault`, never a panic** in the interpreter. The runtime keeps its existing panics on full slices: they are plan 3's bounds, and the runtime is unchanged in that.
- **`jobo-scenario` follows the compiler crates' rules** (no formatting, builds for wasm32), since the browser may run scenarios. CLAUDE.md lists it.

## Global Constraints

- Compiler crates (`jobo-ir`, `jobo-sema`, `jobo-interp`, `jobo-scenario`): no `format!`, `write!`, print macros or `to_string` outside tests; no code-generating macros; generic helpers called with many closures take `&mut dyn FnMut`; they build for `wasm32-unknown-unknown` (CLAUDE.md).
- `jobo-interp`, `jobo-runtime` and `jobo-bytecode`: `#![no_std]`, no allocator, no panics on any input in `jobo-interp` and `jobo-bytecode`; they build for `thumbv7em-none-eabihf` (after Task 6 for `jobo-interp`).
- No conformance case changes its verdict or output: 263 passed, 0 failed, 19 skipped before and after.
- After every task, these pass:
  - `cargo test --workspace`;
  - `cargo clippy --workspace --all-targets -- -D warnings`, and the wasm32 and thumbv7em clippy steps of CI;
  - `cargo run -q -p jobo-cli -- conformance drift` and `… conformance run`.
- No `grep`, `rg` or similar: use the LSP, `sg` or Python to search.

## Review Focus

1. **Padding is zero everywhere.** Equality compares words (Rule 7.12 leaves out behaviors and functions). So a smaller enumeration variant or a `None` built at run time must equal the same value read from a constant (Task 4, test `a_smaller_variant_equals_its_constant`).
2. **Behaviors in every argument shape survive the hand-over.** That is an `Option<Behavior>` that is `None` and one that is `Some`, an enumeration variant carrying a behavior, and a record of two behaviors. Each is built, started, and its parameters read back (Task 5, test `behavior_arguments_of_every_shape_survive_start`).
3. **A constant and a construction of the same shape give the same words.** For example `become hold_or(tap: A, hold: B)` written as a constant and built from parameters (Task 5, test `a_constant_and_a_construction_agree`).
4. **Too little storage is a fault, not a panic.** A value stack of a few words, a frame that is too small, or `max_depth` of 1 (Task 4, test `small_storage_is_a_fault`; Task 5, test `a_small_frame_is_a_fault`).
5. **Scoped adds unite as bits.** This holds with a scoped write from another activation live, and after the adding activation finishes (Task 3, test `adds_unite_as_bits_over_a_write`).

---

### Task 1: Behavior structures in the IR, sema and the bytecode

**Files:**
- Modify: `crates/jobo-ir/src/lib.rs` (`Program::structures`), `crates/jobo-ir/src/value.rs` (`Structure`, `Shape`), `crates/jobo-ir/src/validate.rs`, `crates/jobo-ir/src/bytecode.rs`, `crates/jobo-ir/src/types.rs` (built-in cardinalities from `jobo-bytecode`)
- Modify: `crates/jobo-sema/src/structures.rs`, `crates/jobo-sema/Cargo.toml`
- Modify: `crates/jobo-bytecode/src/format.rs`, `crates/jobo-bytecode/src/lib.rs`
- Create: `crates/jobo-bytecode/src/structure.rs`, `crates/jobo-bytecode/src/layout.rs`
- Modify: `docs/implementation/bytecode-format.md`
- Test: `crates/jobo-sema/tests/structures.rs` (new or the existing growing-values tests' file), `crates/jobo-ir/tests/bytecode.rs`, `crates/jobo-bytecode/tests/header.rs`, `crates/jobo-interp/tests/conformance_programs.rs`

**Interfaces:**
- Produces (jobo-ir):
  - `pub enum Shape { Hold, Bootloader, Reset, Decl { id: u32, children: Vec<u32> } }` (`NONE` in `children` for an absent position)
  - `pub struct Structure { pub shape: Shape, pub data: u32 }`
  - `Program::structures: Vec<Structure>`, always starting with `Hold` (data 2), `Bootloader` (0), `Reset` (0)
- Produces (jobo-bytecode):
  - `pub const MAX_STRUCTURES: u32 = 4096; pub const VERSION: u32 = 2; pub const SECTIONS: u32 = 11`, `Section::Structures` (before `Reserved`)
  - `pub const HOST_KEYS: u32`, `MODIFIERS`, `CONSUMER_CONTROLS`, `HOST_LEDS`: the built-in cardinalities
  - `pub enum StructureKind { Hold, Bootloader, Reset, Decl(u32) }`
  - `pub struct StructureView<'a> { pub kind: StructureKind, pub data: u32, pub children: Words<'a> }`
  - `Bytecode::structures_len(&self) -> u32`
  - `Bytecode::structure(&self, s: u32) -> Option<StructureView<'a>>`, `None` unless every child is `NONE` or `< s`
  - `Bytecode::find_structure(&self, id: u32, children: &[u32]) -> Option<u32>`
  - `pub struct Layout { pub words: u32, pub skeleton: u32, pub positions: u32 }`
  - `Bytecode::layouts(&self, out: &mut [Layout]) -> Option<()>`, one entry per type, `None` if `out` is shorter than the type table or a type is ill-formed

- [ ] **Step 1: Write the failing tests.**
  - `jobo-sema`: `structures_of_a_tap_hold_keymap` compiles `K0 => hold_or(tap: A, hold: B)` (TV 7.64's `hold_or`). It asserts `program.structures` is `[Hold, Bootloader, Reset, Decl { id: hold_or, children: [0, 0] }]` and the `Decl`'s `data` is `2 + 2`. `a_constant_behavior_has_a_structure` does the same for `const X = hold_or(tap: A, hold: B);` used in the keymap. `an_absent_option_is_none_in_children` covers a parameter `x: Option<Behavior>` given `None` and `Some(A)`: two structures, with children `[NONE]` and `[0]`.
  - `jobo-ir`: `structures_round_trip` (the program above through `to_bytecode`/`from_bytecode`). `a_structure_naming_a_later_one_is_invalid`.
  - `jobo-bytecode`: `a_structure_must_name_earlier_structures`; `find_structure_finds_by_id_and_children`; `layouts_of_every_type`, which checks `words`, `skeleton` and `positions` for `Record { Int, Behavior }` (words `2 + behavior_data`, skeleton 1, positions 1) and for an enumeration with one variant carrying two behaviors and one carrying none.
  - `jobo-interp/tests/conformance_programs.rs`: `layouts_agree_with_the_ir`, which checks, for every type of every accepted conformance program, that `Layout::words == Program::words`. Also `builtin_cardinalities_agree`.
- [ ] **Step 2: Run them.** `cargo test -p jobo-sema -p jobo-ir -p jobo-bytecode -p jobo-interp`. Expected: compile errors (`structures`, `layouts` missing).
- [ ] **Step 3: Implement.**
  - In `structures.rs`, `Node::Leaf` now carries a structure number.
    - A constant's behavior value gets its shape interned, recursively.
    - `Coerce(BehaviorOf)` is `Leaf(0)`.
    - After the cycle check, list each site's structures in topological order. A position's options are the structures of the nodes flowing into its argument. A record of two behaviors takes them in every combination.
    - Stop at `MAX_STRUCTURES`.
    - `data` is computed per structure by the skeleton rule. `behavior_data` stays the bound and must be at least every structure's `data`; `validate` checks this.
  - The bytecode section is a count, refs, then each structure `[kind, id, data, n, children…]`, with `kind` as in behavior constants (0 hold, 1 bootloader, 2 reset, 3 declared; `id` is 0 unless declared).
  - `layouts` follows plan 2a's sizes, with `skeleton` and `positions` as `data_words` and `positions` in `structures.rs`.
- [ ] **Step 4: Run the tests and the whole suite.** Expected: pass; conformance 263/0/19.
- [ ] **Step 5: Document** the Structures section, the layout of a behavior value, `MAX_STRUCTURES`, and `VERSION = 2` in `bytecode-format.md`.
- [ ] **Step 6: Commit** `feat(bytecode): behavior structures`.

### Task 2: The host crate `jobo-scenario`

A move, with no change of behavior.

**Files:**
- Create: `crates/jobo-scenario/` (`Cargo.toml`, `clippy.toml` copied from `jobo-syntax`, `src/lib.rs`, `src/scenario.rs`, `src/test.rs`), moved from `crates/jobo-interp/src/scenario.rs` and `test.rs`
- Move: `crates/jobo-interp/tests/*` → `crates/jobo-scenario/tests/`, except `bytecode.rs` and `conformance_programs.rs`, which stay
- Modify: `Cargo.toml` (workspace member and dependency), `crates/jobo-cli/Cargo.toml`, `crates/jobo-cli/src/{run,check,test}.rs`, `crates/jobo-sema/Cargo.toml` (dev-dependency if its tests use the driver), `.github/workflows/ci.yml` (wasm32 step), `CLAUDE.md` (the compiler crates' list)

**Interfaces:**
- Produces: `jobo_scenario::{run_scenario, run_with, AfterReset, compare, observed, Mismatch, run_test, TestResult, call, Fault}`, with today's signatures. `call` and `Fault` are re-exported from `jobo-interp` for now.

- [ ] **Step 1:** Move the files and fix the imports. `jobo-interp` keeps `Interp`, `call` and `Fault`.
- [ ] **Step 2: Run** the whole suite. Expected: the same tests pass in their new crate; conformance 263/0/19.
- [ ] **Step 3: Commit** `refactor: the scenario driver and test runner move to jobo-scenario`.

### Task 3: The runtime — shared state in words, behaviors started by asking

**Files:**
- Modify: `crates/jobo-runtime/src/{behaviors,state,queue,lib}.rs`
- Modify: `crates/jobo-runtime/tests/double/mod.rs` and the runtime tests that build a `State`
- Modify: `crates/jobo-interp/src/run.rs`, `eval.rs` (the old interpreter, adapted; Task 5 deletes it), `crates/jobo-scenario/src/scenario.rs`, `crates/jobo-scenario/tests/common/run.rs`
- Test: `crates/jobo-runtime/tests/state.rs`

**Interfaces:**
- Produces:
  - `pub enum Start { Keymap, Successor }`
  - `Behaviors::start(&mut self, act: ActId, from: Start, first: &Event, r: &mut Reaction<'_, '_>) -> Ending`. `Behaviors::indicator(&mut self, index: u16, host: &HostState, state: &State<'_>) -> bool`. No `type Behavior`, `type Value`, `keymap` or `successor`.
  - `State::new(offsets: &'s [u32], initial: &'s [u32], base: &'s mut [u32], scoped: &'s mut [ScopedSlot], values: &'s mut [u32]) -> State<'s>`. Variable `v` is `offsets[v]..offsets[v + 1]`. `values` holds `scoped.len()` times the widest variable's words.
  - `State::read(&self, var: u32, out: &mut [u32])`, `State::base(&self, var: u32) -> &[u32]`
  - The same on `Reaction`, plus `write`, `scoped` and `add` taking `&[u32]`.
  - `ScopedSlot` is no longer generic.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-runtime/tests/state.rs`:
  - `a_two_word_variable_reads_back`;
  - `adds_unite_as_bits_over_a_write`: one activation makes a scoped write of `0b0011`; another adds `0b0100`, then `0b1000` (replacing its earlier add). The read is `0b1011`. After the adder finishes, the read is `0b0011`.
  - `the_keymap_is_asked_at_start`: the double counts `Start::Keymap` once per press that starts an activation.
- [ ] **Step 2: Run** `cargo test -p jobo-runtime`. Expected: compile errors.
- [ ] **Step 3: Implement** the runtime changes, then adapt the double. The double keeps a script per source for `Start::Keymap` and its successor map for `Start::Successor`.
- [ ] **Step 4: Adapt the old interpreter.**
  - It converts state at the boundary with `Program::encode`/`decode`. Shared state holds no behaviors (Rule 7.18).
  - It evaluates the keymap in `start`, reading state through the reaction.
  - The driver builds `State` from `Program::words` offsets.
- [ ] **Step 5: Run** the whole suite. Expected: pass; conformance 263/0/19.
- [ ] **Step 6: Commit** `feat(runtime): shared state in words; start says where the behavior comes from`.

### Task 4: The evaluator on bytecode

**Files:**
- Create: `crates/jobo-interp/src/{storage,stack,value,expr,pattern,call}.rs` (the names are the implementer's; written `no_std`-clean, without `Vec`)
- Modify: `crates/jobo-interp/src/{lib,fault}.rs`, `crates/jobo-interp/Cargo.toml` (depends on `jobo-bytecode`)
- Modify: `crates/jobo-scenario/src/{lib,test}.rs` (`call` and the assertions of `run_test` go through bytecode)
- Test: `crates/jobo-scenario/tests/{functions,compile_time,faults}.rs` (existing, now on bytecode), `crates/jobo-scenario/tests/words.rs` (new)

**Interfaces:**
- Produces (jobo-interp):
  - `pub struct Storage<'s> { pub frames: &'s mut [u32], pub slots: &'s mut [ActSlot], pub stack: &'s mut [u32], pub layouts: &'s mut [Layout], pub max_depth: u32 }`
  - `pub struct ActSlot` (`Default`, `Clone`; its fields private): one activation's kind, behavior, source and block, filled in Task 5
  - `pub struct Sizes { pub frame_words: u32, pub types: u32 }` and `Sizes::of(code: &Bytecode<'_>) -> Option<Sizes>`. `frame_words` is the most over the behaviors' locals, `1 + behavior_data`, and 2 for a held item.
  - `pub fn call(code: &Bytecode<'_>, storage: &mut Storage<'_>, func: u32, args: &[u32], out: &mut [u32]) -> Result<(), Fault>`
  - `Fault` gains `Storage` (stack or frame too small), `Depth` (`max_depth` reached) and `Bytecode` (a read gave `None`).
- Produces (jobo-scenario): `call(program: &Program, func: u32, args: Vec<Value>) -> Result<Value, Fault>`. It encodes the program and the arguments, calls, and decodes the result with `Program::decode`.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-scenario/tests/words.rs`:
  - `a_smaller_variant_equals_its_constant`: an enumeration `E { A(Int, Int), B }`; a function returns `make() == B` where `make()` returns `B` built at run time.
  - `set_operations_are_bitwise`: union, intersection, difference, `in` and `size` on a set of 40 physical keys, which crosses a word boundary.
  - `small_storage_is_a_fault`: a stack of 2 words → `Err(Fault::Storage)`; `max_depth: 1` with a nested call → `Err(Fault::Depth)`.
  - `garbled_bytecode_never_panics_when_called`: every function of a conformance program, called after each single word of its bytecode is changed and resealed.

  Switch `call` in `jobo-scenario` to the bytecode path, so `functions.rs`, `compile_time.rs` and `faults.rs` now run on it.
- [ ] **Step 2: Run** `cargo test -p jobo-scenario`. Expected: the new tests fail to compile or fail.
- [ ] **Step 3: Implement** the evaluator:
  - **Values on the stack.** Each expression pushes `layout(type).words` words onto the value stack. A call puts the callee's locals on the stack above the caller's temporaries and leaves the result where the locals began.
  - **Locals.** A local's offset is the sum of the earlier locals' words.
  - **Operations by type.**
    - Equality is word equality.
    - Sets are bitwise; `size` is a popcount.
    - Intents and outputs are as `Program::encode` lays them out.
    - Coercions dispatch on the operand's type.
  - **Patterns** match against words and bind into locals.
  - **Faults.** `Return` unwinds as a `Flow`. Every reader `None` is `Fault::Bytecode`.
  - **Behavior-holding values** (`Behavior` expressions and structural constants) are Task 5's. Here they give `Fault::Bytecode`, which no function test reaches.
- [ ] **Step 4: Run** the whole suite. Expected: pass; conformance 263/0/19.
- [ ] **Step 5: Commit** `feat(interp): the evaluator on bytecode`.

### Task 5: Behaviors on bytecode; the host runs the bytecode

**Files:**
- Create: `crates/jobo-interp/src/{behavior,pack}.rs`
- Delete: the old interpreter (`crates/jobo-interp/src/run.rs`, `eval.rs` as they were)
- Modify: `crates/jobo-interp/src/lib.rs`, `crates/jobo-scenario/src/scenario.rs`, `crates/jobo-scenario/tests/common/run.rs`
- Test: `crates/jobo-scenario/tests/behaviors_on_bytecode.rs` (new); every existing scenario test

**Interfaces:**
- Produces (jobo-interp):
  - `pub struct Interp<'p, 's>`, `Interp::new(code: Bytecode<'p>, storage: Storage<'s>) -> Result<Interp<'p, 's>, Fault>`, which fills the layout table and checks the frame size
  - `Interp::restart(&mut self)`, `Interp::fault(&self) -> Option<Fault>`
  - `impl Behaviors for Interp<'_, '_>`
- Produces (jobo-scenario): `pub struct Buffers`, which owns every slice for one run of a bytecode, and `Buffers::new(code: &Bytecode<'_>) -> Result<Buffers, Fault>`. `run_with` and the tests' `common/run.rs` build the runtime and the interpreter from it.

- [ ] **Step 1: Write the failing tests** in `behaviors_on_bytecode.rs`:
  - `behavior_arguments_of_every_shape_survive_start`. A behavior takes `o: Option<Behavior>`, `e: Choice` (an enumeration with a variant carrying a `Behavior`) and `r: Pair` (a record of two behaviors). It becomes each in turn on presses. Keymap entries give `None` and `Some(A)`, and each variant. The scenario's outputs show every nested behavior ran.
  - `a_constant_and_a_construction_agree`. Two keys: one maps to a constant `hold_or(tap: A, hold: B)`, the other builds the same from parameters. Same outputs.
  - `a_small_frame_is_a_fault`. `Buffers` with `frame_words` one less than `Sizes::of` gives `Err(Fault::Storage)` from `Interp::new`.
  - `garbled_bytecode_never_panics_in_a_scenario`. The tap-hold program, each word changed and resealed in turn, runs its scenario to an `Ok` or a `Fault`, never a panic.
- [ ] **Step 2: Run them.** Expected: fail.
- [ ] **Step 3: Implement.**
  - **Packing** (`pack`) turns an argument list in full layouts into `[structure, data…]`. It looks the structure up with `find_structure`. **Unpacking** turns data back into parameter locals. Both follow Task 1's skeleton rule.
  - A structural constant is built into words through packing, recursively.
  - **Each activation's slot** holds its kind (declared, held item, successor waiting), its behavior, its source and its block.
  - **Hand-over.** After a reaction ends in `become`, the successor's words sit at the start of the frame. `Start::Successor` copies them to the stack before unpacking into the same frame.
  - **The rest** follows the old `run.rs`: offers, timeouts, `full`, indicators.
- [ ] **Step 4: Switch the driver** to encode with `to_bytecode` and run the bytecode. A test block's scenario encodes its program with the test's keymap and deferral capacity. Then delete the old interpreter; `jobo-interp` no longer depends on `jobo-ir` outside dev-dependencies.
- [ ] **Step 5: Run** the whole suite. Expected: pass; conformance 263/0/19.
- [ ] **Step 6: Commit** `feat(interp): behaviors on bytecode; scenarios and tests run the bytecode`.

### Task 6: `no_std`, CI and documents

**Files:**
- Modify: `crates/jobo-interp/src/lib.rs` (`#![no_std]`), `crates/jobo-interp/src/fault.rs` (`core::cell`), `.github/workflows/ci.yml` (thumbv7em step gains `-p jobo-interp`), `CLAUDE.md` (the interpreter is `no_std` like the runtime), `docs/implementation/bytecode-format.md` (a short section on how the interpreter lays out values), memory brief

- [ ] **Step 1: Run** `cargo clippy -p jobo-interp --target thumbv7em-none-eabihf -- -D warnings`. Expected: it fails, since the crate is not `no_std` yet.
- [ ] **Step 2: Add `#![no_std]`** and fix what it finds.
- [ ] **Step 3: Run** that command and the whole suite. Expected: pass; conformance 263/0/19.
- [ ] **Step 4: Commit** `feat(interp): no_std, built for the microcontroller`.
