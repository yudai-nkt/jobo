# Milestone 4, Plan 2a: Types in the IR — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the IR says the type of every value, so a later interpreter can hold values in fixed-size words; and the specification guarantees that behavior values are finite, which that needs.

**Architecture:**
- **Specification first.** A behavior value can end up inside a value made at the same place only in programs whose values grow without bound. Rule 7.10 makes such programs an error (decided with the owner, 2026-12-15).
- **A type table in the IR.** `jobo-ir` gets a `Types` table and layouts: how many 32-bit words a value of each type takes, and how many values an enumerable type has.
- **Typed expressions.** Every `ir::Expr` carries its type. The lowering also makes the coercions for `==`, `!=`, `in` and value patterns explicit, so both sides always have one type. The interpreter keeps running on `Value` in this plan; it only reads `e.kind` instead of `e`.
- **Behavior values are bounded.** A new sema pass builds the graph of the places that make behavior values. It reports a cycle, and otherwise computes the most data words a behavior value can hold.

**Tech Stack:** Rust (`jobo-ir`, `jobo-sema`, `jobo-interp`), the specification in Markdown.

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md), §5.1 (cited as "design §n"); the specification in `docs/spec/`, Rules 7.2, 7.10, 7.11, 7.18, 7.20.

## Decisions made while planning (for the owner's review)

- **The detection of growing values** is the one agreed with the owner (2026-12-15):
  - **Nodes:** the places that make behavior values. These are behavior constructions (`d(args)`), output items used as behaviors (Rule 3.7), and `bootloader(…)`/`reset()`.
  - **Flows:** for each behavior-typed parameter, the places whose values can reach it. Values reach a parameter through arguments, locals, record fields and `match`.
  - **Edges:** X → S when X's value can become part of S's value.
  - **Verdict:** a cycle is an error. The analysis is per declaration, not per use, and treats every branch as possible.
- **Function values are not nodes.** They name a function and cannot nest a value (no closures, Rule 7.13). In a behavior value they are data, one word.
- **Functions cannot return behaviors** (`FunctionReturnsBehavior`, an existing check). So flows run only through behavior parameters, constructions, `become`, `become tap`, locals and fields.
- **Layouts, Claude's call:**
  - Every scalar is one word, except `Duration`, which is two.
  - A set is a bit set of `ceil(n / 32)` words, where n is the number of values of its element type.
  - `Option<T>` is one tag word plus `T`.
  - A record is its fields in order.
  - An enumeration is one tag word plus its largest payload.
  - `Behavior` is one structure word plus the program's largest behavior data (`Program::behavior_data`). The structures themselves are plan 2c's.
  - A function value is one word.
- **Equality.** Sema already decides which types two operands are compared at (Rule 7.12). The lowering wraps the operand that needs it in `Coerce`, so `normal()` in the interpreter becomes unnecessary in plan 2c. Plan 2a keeps `normal()`.

## Global Constraints

- Compiler crates (`jobo-ir`, `jobo-sema`, `jobo-interp`): no `format!`, `write!`, print macros or `to_string` outside tests; no code-generating macros; generic helpers called with many closures take `&mut dyn FnMut`; they keep building for `wasm32-unknown-unknown` (CLAUDE.md).
- Specification edits are their own commit, before the code (repository practice). New vectors go in `conformance/pending.toml` until their case files exist; the vector-count tests (`crates/jobo-cli/tests/cli.rs`, `crates/jobo-conformance/src/spec.rs`) are updated with them.
- No conformance case changes its verdict or output: 261 passed, 0 failed, 19 skipped before and after, plus the new cases of this plan.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, the wasm clippy step of CI, and `cargo run -q -p jobo-cli -- conformance drift` and `… conformance run` pass after every task.

## Review Focus

1. A behavior value passed through a record field of a compile-time type (Rule 7.18) and rebuilt from it: the flow must follow the field (Task 4, test `flows_through_a_record_field`).
2. A wrapper that wraps its parameter once and hands it to another behavior, nested twice by the user (`hop(tap: hop(tap: A))`): no cycle (Task 4, test `nesting_a_wrapper_is_not_a_cycle`).
3. `==` between a `HostKey` and a `KeyIntent`, and `x in s` with `x` a `Modifier` and `s` a set of key intents: the lowered operands have one type (Task 3, test `equality_operands_share_a_type`).
4. An empty set literal `#{}` and `None` as constants: their types come from the site, not from the value (Task 3, test `empty_set_and_none_are_typed_by_their_site`).
5. A set of physical keys, and one of input sources, on a program with encoders: the cardinality counts keys only, or keys and both directions of every encoder (Task 2, test `cardinality_of_keys_and_sources`).

---

### Task 1: Specification — behavior values are finite (Rule 7.10)

**Files:**
- Modify: `docs/spec/07-types-and-static-analysis.md` (Rule 7.10; Rule 7.20's table; Test vectors; Decisions)
- Modify: `docs/spec/02-notation.md` (Index of terms, if a bold term is added)
- Modify: `conformance/pending.toml`, `crates/jobo-cli/tests/cli.rs`, `crates/jobo-conformance/src/spec.rs`

- [ ] **Step 1: Rule 7.10.** After the paragraph on the structure of compile-time values, add:
  - The structures a run can create are finitely many. A place in the program that makes a behavior value must never make one that contains a value made at the same place. Such a program is an **error**, reported at that place.
  - Values flow from place to place through arguments, local variables, record fields and `match`, per declaration and whatever branch is taken.
  - *Consequences:* a behavior that wraps its own parameter in a value it then becomes (`become wrap(b: wrap(b: b))`) is rejected, since each wrap would make the value deeper. Nesting written in the program, such as a tap-hold inside a tap-hold, is accepted.

- [ ] **Step 2: Rule 7.20.** Add the row `| a place that makes a behavior value containing one made at the same place | error | the program | 7.10 |`.

- [ ] **Step 3: Test vectors**, after TV 7.62:
  - **TV 7.63 — A behavior value that grows** *(static)*: `behavior wrap(b: Behavior) { match await { press(other) => { take; become wrap(b: wrap(b: b)); }; release(self) => become tap b; }; }` and `keymap keys { K0 => wrap(b: A); }`. Expected: **error**, at `wrap(b: b)`, whose value ends up inside the value it makes, one level deeper with each press. Follows from: Rules 7.10, 7.20.
  - **TV 7.64 — Nesting written in the program** *(static)*: `behavior hold_or(tap t: Behavior, hold h: Behavior) { match await { release(self) => become tap t; after(200ms) => become h; }; }` and `keymap keys { K0 => hold_or(tap: hold_or(tap: A, hold: B), hold: LCtrl); }`. Expected: **accepted**, the inner value is made at another place than the outer one. Follows from: Rule 7.10.
  - Add "7.63", "7.64" to `conformance/pending.toml`. Update the counts: 377 vectors in `cli.rs` and `spec.rs`, and kinds `(219, 146, 12)` in `spec.rs`.

- [ ] **Step 4: Decisions** bullet in ch. 7 (`*Revised for the device work (milestone 4):*`): decided with the owner, finite structures are now a rule, with the detection above. Before, Rule 7.10 promised that structure is known at compile time, but a growing value was accepted, which also broke Rule 7.27.

- [ ] **Step 5: Verify.** Run `cargo test -p jobo-cli --test cli` and `cargo test -p jobo-conformance`, then `cargo run -q -p jobo-cli -- conformance drift`. Expected: all pass; `0 drifts`.

- [ ] **Step 6: Commit** `spec: a behavior value never contains one made at the same place (Rule 7.10)`.

### Task 2: Types and layouts in `jobo-ir`

**Files:**
- Create: `crates/jobo-ir/src/types.rs`
- Modify: `crates/jobo-ir/src/lib.rs` (`Program` fields; exports)
- Test: `crates/jobo-ir/tests/types.rs`

**Interfaces:**
- Produces:
  - `pub type TypeId = u32;`
  - `pub enum Type { Unit, Bool, Int, Duration, HostKey, Modifier, Consumer, HostLed, Intent, Output, Source, Key, Half, Behavior, Function, Enum(Vec<Vec<TypeId>>), Record(Vec<TypeId>), Set(TypeId), Option(TypeId) }`. `Enum` holds each variant's payload types.
  - `#[derive(Default)] pub struct Types { list: Vec<Type> }` with `intern(&mut self, t: Type) -> TypeId` (each type stored once) and `get(&self, id: TypeId) -> &Type`.
  - New `Program` fields: `types: Types`, `halves: u16`, `behavior_data: u32` (data words of the largest behavior value, set by Task 4), `state_types: Vec<TypeId>`.
  - `impl Program { pub fn words(&self, t: TypeId) -> u32; pub fn cardinality(&self, t: TypeId) -> Option<u32>; pub fn encode(&self, v: &Value, t: TypeId, out: &mut Vec<u32>); pub fn decode(&self, w: &[u32], t: TypeId) -> Option<Value>; }`
  - `encode` and `decode` cover every type except `Behavior`; plan 2c adds that one.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-ir/tests/types.rs`:
  - `words_of_each_type`: Bool, Int, HostKey and Function are 1; Duration is 2; `Set(Modifier)` is 1 (8 values); `Set(HostKey)` is `ceil(n/32)`, with n the number of host keys in `builtin_constants`; `Option(Duration)` is 3; `Record([Int, Duration])` is 3; `Enum([[], [Int, Int], [Duration]])` is 3; Behavior is `1 + behavior_data`.
  - `cardinality_of_keys_and_sources`: with `keys: 3, encoders: 2`, Key → 3 and Source → 7; Bool → 2; Modifier → 8; an `Enum` without payloads → its variant count; Int → None.
  - `values_round_trip`: for each type, `decode(encode(v)) == Some(v)`. Cover an Int at `i32::MIN`, a Duration above 2³², a set of modifiers, a set of keys, `Some(Intent{…})`, a record, and a variant with a payload.

- [ ] **Step 2: Run** `cargo test -p jobo-ir --test types`. Expected: FAIL, `Types` not found.

- [ ] **Step 3: Implement** `types.rs` and the `Program` fields.
  - Layouts follow the table under "Decisions made while planning".
  - **Encoding of compound values:**
    - An `Intent` is one word: key + 1 (0 for none) in the low byte, `add` in the next byte, `suppress` in the next.
    - An `Output` is a tag word, then the intent or consumer word.
    - A set is bit *i* set for its *i*-th value in the element type's order. Value types order as `Value`'s `Ord` does; an enum orders by variant index.
  - Default the new fields in `Program::default()`.

- [ ] **Step 4: Run** `cargo test -p jobo-ir`. Expected: PASS.

- [ ] **Step 5: Commit** `feat(ir): types, layouts and a word encoding of values`.

### Task 3: Typed expressions and explicit coercions

**Files:**
- Modify: `crates/jobo-ir/src/expr.rs`, `crates/jobo-ir/src/cfg.rs` (Expr becomes a struct; locals typed)
- Create: `crates/jobo-ir/src/validate.rs`
- Modify: `crates/jobo-sema/src/lower/{mod.rs,expr.rs,behavior.rs}` (fill types; coercions)
- Modify: `crates/jobo-interp/src/{eval.rs,run.rs}` (read `e.kind`)
- Test: `crates/jobo-ir/tests/validate.rs`, `crates/jobo-sema/tests/lower_types.rs`, `crates/jobo-interp/tests/conformance_programs.rs`

**Interfaces:**
- Consumes: `Types`, `TypeId`, and the `Program` fields of Task 2.
- Produces:
  - `pub struct Expr { pub ty: TypeId, pub kind: ExprKind }`, with today's variants renamed to `ExprKind`.
  - `Function` and `Behavior` gain `local_types: Vec<TypeId>` (parameters first; `locals` stays its length) and `Function` gains `result: TypeId`.
  - `pub fn validate(p: &Program) -> Result<(), Invalid>` in `jobo-ir`, where `Invalid` names the function or behavior and the problem. It checks:
    - every type id exists;
    - `Local(i)` has the slot's type;
    - `Call` arguments and result match the callee;
    - both operands of `Eq`/`Ne` have one type;
    - `In`'s right side is `Set` of its left side's type;
    - `Field(x, i)` has the record's field type;
    - `Const(v)` decodes back from `encode(v, ty)` (Behavior constants skipped until plan 2c).

- [ ] **Step 1: Write the failing tests.**
  - `crates/jobo-ir/tests/validate.rs`: `validate` accepts a hand-built well-typed function; it rejects `Eq` with an `Int` and a `Bool` operand, and a `Local` whose type differs from its slot's.
  - `crates/jobo-sema/tests/lower_types.rs`:
    - `equality_operands_share_a_type`: for `fn f(k: HostKey, i: KeyIntent) -> Bool { k == i; }` and `fn g(m: Modifier, s: Set<KeyIntent>) -> Bool { m in s; }`, the lowered program passes `validate`, and the operand that changed type is a `Coerce`.
    - `empty_set_and_none_are_typed_by_their_site`: `fn h() -> Set<Modifier> { #{}; }` and `fn n() -> Option<HostKey> { None; }` lower to constants typed `Set(Modifier)` and `Option(HostKey)`.
  - `crates/jobo-interp/tests/conformance_programs.rs`: add `validate(&ir)` for every accepted conformance program before it runs, and fail the test with the file name on `Err`.

- [ ] **Step 2: Run** `cargo test -p jobo-ir --test validate` and `cargo test -p jobo-sema --test lower_types`. Expected: FAIL, `validate` not found.

- [ ] **Step 3: Implement.**
  - Turn `Expr` into `{ ty, kind }`. Every construction in the lowering takes its type from `ty_at(span)` of the source expression, or from the site for synthesized nodes (coercions, intents, field rebuilds).
  - The lowering keeps a map from sema's `TyId` to the IR's `TypeId` (`Names` holds the IR `Types`), and fills `Program::types`, `state_types` and `halves`.
  - At `==`, `!=`, `in` and value patterns, wrap the operand whose type differs from the comparison type in `Coerce` (Rule 7.12).
  - Change the interpreter mechanically to `match &e.kind`; no behavior changes.

- [ ] **Step 4: Run** `cargo test --workspace`, then `cargo run -q -p jobo-cli -- conformance run`. Expected: all pass; conformance 261 passed, 0 failed, 19 skipped; every conformance program validates.

- [ ] **Step 5: Commit** `feat(ir): typed expressions, with explicit coercions for equality`.

### Task 4: Behavior values are finite (Rule 7.10)

**Files:**
- Create: `crates/jobo-sema/src/structures.rs`
- Modify: `crates/jobo-sema/src/lib.rs` (run the pass after `activation`, before `lower`; set `Program::behavior_data` after lowering)
- Modify: `crates/jobo-sema/src/diag/{mod.rs,render.rs}` (new kind)
- Create: `conformance/ch07/tv-7-63.{toml,jobo}`, `conformance/ch07/tv-7-64.{toml,jobo}`; Modify: `conformance/pending.toml`, `conformance/implemented.toml` if Rule 7.10's entry needs it
- Test: `crates/jobo-sema/tests/structures.rs`

**Interfaces:**
- Consumes: `Program::behavior_data` (Task 2).
- Produces:
  - `DiagKind::GrowingBehaviorValue`, code `growing_behavior_value`, error, at the place in the cycle that comes first in the source. Rendered as: "this behavior value can end up inside a value made here, so it can grow without bound (Rule 7.10)".
  - `pub(crate) fn check(p: &Program, out: &mut Vec<Diagnostic>) -> Option<Graph>`: `None` when it reported a cycle.
  - `Graph::data_words(&self, words: &dyn Fn(TyId) -> u32) -> u32`: the largest number of data words a behavior value holds.
    - A place's data words are the words of its arguments that are neither behaviors nor compile-time records of them, plus the largest data words among the places that can reach each behavior argument.
    - For an output item used as a behavior, the data words are the words of its item.

- [ ] **Step 1: Write the failing tests** in `crates/jobo-sema/tests/structures.rs`:
  - `tv_7_63_a_value_that_grows`: TV 7.63's program reports `growing_behavior_value` at the line of `wrap(b: b)`.
  - `tv_7_64_written_nesting`: TV 7.64's program is accepted.
  - `nesting_a_wrapper_is_not_a_cycle`: `behavior hop(tap t: Behavior) { become tap_like(t: t); }` with `tap_like` declared to wait and `become tap t`, and `K0 => hop(tap: hop(tap: A))`. Expected: accepted.
  - `flows_through_a_record_field`: `type Pair = { b: Behavior }`, `behavior grow(p: Pair) { match await { press(other) => { take; become grow(p: Pair { b: grow(p: p) }); }; }; }`. Expected: `growing_behavior_value`.
  - `data_words_of_a_tap_hold`: for TV 7.64's program, `Program::behavior_data` equals the words of the largest item reached (one `Output`: 2 words).

- [ ] **Step 2: Run** `cargo test -p jobo-sema --test structures`. Expected: FAIL, the cycle is not reported.

- [ ] **Step 3: Implement `structures.rs`** as the decision above describes.
  - Walk each function and behavior once, recording for each place its argument expressions and which parameters and locals feed them.
  - Then solve the flow sets by a worklist over parameters until nothing changes, build the edges, and find a cycle with a depth-first search.
  - Store `behavior_data` in the lowered `Program`.

- [ ] **Step 4: Add the cases.** Add `conformance/ch07/tv-7-63` and `tv-7-64`, following the suite's README for static cases (complete programs, since they need a keymap), and remove both ids from `pending.toml`.

- [ ] **Step 5: Run** `cargo test --workspace`, `cargo run -q -p jobo-cli -- conformance run` and `… conformance drift`. Expected: all pass; conformance 263 passed, 0 failed, 19 skipped; `0 drifts`. Every standard-library declaration and every earlier accepted case stays accepted.

- [ ] **Step 6: Commit** `feat(sema): behavior values are finite (Rule 7.10)`.

## After the tasks

Open the pull request with a review guide:
- **Must read:** the Rule 7.10 change and TVs 7.63–7.64; the `Type` enum and the layout decisions; `structures.rs`.
- **Skim:** the lowering's type plumbing and the interpreter's mechanical `e.kind` change.
- **May skip:** the count updates.
