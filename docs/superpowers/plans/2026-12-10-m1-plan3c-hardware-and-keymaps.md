# Milestone 1, Plan 3c: Hardware and Keymaps — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `jobo-sema` checks the hardware layer (ch. 4) against the MCU
`Virtual`, the shape of grids (Rule 8.3), indicator bindings (Rules
4.25, 10.13), keymap declarations (Rule 10.12) and `main` (Rules 8.1,
10.10, 10.11). With this plan, every rule of step 1 of
`docs/implementation/order.md` is implemented on the static side, and
every static vector of step 1 that one module can express runs.

**Architecture:** Hardware declarations are data (Rule 4.1). They do not
go through type inference: a new module `hardware/` **lowers** board,
connector and hardware declarations into plain structs, with every pin
reference resolved to an MCU pin index (Rule 4.2), and then checks the
structs. The lowering reads literal values and constants (through the
evaluator's constant values). A second new module, `assembly.rs`, checks
what joins the parts into a program: `main`, keymap declarations and
bindings. Grid shapes are checked where grids are already expanded
(`patterns.rs`). Both new passes run after `eval` in
`lib.rs::analyze`.

**Tech Stack:** Rust (workspace, edition 2024), no new dependencies.

**Spec:** `docs/spec/`, Rules 3.8; 4.1–4.6, 4.8, 4.9, 4.11, 4.13 (the
bound check), 4.25; 8.1–8.5; 10.8–10.13; with #38 (`intrinsic.mcu`,
`Virtual`, `VirtualBoard`) and #40 (`parts { Led = P21; }`) merged.
Design: `docs/superpowers/specs/2026-12-08-jobo-compiler-design.md`.
**#40 must be merged before Task 1.**

## Decisions this plan makes

- **`Virtual`'s facts are data in `hardware/mcu.rs`.** Pins `P0`–`P29`,
  reserved `P24`, `P25` (Rule 10.10). Its **scan period is 1 ms and its
  clock has no error**, for every scan method: the specification fixes
  no values for *P* and *L* (ch. 4, Decisions), and these are the ones
  ch. 4's vectors assume.
- **The least *L* (Rule 4.13)** is *P* plus the longest **deferred**
  debounce duration of any key, for presses or releases (eager debounce
  adds nothing). With the defaults this gives 1 ms. With deferred
  presses of 5 ms it gives 6 ms, as TV 4.13 and ch. 4's dynamic setups
  state.
- **Required settings.** A hardware declaration that is not split needs
  `board:` (Rule 4.2: each half uses exactly one board), `debounce:`
  (Rule 4.11: the hardware layer *gives* the default) and `host:` (Rules
  4.21, 4.22). A missing one is `missing_setting`. ⚑ The spec does not
  say so in as many words; this is the plan's reading.
- **Left out, pending their spelling.** The host connection's options
  (Rules 4.21, 4.22) are named arguments of `usb()` whose names the spec
  does not give. `usb(…)` with any argument is `left_out` (Rule 7.26).
  An issue records the missing spelling. `deferral_capacity` in `main`
  is `left_out` too, with Rule 5.13.
- **One kind for a pin that does not exist.** A pin reference that is
  not an MCU pin, a printed name or a connector position is
  `unknown_pin`, whether it looks like an MCU pin (`P31`, TV 4.3) or not.
- **A board that implements a connector maps every general-purpose
  position of it.** Power and ground positions are not mapped (ch. 11's
  example). A missing position is `unmapped_position` at the board.
- **One mistake, one error.** A part whose pin does not resolve takes no
  part in the pin-use checks. A hardware declaration with a lowering
  error still gives its keyset to the keymap checks (3a's
  `keyset_of`), so the keymap draws no follow-on errors.
- **Keymap calls.** A keymap declaration may call another keymap
  declaration as `inner(src, …)`, typed `Behavior`. A call from
  anything else is `keymap_call`. Cycles among keymaps reuse
  `call_cycle` (Rule 7.16, extended by Rule 10.12).
- **Rules with nothing new to check.** Rules 3.8, 10.8 and 10.9 are
  already met by 3a's program keyset and 3b's exhaustiveness. Rule 7.18
  constrains `state`, and Rule 7.27 follows from other rules; with
  `state` left out, neither has a check in step 1.
- **Conformance boards.** Ch. 4's cases use the full default board of
  ch. 4's test vectors: `VirtualBoard implements FootprintX` with
  printed names `D0`–`D20`, `FootprintX { pN = DN; }` for `p0`–`p6`, and
  `parts { Led = P21; }`; with `FootprintX` and `FootprintY` declared.
  The cases of other chapters keep their shorter board, which their
  vectors do not depend on.

## Global Constraints

- The compiler crates (`jobo-diag`, `jobo-syntax`, `jobo-sema`) do not
  format (`clippy.toml`). They have no threads, files or clocks, and no
  code-generating macros. Helpers called from many sites take
  `&mut dyn FnMut`. CI builds them for wasm32.
- Diagnostics are data: each new `DiagKind` holds the facts, and
  `diag/render.rs` renders it with `push_str` only.
- Durations are µs in a `u64` (Rule 7.9).
- Never `grep`/`rg`; use LSP, ast-grep, Python or awk. Stage files by
  path. Clean room per `CLAUDE.md`.

## Review Focus

1. **One mistake, one error.** A key on `Q7` (no such pin) draws only
   `unknown_pin`: no pin-use error, no layout error, no keymap error for
   that key. An unknown setting draws only `unknown_setting`.
2. **Constants in hardware values.** `const Deb = 5ms;` then
   `debounce(press: deferred(Deb), …)` is accepted, and the least *L*
   counts it (6 ms).
3. **A broken `main`.** `main` without `hardware`, or naming a keymap as
   the hardware, gives one error at `main` and no panic; the keymap is
   still checked (with no program keyset, as a module).
4. **The matrix grid shorthand** (`Mx { K00 K01; K10 K11; }`): row *i*
   is row pin *i*, cell *j* column pin *j*. More rows than row pins, or a
   row longer than the column pins, is an error naming the row; a gap
   wires nothing.
5. **Pins reserved by the board, and on-board parts.** A key on a pin
   the board lists in `reserved:` is `reserved_pin`. An indicator on the
   LED's pin (`P21`) draws no warning (TV 4.6); a key there draws
   `on_board_part` naming `Led`.

Each has a test in its task.

---

### Task 1: The MCU, boards and connectors (Rules 4.2, 10.10)

**Files:** Create `crates/jobo-sema/src/hardware/mod.rs`,
`hardware/mcu.rs`, `hardware/board.rs`. Modify `modules.rs` (`MCUS`
moves to `mcu.rs`; `names/mod.rs` follows), `lib.rs`, `diag/mod.rs`,
`diag/render.rs`. Test: `crates/jobo-sema/tests/hardware.rs` (with a
helper that builds the ch. 4 default board).

**Interfaces (produced):**
- `pub(crate) struct McuDesc { name: &'static str, pins: u32, reserved: &'static [u32] }`,
  `pub(crate) const VIRTUAL: McuDesc` (`pins: 30`, `reserved: &[24, 25]`),
  `pub(crate) const MCUS: [&McuDesc; 1]`, and
  `fn mcu_pin(mcu: &McuDesc, name: &str) -> Option<u32>` (`"P"` then a
  decimal below `pins`, no leading zero).
- `pub(crate) struct Connector { decl: DeclId, positions: Vec<(String, PositionKind, Span)> }`,
  `enum PositionKind { Io, Power, Ground }`.
- `pub(crate) struct Board { decl: DeclId, mcu: &'static McuDesc, printed: Vec<(String, u32)>, implements: Vec<(DeclId /* connector */, Vec<(String, u32)>)>, reserved: Vec<u32>, parts: Vec<(String, u32)> }`.
- `pub(crate) fn boards(p: &Program, out: &mut Vec<Diagnostic>) -> Boards`,
  where `Boards` maps a board's or connector's `DeclId` to its lowered
  form.
- `DiagKind`: `UnknownPin`, `UnknownSetting`, `MissingSetting { name: &'static str }`,
  `UnmappedPosition { position: String }`, `NotA { expected: Expected }`
  with `enum Expected { Mcu, Board, Connector, Hardware, Keymap, Indicator, PinList, Duration, Level, Diodes, Debounce, Host }`.
  Codes: `unknown_pin`, `unknown_setting`, `missing_setting`,
  `unmapped_position`, `not_a`.

- [ ] **Step 1:** Tests:
  - the default board lowers with no diagnostic;
  - `pins { D0 = P30; }` gives `unknown_pin` (Virtual has `P0`–`P29`);
  - `mcu: mcu.Virtual` missing gives `missing_setting` (`mcu`);
  - `mcu: 3` gives `not_a` (MCU);
  - a board `implements FootprintX` without mapping `p3` gives
    `unmapped_position`;
  - `FootprintX { vcc = D1; }` gives `unknown_setting`, since a power
    position is not mapped;
  - `parts { Led = P21; }` is accepted, and `parts { Led = Q1; }` is
    `unknown_pin`.
- [ ] **Step 2:** Run `cargo test -p jobo-sema --test hardware`.
  Expected: FAIL (module missing).
- [ ] **Step 3:** Implement. Board parts: `mcu:` setting; `pins`,
  `parts` and one section per implemented connector, each of wirings
  `Name = PinRef`; `reserved:` a list of MCU pins. Connector parts:
  `positions { name: Io | Power | Ground; }`. A printed name or part
  value may name an MCU pin or an earlier printed name.
- [ ] **Step 4:** Run the test, then `cargo test --workspace`. Expected:
  PASS.
- [ ] **Step 5:** Commit `feat(sema): the MCU, boards and connectors (Rules 4.2, 10.10)`.

### Task 2: Hardware parts and pins (Rules 4.1–4.3, 4.5, 4.9, 4.11, 4.13)

**Files:** Create `hardware/wiring.rs`. Modify `hardware/mod.rs`,
`lib.rs` (call `hardware::check(program, &consts, errors)` after
`eval`), `diag`. Test: `tests/hardware.rs`.

**Interfaces:**
- Consumes: `Boards`, `mcu_pin`; `eval`'s constant values (the `consts`
  that `patterns::check` already takes).
- Produces:
  - `pub(crate) struct Hardware { decl: DeclId, board: BoardChoice, keys: Vec<Key>, encoders: Vec<Encoder>, indicators: Vec<Indicator>, matrices: Vec<Matrix>, debounce: Debounce, latency: Option<u64>, layouts: Vec<Layout> }`;
  - `enum BoardChoice { Fixed(DeclId), Open(DeclId /* connector */) }`;
  - `struct Key { name: Name, wiring: Wiring, debounce: Option<Debounce> }`,
    `enum Wiring { Direct { pin: u32, active: Level }, Matrix { matrix: u32, row: u32, col: u32, dir: Option<Dir> } }`;
  - `struct Debounce { press: (Mode, u64), release: (Mode, u64) }`;
  - `fn least_latency(h: &Hardware) -> u64`.
- `DiagKind`:
  - `ReservedPin { by: Reserver }` (`Mcu | Board`), code `reserved_pin`;
  - `PinUsedTwice { first: Span }`, code `pin_used_twice`;
  - `OnBoardPart { part: String }`, a **warning**, code `on_board_part`;
  - `NotGeneralPurpose { position: String }`, code `not_general_purpose`;
  - `ConnectorNotImplemented`, code `connector_not_implemented`;
  - `BadResolution`, code `bad_resolution`;
  - `LatencyBelowBound { least: u64 }`, code `latency_below_bound`.
  Argument errors reuse `MissingArgument`, `UnknownArgument`,
  `DuplicateArgument`.

- [ ] **Step 1:** Tests, on the default board:
  - TV 4.1 accepted; TVs 4.2, 4.3 (two errors), 4.4, 4.5, 4.6
    (warning; and `P21` for an indicator: accepted, no warning), 4.12,
    4.13 (`latency: 2ms` error, `20ms` accepted), 4.36;
  - Review Focus 1, 2 and 5;
  - the least *L*: 1 ms with the defaults; a key overriding
    `debounce(press: eager(5ms), release: deferred(8ms))` makes it
    9 ms;
  - `encoder(a: D6, b: D7, resolution: 4, reversed: true)` accepted, and
    with `debounce: …` `unknown_argument` (Rule 4.9);
  - `host: usb(remote_wakeup: true)` gives `left_out`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. Settings: `board`, `keys`, `matrix`,
  `encoder`, `indicator`, `layout`, `debounce`, `host`, `latency`; the
  rest (`halves`, `power`, `boot_keys`, round-robin) are already
  `left_out` by the gate, and anything else is `unknown_setting`. Pin
  uses (Rule 4.3): a direct key's pin, each pin of a matrix (one use for
  the matrix), each encoder phase, an indicator's pin. Report
  `pin_used_twice` at the second use, with the first's span. Values
  are literals, constant names, and calls of the hardware vocabulary
  (`direct`, `matrix`, `encoder`, `led`, `debounce`, `eager`,
  `deferred`, `usb`, `AnyBoardWith`).
- [ ] **Step 4:** Run. Expected: PASS; workspace green.
- [ ] **Step 5:** Commit `feat(sema): hardware parts and pins (Rules 4.1–4.3, 4.5, 4.9, 4.11, 4.13)`.

### Task 3: Keys, matrices and layouts (Rules 4.4, 4.6, 4.8)

**Files:** Create `hardware/layout.rs`. Modify `hardware/wiring.rs`,
`diag`. Test: `tests/hardware.rs`.

**Interfaces:**
- Consumes: `Hardware` from Task 2.
- Produces: `struct Layout { name: Option<Name>, rows: Vec<Vec<Option<u32 /* key */>>>, span: Span }`,
  and `struct Matrix { name: Name, rows: Vec<u32>, cols: Vec<u32>, diodes: Diodes }`.
  `patterns.rs` keeps its own layout reading; Task 4 checks grids
  against it.
- `DiagKind`:
  - `DuplicateWiring { first: Span }`, code `duplicate_wiring`;
  - `NotRowAndColumn`, code `not_row_and_column` (a key whose two pins
    are not one row pin and one column pin of its matrix);
  - `DirectionRequired` / `DirectionNotAllowed`, codes
    `direction_required` / `direction_not_allowed` (duplex or not);
  - `MatrixGridShape { row: u32 }`, code `matrix_grid_shape`;
  - `LayoutCell { row: u32, problem: CellProblem }`
    (`NotAKey | Repeated`), code `layout_cell`;
  - `MissingFromLayouts { key: String }`, code `missing_from_layouts`;
  - `UnnamedLayout`, code `unnamed_layout`.
  A key, encoder or indicator name declared twice reuses
  `DuplicateName`; two layouts with one name too.

- [ ] **Step 1:** Tests: TVs 4.7 (two errors), 4.8, 4.9 (accepted, and
  its `RowToCol` variant: error), 4.11 (row 2 named twice, `K2`
  missing), 4.17 (accepted), 4.42 (each variant); Review Focus 4; a pin
  that is a row of one matrix and a column of another is
  `pin_used_twice`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. Duplex keys share a crossing only with
  opposite directions; a non-duplex matrix has at most one key per
  crossing (`duplicate_wiring`).
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): keys, matrices and layouts (Rules 4.4, 4.6, 4.8)`.

### Task 4: Grid shapes (Rule 8.3)

**Files:** Modify `crates/jobo-sema/src/patterns.rs` (where grids are
expanded against layouts), `diag`. Test: `tests/patterns.rs`.

**Interfaces:**
- `DiagKind::GridShape { row: u32, problem: GridProblem }`, with
  `enum GridProblem { Rows { expected: u32, found: u32 }, Cells { expected: u32, found: u32 }, CellAtGap { cell: u32 }, GapAtKey { cell: u32 } }`,
  code `grid_shape`. One diagnostic per grid: the first row that
  differs.

- [ ] **Step 1:** Tests: TVs 8.2 (accepted), 8.3 (row 2: 5 cells for 6),
  8.4 (row 3: `Tab` at a gap), 8.5 (`duplicate_entry`), 8.6
  (`unreachable`). A grid naming a layout the keyset does not have is
  `unknown_name` alone. A grid with a wrong shape adds no branches, so
  it draws no `not_exhaustive` too.
- [ ] **Step 2:** Run. Expected: FAIL on 8.3 and 8.4 (shape unchecked);
  8.2, 8.5, 8.6 already pass.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run. Expected: PASS.
- [ ] **Step 5:** Commit `feat(sema): grid shapes (Rule 8.3)`.

### Task 5: `main`, keymap declarations and bindings (Rules 4.25, 8.1, 10.10–10.13)

**Files:** Create `crates/jobo-sema/src/assembly.rs`. Modify `lib.rs`,
`infer/expr.rs` (calls of keymap declarations), `control.rs` (keymaps
in the call graph), `diag`. Test: `tests/assembly.rs`.

**Interfaces:**
- Consumes: `Hardware` (its `board` and `indicators`).
- `DiagKind`:
  - `KeymapCall`, code `keymap_call` (Rule 10.12: only a keymap
    declaration calls one);
  - `KeymapParams`, code `keymap_params` (`main` names a keymap with
    further parameters);
  - `BoardNotOpen` / `BoardNotChosen` / `BoardLacksConnector { connector: String }`,
    codes `board_not_open`, `board_not_chosen`,
    `board_lacks_connector` (Rule 10.10);
  - `NoBinding { indicator: String }` at the indicator, and
    `SecondBinding { first: Span }`, codes `no_binding`,
    `second_binding` (Rules 4.25, 10.13);
  - `NotA { expected: Indicator }` for a binding of something else.
  A missing `hardware` or `keymap` field reuses `MissingField`; an
  unknown field `UnknownField`; a second `main` `DuplicateName`.

- [ ] **Step 1:** Tests:
  - TVs 4.15, 4.16, 4.35 (two errors), 8.47, 10.20 (error; with
    `board: VirtualBoard` accepted), 10.21, 10.24;
  - `main = Firmware { keymap: keys }` gives `missing_field`;
    `Firmware { hardware: Pad }` too (Rule 8.1);
  - Review Focus 3;
  - `keymap keys(src) = inner(src);` with `keymap inner(src) = A;` is
    accepted; `fn f(s: InputSource) -> Behavior { inner(s); }` gives
    `keymap_call`; two keymaps calling each other give `call_cycle`;
  - `main` naming `keymap keys(src, n: Int)` gives `keymap_params`;
  - `deferral_capacity: 8` gives `left_out`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. `main`'s fields are compile-time names
  (Rule 10.11): `hardware` names a hardware declaration, `keymap` a
  keymap declaration, `board` a board.
- [ ] **Step 4:** Run. Expected: PASS; workspace green.
- [ ] **Step 5:** Commit `feat(sema): main, keymap declarations and bindings (Rules 4.25, 8.1, 10.10–10.13)`.

### Task 6: Conformance cases

- [ ] **Step 1:** Write case files for the static vectors of step 1
  that this plan makes runnable:
  - **ch. 3:** 3.26, 3.27
  - **ch. 4:** 4.1–4.9, 4.11–4.13, 4.15–4.17, 4.35, 4.36, 4.42
  - **ch. 7:** 7.21
  - **ch. 8:** 8.1–8.6, 8.8, 8.9, 8.16, 8.20, 8.43, 8.47, 8.48
  - **ch. 10:** 10.13–10.16, 10.20–10.22, 10.24

  Ch. 4's cases use the full default board (Decisions). A case is a
  module where conformance/README.md allows; these mostly are not,
  since they have hardware or a keymap. Add `needs` where the program
  uses a later rule: state → 3.6, `tap_or_hold` → 9.6, keysets → 10.6,
  extensions → 10.7, `mapping` → 5.16. TVs 10.5, 10.8 and 10.23 need
  several user modules and stay pending; add them to the README's list.
- [ ] **Step 2:** Add the remaining rules of step 1 to
  `implemented.toml`: 3.4, 3.5, 3.8, 3.9, 3.13–3.16; 4.1–4.6, 4.8, 4.9,
  4.11–4.16, 4.20–4.25; 7.18, 7.27; 8.1–8.5; 10.8–10.13. As with plan
  3b's ch. 5 rules, a rule is listed once its static side exists. Its
  dynamic vectors stay skipped until the interpreter (plan 5).
  Update `pending.toml`.
- [ ] **Step 3:** Run conformance and drift. Expected: no failure, 0
  drifts; TVs 11.14 and 11.24 now run.
- [ ] **Step 4:** Commit `test(conformance): cases for hardware and keymaps`.
