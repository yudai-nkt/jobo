# Milestone 1, Plan 5a: IR and Interpreter — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An accepted entry module of step 1 can run. `jobo-sema`
lowers it to an IR (`jobo-ir`). `jobo-interp` executes that IR by
implementing `jobo_runtime::Behaviors`, so the runtime of plan 4a
drives it. Rust tests run small Jobo programs against input rows and
compare the outputs, including the timeline in `order.md`.

**Architecture:**
- **`jobo-ir`** holds only data: run-time values, expression trees, and
  for each behavior a control-flow graph of basic blocks.
  - A wait is a block's terminator, with one target per outcome.
  - Expressions stay trees: they never contain a wait, since functions
    cannot wait (Rule 6.5) and a wait ends a statement.
  - A construct whose body waits (an `if`, `match` or loop) is split into
    blocks. Any other construct stays one expression.
- **`jobo-sema`** lowers the checked program (`lower/`) and returns the
  IR in `Analysis`.
- **`jobo-interp`** keeps one frame per activation: the block, the
  position in it, and the locals. It evaluates expressions by walking
  the tree.

**Tech Stack:** Rust (workspace, edition 2024), no new dependencies.

**Spec:** `docs/spec/`, Rules 3.7, 3.11, 3.12, 5.3, 5.5 (take), 5.12,
6.9, 7.7–7.9, 7.13, 7.15, 7.16, 8.1–8.5, 4.25 (bindings); the runtime's
contract of plan 4a. Design: §4.4, §5.2.

## Decisions this plan makes (owner-approved in discussion)

- **Plan 5 is split.** 5a (this plan) builds the IR, the lowering and
  the interpreter, tested with hand-written programs. 5b adds `jobo
  run`, the dynamic case runner and the 32 dynamic cases. After 5b,
  before 4b, 4a and plan 5 are reviewed as a whole.
- **The IR is a control-flow graph of basic blocks, with expressions as
  trees.** Resuming a frame needs only its block, its position and its
  locals.
- **The lowering lives in `jobo-sema`**, and `jobo-ir` holds only data.
  `Analysis` gains `pub ir: Option<jobo_ir::Program>`. It is `Some` only
  for an accepted entry module.
- **`jobo-ir` and `jobo-interp` are compiler crates** under CLAUDE.md:
  they do not format, have no threads, files or clocks, and build for
  wasm32. They are not `no_std`. Whether an interpreter runs on the
  device is decided with the device back end, after milestone 1.

## Decisions made while planning

- **Constants are values in the IR**, taken from the evaluator of plan
  3b, which already computes them. The interpreter never evaluates a
  `const` declaration.
- **Coercions are explicit in the IR.** Wherever the type recorded for
  an expression differs from its site's type (Rule 7.7's table), the
  lowering wraps the expression in `Expr::Coerce(kind, …)`. This covers
  arguments, keymap entries, `let` with a type, and returns. The kinds
  are `IntentOf` (host key or modifier → key intent), `OutputOf`
  (intent or consumer control → output), `BehaviorOf` (output →
  behavior, Rule 3.7) and `SomeOf` (Rule 8.4).
- **Built-in behaviors are values.** `BehaviorValue` has these variants:
  - `Hold(Output)`: Rule 3.7's behavior for an output item;
  - `Bootloader` and `Reset` (Rule 6.9);
  - `Decl { id, args }`: a user behavior with its arguments.

  The keymap and base blocks are functions that return a
  `BehaviorValue`. The interpreter's `Behaviors::Behavior` is a
  `BehaviorValue`.
- **Arithmetic saturates as in Rule 7.9**, in a function that `jobo-ir`
  exports and both the interpreter and its tests use. The compile-time
  evaluator keeps its own (plan 3b decided that the two are separate).
- **`take`** marks the press being reacted to as taken (Rule 5.5). The
  interpreter returns `took: true` for a press when the reaction ran
  `take` or finished with the press its own (Rule 5.14's "take it or
  finish").

## Global Constraints

- Compiler-crate rules apply to `jobo-ir`, `jobo-interp` and `jobo-sema`
  (CLAUDE.md): no formatting, no threads, files or clocks, no
  code-generating macros, `&mut dyn FnMut` in shared helpers. Add both
  new crates to CI's wasm32 step.
- `Int` is 32-bit and saturating; `Duration` is µs in a `u64`
  (Rules 7.8, 7.9).
- Never `grep`/`rg`. Stage files by path. Run the checks, read their
  output, and only then commit (never chain a commit after a check with
  `;`). Clean room per `CLAUDE.md`.

## Review Focus

1. **Locals across waits.** A `let` before an `await` keeps its value in
   the branch after it, including inside a `loop { … }` whose body
   waits. A variable bound by an outcome (`press(other k)`) is visible
   in its branch.
2. **Guards with run-time values.** A guard reads locals and parameters,
   and a false guard means "not waiting" (Rule 5.3). The runtime then
   offers the event to the next activation.
3. **Rule 3.7 on an encoder direction.** `E0.cw => VolumeUp` claims and
   ends at each step: one press and one release at the same timestamp.
4. **Saturation at run time.** `Int.MAX + 1` computed from a parameter
   at run time gives `Int.MAX` (Rule 7.9), as at compile time.
5. **Behavior arguments.** `toh(tap: A, hold: LShift)`, where the
   parameters are behaviors, runs `Hold(A)` or `Hold(LShift)` as Rule
   3.7 says.

Each has a test in its task.

---

### Task 1: `jobo-ir`, the data

**Files:**
- Create `crates/jobo-ir/` (`Cargo.toml`, `clippy.toml`, `src/lib.rs`,
  `src/value.rs`, `src/expr.rs`, `src/cfg.rs`, `src/arith.rs`) and
  `tests/arith.rs`.
- Modify CI's wasm32 step and `CLAUDE.md`'s list of compiler crates.

**Interfaces (produced):**
- `pub enum Value`. Its variants: `Int(i32)`, `Duration(u64)`,
  `Bool(bool)`, `Unit`, `HostKey(u8)`, `Modifier(u8)`, `Consumer(u16)`,
  `HostLed(u8)`, `Intent { key: Option<u8>, add: u8, suppress: u8 }`,
  `Output(OutputItem)`, `Variant(u32, u32, Vec<Value>)`,
  `Record(u32, Vec<Value>)`, `Set(Vec<Value>)`,
  `Option(Option<Box<Value>>)`, `Source(u16)`, `Key(u16)` and
  `Behavior(BehaviorValue)`.
- `pub enum OutputItem { Intent { key: Option<u8>, add: u8, suppress: u8 }, Consumer(u16) }`.
- `pub enum BehaviorValue { Hold(OutputItem), Bootloader, Reset, Decl { id: u32, args: Vec<Value> } }`.
- `pub enum Expr`. Its variants:
  - `Const(Value)`, `Local(u32)`;
  - `Call { func: u32, args: Vec<Expr> }`;
  - `Unary(UnOp, Box<Expr>)`, `Binary(BinOp, Box<Expr>, Box<Expr>)`;
  - `Field(Box<Expr>, u32)`, `Record(u32, Vec<Expr>)`,
    `Variant(u32, u32, Vec<Expr>)`, `Set(Vec<Expr>)`;
  - `If(Box<Expr>, Box<Expr>, Box<Expr>)`;
  - `Match(Box<Expr>, Vec<Arm>)`, with
    `pub struct Arm { pattern: Pattern, guard: Option<Expr>, body: Expr }`;
  - `Block(Vec<Stmt>, Option<Box<Expr>>)`: statements (only `Let`,
    `Assign` and `Eval` in an expression), then the value;
  - `While(Box<Expr>, Box<Expr>)` and
    `For { var: u32, start: Box<Expr>, end: Box<Expr>, body: Box<Expr> }`
    for loops that do not wait (a `loop` without a wait cannot occur:
    Rule 7.16 rejects it);
  - `Coerce(CoerceKind, Box<Expr>)`;
  - `Host(HostRead)` (reading `host.x`, Rule 4.24);
  - `BehaviorValue { id: u32, args: Vec<Expr> }`;
  - `Builtin(BuiltinBehavior)`.
- `pub enum Pattern` covers what Rule 7.15 lowers: wildcard, binding,
  literal, variant, record, set and option, key or source by index, and
  or-patterns.
- `pub struct Behavior { params: u32, locals: u32, blocks: Vec<Block>, entry: u32 }`.
- `pub struct Block { stmts: Vec<Stmt>, term: Term }`.
- `pub enum Stmt { Let(u32, Expr), Assign(u32, Expr), Claim(Expr), End(Expr), Take, Eval(Expr) }`.
- `pub enum Term`. Its variants:
  - `Goto(u32)`;
  - `If(Expr, u32, u32)`;
  - `Match(Expr, Vec<(Pattern, Option<Expr>, u32)>)`;
  - `Wait { outcomes: Vec<WaitArm>, timeout: Option<(Expr, u32)> }`;
  - `Finish`, `Bootloader`, `Reset`.
- `pub enum Outcome { Press(Subject), Release(Subject), Led(u8, LedState), Suspend, Resume }`,
  with `Subject` one of `SelfSource`, `Other(Option<Pattern>)` and
  `Source(Pattern)`.
- `pub struct Program { pub functions: Vec<Function>, pub behaviors: Vec<Behavior>, pub keymap: u32 /* a function */, pub bindings: Vec<Expr>, pub keys: u16, pub encoders: u16, pub indicators: u16 }`.
- `pub fn add(a, b)`, `sub`, `mul`, `div` and `neg` on `i32`, and the
  `Duration` operations of Rule 7.9, all saturating.

- [ ] **Step 1:** Tests in `tests/arith.rs`:
  - `add(i32::MAX, 1) == i32::MAX`;
  - `div(i32::MIN, -1) == i32::MAX`;
  - `sub(0, i32::MIN) == i32::MAX`;
  - a `Duration` difference below 0 is 0;
  - a `Duration` sum caps at `u64::MAX`.
- [ ] **Step 2:** Run `cargo test -p jobo-ir`. Expected: FAIL (the crate
  is missing).
- [ ] **Step 3:** Implement the types and the arithmetic.
- [ ] **Step 4:** Run, then both wasm32 lint runs. Expected: PASS.
- [ ] **Step 5:** Commit `feat(ir): the IR's data and run-time arithmetic`.

### Task 2: Lowering expressions and functions, and evaluating them

**Files:**
- Create `crates/jobo-sema/src/lower/mod.rs` and `lower/expr.rs`;
  `crates/jobo-interp/` (`Cargo.toml`, `clippy.toml`, `src/lib.rs`,
  `src/eval.rs`); and `crates/jobo-interp/tests/functions.rs`.
- Modify `jobo-sema/src/lib.rs` (`Analysis.ir`).

**Interfaces:**
- `pub fn lower(p: &Program, consts: &HashMap<u32, Value>, hw: &Lowered) -> jobo_ir::Program`,
  inside `jobo-sema`. It runs only for an accepted entry module.
- `jobo_interp::eval(program: &Program, e: &Expr, locals: &mut [Value], host: &HostState) -> Value`.
- `jobo_interp::call(program, func: u32, args: Vec<Value>) -> Value`,
  used by the tests and by Task 4's keymap.

- [ ] **Step 1:** Tests. Each compiles an entry module with the
  standard test hardware, then calls a function through `call`:
  - `fn f(x: Int) -> Int { x + 1; }` with `Int.MAX` gives `Int.MAX`
    (Review Focus 4);
  - a `match` on an enumeration, with a guard;
  - `if`/`else` as an expression;
  - a `for` loop that sums `0..4`;
  - `LCtrl + C` gives an intent with `C` and `LCtrl` added (Rule 3.12);
  - `fn home() -> Option<HostKey> { Home; }` gives `Some(Home)`
    (Rule 8.4);
  - a constant comes from the evaluator.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement the lowering of expressions, with the
  coercions inserted from the types typing recorded, and the evaluator.
- [ ] **Step 4:** Run. Expected: PASS; workspace green.
- [ ] **Step 5:** Commit `feat(interp): lowering and evaluating expressions and functions`.

### Task 3: Behaviors as control-flow graphs, run on the runtime

**Files:** Create `lower/behavior.rs`, `jobo-interp/src/run.rs` (the
`Behaviors` implementation) and `tests/behaviors.rs`.

**Interfaces:**
- `pub struct Interp<'p>`, holding `&Program` and the frames by `ActId`,
  implements `jobo_runtime::Behaviors` with
  `type Behavior = BehaviorValue`:
  - `start` binds the parameters from the value's arguments;
  - `offer` matches the waiting block's outcomes in order, evaluating
    guards. On the first match it binds the outcome's variable and runs
    blocks until the next wait or the end;
  - `timeout` follows the timeout's block;
  - claims and ends go through `Reaction` (claim of an output item, or
    an intent: `Item` from `Value`).
- A test helper, `run(src, rows) -> Vec<(Time, Output)>`, compiles
  `src`, builds a runtime over fixed slices, and processes the rows.
  It lives in `tests/common/mod.rs`, and 5b's runner reuses its
  approach.

- [ ] **Step 1:** Tests, each a program and rows:
  - `behavior b() { claim A; match await { release(self) => (); }; }`
    on `K0`, pressed and released, gives `kb{A}` then `kb{}`;
  - a hold-or-tap behavior with `after(200ms)`, both outcomes;
  - Review Focus 1: a `let` across a wait, and a `loop` that waits on
    each pass;
  - Review Focus 2: `press(other k) if k == …`;
  - `take` in a `press(other)` branch, so that no new activation starts;
  - `bootloader()` as a statement outputs `Bootloader` and ends the run;
  - Review Focus 5: behavior arguments.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. A construct that contains a wait is split
  into blocks; locals get fixed slots per behavior.
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(interp): behaviors as control-flow graphs, on the runtime`.

### Task 4: The keymap, output items as behaviors, and bindings (Rules 3.7, 8.1–8.5, 4.25)

**Files:** Modify `lower/mod.rs` and `jobo-interp/src/run.rs`. Create
`tests/keymap.rs`.

**Interfaces:**
- `Behaviors::keymap(source)` calls the keymap function with
  `Value::Source(source.index(keys))` and expects a
  `Value::Behavior(_)`.
- `start` with `BehaviorValue::Hold(item)` claims the item and waits for
  `release(self)`, then finishes (Rule 3.7). `Bootloader` and `Reset`
  end at once.
- `Behaviors::indicator(i, host)` evaluates binding `i` with that host
  state.

- [ ] **Step 1:** Tests:
  - the program and timeline of `order.md`'s step 1 (every row);
  - Review Focus 3: `E0.cw => VolumeUp`;
  - a grid keymap and a base block called from `keymap keys(src) = main_keys(src);`;
  - `bind CapsInd = host.caps_lock;` turns on at `led(Caps, on)`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run. Expected: PASS. Then the workspace, conformance
  (unchanged: 88/0/44), and the lint runs: native, wasm32 with both new
  crates, and thumbv7em for the runtime.
- [ ] **Step 5:** Commit `feat(interp): the keymap, output items as behaviors, and bindings`.
