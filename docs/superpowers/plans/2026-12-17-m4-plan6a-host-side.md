# Milestone 4, Plan 6a: The Device Back End, Host Side — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** everything of the device back end that can be built and tested on the development machine, so that plan 6b only has to write the Embassy code around it. Terms (owner, 2026-12-17): the **engine** is the prebuilt Rust executable that runs any program's bytecode on one MCU and bootloader (the interpreter, runtime, input boundary, delivery, USB and scanning); the **firmware** is what is flashed, the engine plus one program's bytecode, written as a UF2 file. The pieces:
- the `nRF52840` MCU and the bootloader word;
- the XIAO nRF52840 board;
- pins and the target in the bytecode;
- the device back end's limits;
- the HID reports;
- the engine's storage and main loop as a `no_std` crate;
- `jobo build` writing a UF2 file.

**Architecture:**
- **Sema** gains:
  - the MCU description `nRF52840`, whose pins are named in port form (`P0_02`);
  - the module `intrinsic.boot` with `adafruit_nrf52`;
  - a board's `bootloader:` setting;
  - boards imported from a module (owner decides, item 1).
- **The board.** The XIAO board is `std/boards/xiao_nrf52840.jobo`.
- **The bytecode.** The IR and the bytecode carry the target (MCU, bootloader) in header words 4 and 5, which exist and are 0 today. The Hardware section gains each key's wiring, each encoder's pins and each indicator's pin.
- **The back end's limits.** What the device back end cannot do (§2, §5.7) is found by sema with spans. It is kept apart from the verdict, and only `jobo build` reports it.
- **Two new `no_std` crates, linked into the engine and tested on the host:**
  - `jobo-usb`: HID report descriptors, the HID usage of each output item, report encoding, and decoding of the host's LED report;
  - `jobo-device`:
    - the engine's storage as pools whose capacities the engine states (owner decides, item 2);
    - what a program needs of each pool;
    - the engine descriptor;
    - `Keyboard`, the main loop's logic: input boundary, runtime with interpreter, delivery, in the caller order `jobo-delivery` documents.
- **`jobo build`** (in `jobo-cli`):
  1. checks and lowers the program;
  2. reports the back end's limits;
  3. reads the prebuilt engine's descriptor;
  4. checks the target pair and the pools;
  5. encodes the bytecode;
  6. writes a UF2 file.

**Tech Stack:** Rust; `jobo-sema`, `jobo-ir`, `jobo-bytecode`, `jobo-cli`, new `jobo-usb` and `jobo-device`; the standard library in `std/`.

**Spec:**
- The milestone 4 design, `docs/superpowers/specs/2026-12-15-milestone-4-device-design.md`:
  - §2 (non-goals);
  - §5.3 (memory bounds; the fixed arena);
  - §5.5–§5.7 (the firmware, `jobo build`, which commands accept what; what §5.5 calls the firmware's crate is the engine);
  - §5.10 (the board declaration);
  - §6.4 (board facts).
- `docs/spec/`:
  - Rules 4.2, 4.3, 4.22, 7.26, 7.27, 10.10;
  - TV 10.34;
  - Rule 7.3 (the HID usages of output items).
- The owner's decision of 2026-12-17 (retrospective item 4): backlog slots stay 56 B. `jobo build` rejects a program whose needs exceed the prebuilt engine's storage, and the engine checks again at start-up.
- The retrospective's item 3: consumer control on its own USB interface, with no boot format.

## The owner decides (Claude's calls in this plan)

1. **The XIAO board lives in the standard library, and boards can be imported.** *Decided: the owner chose this on 2026-12-17.*
   - Today sema resolves only boards and connectors declared in the entry module (`hardware/board.rs` walks the module's own items). Design §5.10 puts the board in a std module, `std.boards.xiao_nrf52840`.
   - Rule 10.10 says any package may declare and export boards.
   - Task 3 therefore lowers boards and connectors of imported modules too. They are resolved in their own module (their `mcu.` and `boot.` qualifiers come from that module's imports), keyed by a reference that is either local or imported.
   - Cost: about half a day.
   - Alternative: the documentation gives the board's text and the user copies it into their entry module. That costs nothing now, but every keyboard carries a copy of the board, and a fix to the board does not reach them.
2. **The engine's storage is a set of pools, one per kind of slot, plus one pool of words.** *Decided: the owner chose this on 2026-12-17.*
   - Design §5.3 says "a fixed arena" in RAM.
   - Carving one byte array into slices of `ActivationSlot`, `ClaimSlot` and the rest needs `unsafe` (alignment, initialization), and then miri (#92).
   - The sizes of those types differ between the development machine and the MCU, so `jobo build` could not compute a byte total on the host.
   - Instead, the engine holds:
     - one static array per slot type: activations, claims, deferred, scoped, interpreter slots, layouts, key states, encoder states, held stamps, held inputs, backlog;
     - one array of `u32` from which every word slice is split with `split_at_mut`: frames, value stack, shared state, base, initial values, offsets.
   - The descriptor states each pool's capacity, and `jobo build` compares counts, which mean the same on both machines.
   - Cost: one pool cannot borrow from another. A program with many claims and few activations is refused, even if the RAM would be enough in total. The capacities are set generously in plan 6b; RAM is 256 KB.
   - A user who hits a limit sees: `needs 300 claims; the engine has 256`.
3. **In the report protocol, the keyboard report's format follows the declared capacity.** *Decided: the owner chose this on 2026-12-17.*
   - Unlimited (`None`): a bitmap of every host key, one bit each, 28 bytes after the modifier byte. Any number of keys can be held.
   - A declared capacity *n*: the usual array of *n* key codes after the modifier byte and a reserved byte.
   - The boot protocol: always the 8-byte boot report of HID 1.11, Appendix B.
   - The consumer report is always a bitmap of the 23 consumer controls, on its own interface (retrospective item 3).
   - The alternative is always the 6-key array, with the capacity enforced by delivery only. Then an unlimited capacity would not mean unlimited on the wire.

Smaller calls, made here and listed so they can be checked:
- `nRF52840` pins are `P0_00`–`P0_31` and `P1_00`–`P1_15`.
  - Names have exactly two digits after the underscore, so `P0_2` is not a pin.
  - The MCU pin index is `32 × port + pin`, which is also what `embassy-nrf` numbers a pin by.
  - Its reserved pins:
    - `P0_18`: the reset pin, which the bootloader enables;
    - `P0_09` and `P0_10`: the NFC pins, which are not GPIO unless UICR is rewritten, and the engine does not rewrite it.
  - Its scan period is 1 ms (design §5.5).
- Target numbers in the bytecode (word 4: MCU, word 5: bootloader):
  - 0 means none;
  - `Virtual` = 1, `nRF52840` = 2;
  - `adafruit_nrf52` = 1.
  - They are constants in `jobo_bytecode::target`, so the engine and the CLI share them.
- The engine descriptor is found by its 8-byte magic `JOBO-EN1`, at a 4-byte-aligned offset in the engine binary. `jobo build` requires exactly one. This needs no linker-script section and no ELF reader.
- The prebuilt engine is a raw binary (`jobo-engine.bin`) starting at the application address that its descriptor states.
  - `jobo build` looks for it at `--engine PATH`, else at `engine/target/thumbv7em-none-eabihf/release/jobo-engine.bin` under the repository (design §5.6).
- The UF2 file:
  - the engine binary's blocks, then the bytecode's blocks at the descriptor's bytecode address;
  - 256-byte payloads;
  - family ID `0xADA52840` (nRF52840), with the family flag `0x2000` set.
- The back end's limits are sema diagnostics (`Analysis::device`). They are rendered like any other, so they have spans, but they do not change the verdict. `jobo check` never shows them (design §5.7).

## Global Constraints

- **Compiler crates** (`jobo-sema`, `jobo-ir`):
  - no `format!`, `write!`, print macros or `to_string` outside tests;
  - no code-generating macros;
  - generic helpers with many closures take `&mut dyn FnMut`;
  - they build for `wasm32-unknown-unknown`.
- **Crates linked into the engine** (`jobo-bytecode`, `jobo-usb`, `jobo-device`, and the ones they use):
  - `#![no_std]`, no allocator, no `unsafe`;
  - never panic, whatever the bytecode or the engine binary holds;
  - they build for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`;
  - both CI steps list them, and so does `CLAUDE.md`'s list.
- **`jobo-cli`** is tooling: it may format and use `std`.
- **No new dependency** in any crate.
- **Spec and documentation edits** get their own commit, before the code (owner's rule).
- **Facts from outside:**
  - The XIAO's pins, the UF2 format and the HID descriptors come from Seeed's published pinout and schematic, Microsoft's UF2 specification and the USB-IF's HID 1.11 and HID Usage Tables 1.7.
  - Each file that uses them names its source in a comment.
  - Never from QMK, TMK, Vial, kanata or ChibiOS (clean room). Subagents follow the same rule.
- **No `grep`, `rg` or `egrep`.** Use the LSP, `sg` or Python.
- **Commits:**
  - end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`;
  - stage by path;
  - run `cargo fmt --all -- --check` before each commit.

## Review Focus

1. **Pin names that look almost right.**
   - On `nRF52840`: `P0_2`, `P0_32`, `P1_16`, `P2_00`, `P02` and `P0_002` are unknown pins. `P0_18` is a reserved pin.
   - On `Virtual`: `P0_02` is unknown, and `P2` is still a pin.
   - Task 2 tests them.
2. **An imported board chosen in `main` for a hardware declaration written against a connector.**
   - Its pins resolve through the imported board.
   - A position the board reserves is reported at the hardware declaration, as for a local board.
   - Task 3 tests it.
3. **Storage exactly enough, and one short.**
   - `Keyboard::new` with every pool at exactly `need` runs.
   - With any one pool one short, it returns `Err(Shortfall)` naming that pool, and never panics.
   - `jobo build` reports the same pool.
   - Tasks 6 and 7 test it.
4. **An engine binary with no descriptor, two descriptors, a truncated descriptor, or a target pair other than the program's.**
   - `jobo build` writes no file and says why.
   - Task 7 tests it.
5. **Programs for `Virtual` and `jobo run`.**
   - The bytecode gains words, but `jobo run`, `jobo test` and every conformance case behave as before.
   - A matrix key, which the device cannot scan, still encodes (as wiring kind "other").
   - Task 4 tests it, and the suite runs.

---

### Task 1: Documentation

**Files:**
- Modify: `docs/implementation/bytecode-format.md` (header words 4–5; section 12's new words)
- Create: `docs/implementation/engine.md`
- Modify: `docs/superpowers/specs/2026-12-15-milestone-4-device-design.md` (the terms: "prebuilt firmware" becomes "prebuilt engine", and a firmware is the engine plus a bytecode)
- Modify: `docs/implementation/order.md` (the arena check replaces "found when the firmware is linked")
- Modify: `docs/superpowers/plans/2026-12-15-milestone-4-roadmap.md` (plan 6 split into 6a and 6b, with one line on why)

- [ ] **Step 1: `bytecode-format.md`.**
  - Header: word 4 is the target MCU and word 5 the bootloader, numbered as the Claude's calls above say.
  - Section 12: after the host words come:
    - per key, three words: wiring kind (0 direct, 1 other), MCU pin, active level (0 low, 1 high), with pin and level 0 for "other";
    - per encoder, its pins A and B;
    - then per indicator, its MCU pin and its lit level.
  - The counts are Info's.
- [ ] **Step 2: `engine.md`.** Open with the three terms: the engine, the bytecode, the firmware (the engine plus a bytecode, as a UF2 file); the interpreter is `jobo-interp`, one part of the engine. Then describe what plan 6b builds against:
  - the descriptor's words: magic `JOBO-EN1` as two words; format version; MCU; bootloader; application address; bytecode address and length in bytes; then each pool's capacity in the order of `jobo_device::Capacity`;
  - the pools;
  - the flash layout for `adafruit_nrf52`:
    - the application at `0x27000`, after the SoftDevice S140 v7 that the bootloader keeps;
    - the bytecode region of 64 KB at `0xDD000`;
    - `0xED000`–`0xF4000` left to the bootloader's user data.
    - All three are to be confirmed against `INFO_UF2.TXT` at bring-up.
  - the UF2 layout;
  - that an engine and a bytecode must come from the same build of Jobo, so the bring-up procedure rebuilds the engine before `jobo build`.
- [ ] **Step 3: `order.md` and the roadmap.**
  - `order.md`: replace "found when the firmware is linked" with: `jobo build` compares the program's needs with the prebuilt engine's storage, and the engine compares them again at start-up.
  - The design document: where "firmware" means the prebuilt executable (§5.3's arena, §5.5, §5.6's descriptor and `firmware/…` path), it becomes "engine", and §5.5 says once that a firmware is the engine plus a program's bytecode. Where it means what is flashed, it stays.
  - The roadmap's plan 6 row becomes 6a (this plan) and 6b (the Embassy engine, USB, scanning, CI), with a paragraph as the earlier splits have.
- [ ] **Step 4: Commit**

```bash
git add docs/implementation/bytecode-format.md docs/implementation/engine.md docs/implementation/order.md docs/superpowers/specs/2026-12-15-milestone-4-device-design.md docs/superpowers/plans/2026-12-15-milestone-4-roadmap.md
git commit -m "docs: the device back end's bytecode words, engine descriptor and flash layout"
```

### Task 2: The `nRF52840` MCU and the bootloader word

**Files:**
- Modify: `crates/jobo-sema/src/hardware/mcu.rs`, `board.rs`
- Modify: `crates/jobo-sema/src/modules.rs`, `names/mod.rs` (the module `intrinsic.boot`)
- Modify: `crates/jobo-sema/src/diag/` (a kind for an unknown bootloader, if `NotA` does not fit)
- Test: `crates/jobo-sema/tests/boards.rs` (new, or the existing hardware test file if one fits)

**Interfaces:**
- Produces:
  - `McuDesc` gains:
    - `naming: PinNaming`, where `enum PinNaming { Flat, Port { per_port: u32 } }`;
    - `id: u32`, the target number.
    - `VIRTUAL` is `Flat` with id 1. `NRF52840` is `Port { per_port: 32 }` with 48 pins, reserved `[9, 10, 18]`, a scan period of 1000 µs and id 2.
  - `MCUS: [&McuDesc; 2]`.
  - `mcu_pin(mcu, name)` parses according to `naming`.
  - `ModuleRef::Boot`; `Entity::Bootloader(u32)` indexes `BOOTLOADERS: [Bootloader; 1]`, where `struct Bootloader { name: &'static str, id: u32 }` and the entry is `adafruit_nrf52` with id 1.
  - `Board` gains `bootloader: Option<u32>`, the target number.

- [ ] **Step 1: Write the failing tests.**
  - `nrf52840_pins_are_named_by_port`:
    - a board with `mcu: mcu.nRF52840; pins { D0 = P0_02; D6 = P1_11; };` and a direct key on `D6` checks clean;
    - each of `P0_2`, `P0_32`, `P1_16`, `P2_00`, `P02` and `P0_002` as a pin is `unknown_pin`;
    - `P0_18` as a key's pin is the reserved-pin error that `Virtual`'s `P24` gives today.
  - `virtual_keeps_flat_names`: on `mcu.Virtual`, `P0_02` is `unknown_pin`, and `P2` checks.
  - `a_board_names_its_bootloader`:
    - `import intrinsic.boot;` and `bootloader: boot.adafruit_nrf52;` check clean;
    - `bootloader: boot.Absent;` is an error at `boot.Absent` (TV 10.34);
    - `bootloader: P2;` is an error;
    - a second `bootloader:` is `duplicate_setting`.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-sema --test boards`
  Expected: FAIL. `nRF52840` is unknown, and `intrinsic.boot` is not a module.
- [ ] **Step 3: Implement**, following the Interfaces block.
  - `intrinsic.boot` is resolved as `intrinsic.mcu` is, in `modules.rs` and `names/mod.rs`.
  - The board's `bootloader:` setting is read in `board()` beside `mcu:`.
  - Keep `wiring.rs`'s use of `VIRTUAL` as the fallback MCU of an open board.
- [ ] **Step 4: Run the tests and the suite.**
  Run: `cargo test -p jobo-sema && cargo run -q -p jobo-cli -- conformance run`
  Expected: PASS. The conformance results are unchanged.
- [ ] **Step 5: Commit**

```bash
git add crates/jobo-sema
git commit -m "feat(sema): the nRF52840 MCU, intrinsic.boot and a board's bootloader (Rule 10.10)"
```

### Task 3: Imported boards, and the XIAO nRF52840 board in the standard library

**Files:**
- Modify: `crates/jobo-sema/src/hardware/board.rs`, `wiring.rs`, `mod.rs`; `crates/jobo-sema/src/assembly.rs` (`main`'s `board:`); `names/` where an imported board resolves
- Create: `std/boards/xiao_nrf52840.jobo`
- Test: `crates/jobo-sema/tests/boards.rs`; `crates/jobo-cli/tests/` (the file `jobo check` reads, with the real `std/`)

**Interfaces:**
- Consumes: Task 2's `Board::bootloader` and `NRF52840`.
- Produces:
  - `Boards` keyed by `BoardRef`, with `enum BoardRef { Local(DeclId), Imported(u32, u32) }` (module, item); the same for connectors.
  - `BoardChoice` holds `BoardRef`.
  - `Entity::Imported(m, item)` of a board or connector kind resolves to `BoardRef::Imported`.
- The board file, `export board XiaoNrf52840 { … }`:
  - `mcu: mcu.nRF52840;`
  - `bootloader: boot.adafruit_nrf52;`
  - printed pins:
    - `D0 = P0_02`, `D1 = P0_03`, `D2 = P0_28`, `D3 = P0_29`;
    - `D4 = P0_04`, `D5 = P0_05`;
    - `D6 = P1_11`, `D7 = P1_12`, `D8 = P1_13`, `D9 = P1_14`, `D10 = P1_15`.
  - parts: `LedRed = P0_26`, `LedGreen = P0_30`, `LedBlue = P0_06` (lit low);
  - reserved:
    - the QSPI flash: `P0_20`–`P0_25`;
    - battery and charging: `P0_13`, `P0_14`, `P0_17`, `P0_31`;
    - the Sense variant's IMU and microphone pins, so the same board serves both (design §2).
  - **Verify every pin against Seeed's published pinout and schematic** before writing it, and cite them in the file's comment. A disagreement with the list above is a ruling in the ledger, and Seeed wins.

- [ ] **Step 1: Write the failing tests.**
  - `an_imported_board_is_used`: a program with `import std.boards.xiao_nrf52840 as xiao;` (or the import form std modules use today) and `board: xiao.XiaoNrf52840`, six direct keys on `D0`–`D5` (active low) and an indicator on `LedRed` (lit low), checks with only Rule 4.3's on-board-part warning.
  - `an_imported_board_reserves_its_pins`: a key on `P0_20` through that board is the reserved-pin error.
  - `an_imported_board_chosen_in_main`: a hardware declaration written against a connector, whose board `main` names as an imported board, resolves its positions through it. A local connector and an imported board that implements it are enough; add a connector to the board file only if the test needs it.
  - In `jobo-cli`'s tests: `jobo check` on the Nape-like program above, with the repository's `std/`, exits 0.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-sema --test boards && cargo test -p jobo-cli`
  Expected: FAIL. The imported board is not a board.
- [ ] **Step 3: Implement.**
  - Lower each imported module's boards and connectors with that module's own names (its imports of `intrinsic.mcu` and `intrinsic.boot`), once per module.
  - Diagnostics inside a std module are not expected: the library is trusted (Rule 9.1). If one arises, it is reported as today's imported declarations report theirs.
- [ ] **Step 4: Run the tests and the suite.**
  Run: `cargo test --workspace && cargo run -q -p jobo-cli -- conformance run`
  Expected: PASS.
- [ ] **Step 5: Commit**

```bash
git add crates/jobo-sema crates/jobo-cli/tests std/boards/xiao_nrf52840.jobo
git commit -m "feat: imported boards, and the XIAO nRF52840 board in the standard library"
```

### Task 4: Pins and the target in the IR and the bytecode

**Files:**
- Modify: `crates/jobo-ir/src/lib.rs` (`Hardware`, `Program`), `crates/jobo-ir/src/bytecode.rs`
- Modify: `crates/jobo-sema/src/hardware/wiring.rs`, `mod.rs` (`boundary` fills the new fields); `crates/jobo-sema/src/lower/` where `Program::hardware` is set
- Modify: `crates/jobo-bytecode/src/hardware.rs`, `format.rs`, `lib.rs` (new `target` module; `Bytecode::in_region`)
- Test: `crates/jobo-ir/tests/bytecode.rs` (or its round-trip file); `crates/jobo-sema/tests/boards.rs`

**Interfaces:**
- Produces, in `jobo_bytecode`:
  - `pub mod target { pub const NONE: u32 = 0; pub const MCU_VIRTUAL: u32 = 1; pub const MCU_NRF52840: u32 = 2; pub const BOOT_ADAFRUIT_NRF52: u32 = 1; }`
  - `enum KeyWiring { Direct { pin: u32, active_high: bool }, Other }`
  - `struct EncoderPins { a: u32, b: u32 }`
  - `struct IndicatorPin { pin: u32, lit_high: bool }`
  - `Bytecode::key_wiring(k) -> Option<KeyWiring>`, `encoder_pins(e) -> Option<EncoderPins>`, `indicator_pin(i) -> Option<IndicatorPin>`, `target() -> (u32, u32)`
  - `Bytecode::in_region(bytes: &[u8]) -> Result<Bytecode, BytecodeError>`: reads the length word at the start of a flash region and opens exactly that many words. Region bytes past the length (old bytecode, erased flash) are ignored.
- Produces, in `jobo_ir`:
  - `Hardware` gains `keys_wiring: Vec<KeyWiring>`, `encoder_pins: Vec<EncoderPins>`, `indicators: Vec<IndicatorPin>`;
  - `Program` gains `target: (u32, u32)` (MCU, bootloader). The types are `jobo_bytecode`'s, re-exported.

- [ ] **Step 1: Write the failing tests.**
  - `pins_round_trip`: an IR program with two direct keys (one active low, one high), one `Other` key, one encoder and two indicators encodes. The reader gives back each wiring and pin, and `target()` gives `(2, 1)`.
  - `a_region_holds_one_bytecode`: a bytecode followed by 100 bytes of `0xFF` opens with `in_region`, with the same section contents. A region whose length word passes its end is `Err(BytecodeError::Length)`, and so is one of 3 bytes.
  - In sema: the Nape-like program of Task 3 lowers with keys `Direct { pin: 2, active_high: false }`, … (D0 = `P0_02` is index 2), the indicator `{ pin: 26, lit_high: false }` and target `(2, 1)`. A program on `VirtualBoard` lowers with target `(1, 0)`.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-ir && cargo test -p jobo-sema --test boards`
  Expected: FAIL to compile. `KeyWiring` and `target` are not found.
- [ ] **Step 3: Implement.**
  - Section 12 as Task 1 documented it.
  - The reader's counts agree with Info's, as `hw_encoders_at` checks today.
  - A key in a matrix lowers to `KeyWiring::Other`.
  - Pins come from the board `main` chooses, or else the declaration's own board, as `boundary()` already chooses the scan period.
- [ ] **Step 4: Run the suite.**
  Run: `cargo test --workspace && cargo run -q -p jobo-cli -- conformance run && cargo clippy -p jobo-bytecode --target thumbv7em-none-eabihf -- -D warnings`
  Expected: PASS. The conformance results are unchanged.
- [ ] **Step 5: Commit**

```bash
git add crates/jobo-ir crates/jobo-sema crates/jobo-bytecode
git commit -m "feat: pins, indicators and the target in the bytecode"
```

### Task 5: The device back end's limits

**Files:**
- Create: `crates/jobo-sema/src/device.rs`
- Modify: `crates/jobo-sema/src/lib.rs` (`Analysis::device`, `Analysis::device_lines`), `diag/mod.rs`, `diag/render.rs`
- Test: `crates/jobo-sema/tests/device.rs`

**Interfaces:**
- Produces:
  - `Analysis` gains `device: Vec<Diagnostic>`, the reasons the device back end cannot build the program, each with a span.
  - `Analysis::device_lines(&self, src) -> Vec<Line>` renders them as `lines` does.
  - New kind `DiagKind::DeviceCannot { what: DeviceLimit }` (code `device_cannot`, severity error), where `enum DeviceLimit { Matrix, NoEngine, … }`.
  - `NoEngine`: the board's MCU and bootloader pair has no prebuilt engine. Today only (`nRF52840`, `adafruit_nrf52`) has one; that includes `Virtual` and a board without `bootloader:`.
  - Add one variant for each further construct that sema accepts today and design §2 lists. Before writing the enum, enumerate them from `hardware/wiring.rs` and the settings sema reads: idle scanning, deep sleep, power settings, a host other than USB, and others. Split halves and round-robin matrices are already left out language-wide (`features.rs`), so they need none.
  - Each is reported once, at the construct: the matrix declaration, or the board's `mcu:` setting.

- [ ] **Step 1: Write the failing tests.**
  - `the_nape_program_has_no_device_limit`: Task 3's program gives `device` empty.
  - `a_matrix_cannot_be_scanned`: the same board with a 2×2 matrix gives one `device_cannot` at the matrix, and the program is still accepted (`is_accepted()`).
  - `a_virtual_board_has_no_engine`: a program on `VirtualBoard` gives `device_cannot` at the board's `mcu:`.
  - One test per further `DeviceLimit` variant.
  - `check_never_shows_device_limits`: `Analysis::lines` of the matrix program has no `device_cannot`.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-sema --test device`
  Expected: FAIL to compile. `device` is not a field.
- [ ] **Step 3: Implement** `device::check(lowered, main) -> Vec<Diagnostic>`, called where `Analysis` is built for an accepted entry module.
- [ ] **Step 4: Run the suite.**
  Run: `cargo test --workspace && cargo clippy -p jobo-sema --target wasm32-unknown-unknown -- -D warnings`
  Expected: PASS.
- [ ] **Step 5: Commit**

```bash
git add crates/jobo-sema
git commit -m "feat(sema): what the device back end cannot build, kept apart from the verdict (design §5.7)"
```

### Task 6: `jobo-usb` and `jobo-device`

**Files:**
- Create: `crates/jobo-usb/` (`Cargo.toml`, `src/lib.rs`, `src/usage.rs`, `src/report.rs`, `src/descriptor.rs`, `tests/`)
- Create: `crates/jobo-device/` (`Cargo.toml`, `src/lib.rs`, `src/pools.rs`, `src/descriptor.rs`, `src/keyboard.rs`, `tests/`)
- Modify: `Cargo.toml` (workspace dependencies), `.github/workflows/ci.yml` (both target steps), `CLAUDE.md` (the list of crates linked into every firmware: add the two, and name the engine)

**Interfaces:**
- `jobo-usb`. It depends on `jobo-runtime` for the report types, and on `jobo-ir` as a dev-dependency for the name tables.
  - `HOST_KEY_USAGES: [u8; 207]`: Rule 7.3's order is usage order, `0x04`–`0xA4`, then `0xB0`–`0xDD`. Verify against ch. 11's appendix.
  - `CONSUMER_USAGES: [u16; 23]`, from Rule 7.3's table.
  - `enum KeyboardFormat { Boot, Array(u8), Bitmap }`, with `KeyboardFormat::of(capacity: Option<u16>, protocol)`: owner's item 3; an array is limited to 255.
  - `keyboard_descriptor(format) -> &'static [u8]`, or for `Array(n)` written into a caller buffer: `fn keyboard_descriptor(format, out: &mut [u8]) -> Option<usize>`.
  - `consumer_descriptor() -> &'static [u8]`.
  - `encode_keyboard(&KeyboardReport, format, out: &mut [u8]) -> Option<usize>` and `encode_consumer(&ConsumerReport, out) -> Option<usize>`.
  - `decode_leds(byte: u8, previous: u8, sink: &mut dyn FnMut(HostEvent))`: one `HostEvent::Led` per changed bit of the five host LEDs (Rule 7.3's LED page order).
- `jobo-device`. It depends on runtime, interp, bytecode, boundary and delivery, and on `jobo-sema` as a dev-dependency to compile test programs.
  - `struct Capacity { words, activations, claims, deferred, scoped, slots, layouts, keys, encoders, held, backlog: u32 }` (`slots` are the interpreter's `ActSlot`s), with `Capacity::fits(&self, need: &Capacity) -> Result<(), Shortfall>`, where `struct Shortfall { pool: Pool, need: u32, have: u32 }` and `enum Pool` names each field.
  - `need(code: &Bytecode, layouts: &mut [Layout]) -> Result<Capacity, NeedError>`: exactly what `Keyboard::new` will take. `NeedError::Layouts(n)` when `layouts` is shorter than the program's `n` types; `NeedError::Bytecode` when a section does not read.
  - `struct Pools<'a> { words: &'a mut [u32], acts: &'a mut [ActivationSlot], claims, deferred, scoped, slots, layouts, keys: &'a mut [KeyState], encoders, stamps: &'a mut [Time], inputs: &'a mut [Input], backlog: &'a mut [(Time, Report)] }`, with `Pools::capacity(&self) -> Capacity`.
  - `struct Descriptor { mcu, bootloader, app_address, bytecode_address, bytecode_len: u32, capacity: Capacity }`, with:
    - `const fn to_words(&self) -> [u32; DESCRIPTOR_WORDS]`;
    - `Descriptor::find(bin: &[u8]) -> Result<(Descriptor, usize), DescriptorError>`, where `DescriptorError` is `Missing`, `Twice` or `Truncated`.
  - `struct Keyboard<'a>` with:
    - `Keyboard::new(code: Bytecode<'a>, pools: Pools<'a>, min_interval: Time) -> Result<Keyboard<'a>, Start>`, where `Start` is a `Shortfall`, a bytecode error or an interpreter `Fault`;
    - `scan(now, closed: &mut dyn FnMut(u16) -> bool)`;
    - `phases(now, encoder, a, b)`;
    - `host(now, HostEvent)`;
    - `connect(now)`, `disconnect(now)`, `suspend(now)`, `resume(now)`, `protocol(now, Protocol)`;
    - `step(now, indicator: &mut dyn FnMut(u16, bool)) -> Option<Action>`: release what the boundary allows, let the runtime advance to the horizon, commit each output to delivery or to `indicator`, settle;
    - `poll(now) -> Option<Report>`, `wake() -> bool`.
  - Suspend and resume go to both the boundary, as host events (Rule 3.4), and delivery, in the order `jobo-delivery`'s module documentation gives.

- [ ] **Step 1: Write the failing tests.**
  - `jobo-usb`:
    - `usages_follow_rule_7_3`: 207 and 23 entries; `A` is `0x04`, `KeypadEnter` is `0x58`, `Mute` is `0xE2`, `WwwFavorites` is `0x22A`.
    - `the_boot_report`: `LShift + A` encodes as `[0x02, 0, 0x04, 0, 0, 0, 0, 0]`. With seven keys held it is the eight bytes that HID 1.11 gives for too many keys: error roll-over `0x01` in all six slots, modifiers kept.
    - `the_bitmap_report`: the bit of `0x04` is set, and 29 bytes are written.
    - `an_array_of_n`: `Array(10)` writes 12 bytes.
    - `the_boot_descriptor_is_hid_appendix_b`: compare with HID 1.11 Appendix B's bytes, typed from the specification and cited.
    - `led_changes`: from `0b00000` to `0b00010` gives one `Led(Caps, true)`.
  - `jobo-device`, with programs compiled through sema and encoded:
    - `need_is_what_new_takes`: for a 6-key program with one tap-hold, `Keyboard::new` over pools sized exactly `need` succeeds. For each `Pool`, one element less fails with that pool's `Shortfall`.
    - `a_key_becomes_a_report`: `K0 => A`, eager debounce. Scans every 1000 µs with `K0` closed from 0 to 30 000 µs, `connect(0)`, and `poll` after each `step`. The reports are `kb{A}`, then `kb{}`, at times consistent with Rule 4.13's *L*.
    - `an_indicator_follows_caps`: a program whose indicator is bound to Caps Lock. `host(t, Led(Caps, true))`, then `step`, calls `indicator(0, true)`.
    - `bootloader_waits_for_delivery`: `K0 => bootloader()`. `step` returns `Some(Action::Bootloader)` only after the reports before it were polled (Rule 6.9; plan 5b's timing).
    - `descriptor_round_trip`: `find` on a buffer with the words at offset 0x400 returns them and 0x400. Absent, twice and cut short give `Missing`, `Twice` and `Truncated`.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-usb -p jobo-device`
  Expected: FAIL to compile. The crates are empty.
- [ ] **Step 3: Implement**, following the Interfaces block. Two points:
  - `Keyboard::new` splits `pools.words` with `split_at_mut` in a fixed order. It returns a `Shortfall` before touching anything if `pools.capacity().fits(&need)` fails.
  - Everything reads the bytecode through `Option`. Nothing indexes without `get`.
- [ ] **Step 4: Run the tests and the target builds.**
  Run: `cargo test -p jobo-usb -p jobo-device && cargo clippy -p jobo-usb -p jobo-device --target thumbv7em-none-eabihf -- -D warnings && cargo clippy -p jobo-usb -p jobo-device --target wasm32-unknown-unknown -- -D warnings && cargo-deny check licenses bans sources`
  Expected: PASS.
- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates/jobo-usb crates/jobo-device .github/workflows/ci.yml CLAUDE.md
git commit -m "feat: jobo-usb and jobo-device, the engine's reports, storage and main loop"
```

### Task 7: `jobo build`

**Files:**
- Create: `crates/jobo-cli/src/build.rs`, `crates/jobo-cli/src/uf2.rs`
- Modify: `crates/jobo-cli/src/main.rs` (usage and dispatch), `crates/jobo-cli/Cargo.toml` (`jobo-device`, `jobo-ir`)
- Test: `crates/jobo-cli/tests/build.rs`

**Interfaces:**
- Consumes:
  - Task 5's `Analysis::device_lines`;
  - Task 6's `need`, `Descriptor::find` and `Capacity::fits`;
  - Task 4's `Program::target`.
- Produces:
  - `jobo build <file> [-o OUT] [--engine PATH] [--std DIR]`. `OUT` defaults to the file's name with `.uf2`.
  - Exit 0 and the file written, or exit 1 with diagnostics and no file.
  - `uf2::write(blocks: &[(u32, &[u8])], family: u32) -> Vec<u8>`.

- [ ] **Step 1: Write the failing tests.** Each builds a fake engine binary in a temporary directory: 0x400 bytes of `0xAA`, then a descriptor of the right pair with generous capacities, then more filler.
  - `builds_a_uf2`:
    - the Nape-like program builds;
    - the file's length is a multiple of 512;
    - every block has the UF2 magic words and family `0xADA52840`;
    - the payloads at the application address equal the engine binary;
    - the payloads at the bytecode address open with `Bytecode::in_region` and give target `(2, 1)`.
  - `a_program_with_errors_writes_nothing`: the `jobo check` output and exit 1.
  - `a_device_limit_writes_nothing`: the matrix program, with `device_cannot` in the output.
  - `a_short_pool_is_named`: a descriptor with `claims: 1` gives a message naming claims, the need and the capacity.
  - `engine_without_descriptor`, `engine_for_another_pair`: a message, and no file.
  - `a_bytecode_too_large_for_its_region`: a descriptor whose bytecode length is 16 bytes gives a message.
- [ ] **Step 2: Run them to verify they fail.**
  Run: `cargo test -p jobo-cli --test build`
  Expected: FAIL. `build` is not a command.
- [ ] **Step 3: Implement**, in the order of the Architecture section. The UF2 fields:
  - magic `0x0A324655`, `0x9E5D5157`;
  - flags `0x2000`;
  - target address, payload size 256, block number, block count, family;
  - 476 bytes of data, zero-filled after the payload;
  - end magic `0x0AB16F30`.
  - Cite Microsoft's UF2 specification in `uf2.rs`.
- [ ] **Step 4: Run the whole suite.**
  Run: `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo run -q -p jobo-cli -- conformance drift && cargo run -q -p jobo-cli -- conformance run`
  Expected: PASS.
- [ ] **Step 5: Commit**

```bash
git add crates/jobo-cli
git commit -m "feat(cli): jobo build writes a UF2 file from the prebuilt engine and the program"
```

---

## What plan 6b does (planned after this plan is merged)

- The `engine/` workspace (Embassy, `embassy-nrf`, `embassy-usb`). Each of its pools is a static array of a stated capacity. Its descriptor is a `#[used]` static of `Descriptor::to_words`.
- Start-up:
  - open the bytecode with `Bytecode::in_region`;
  - check the target and `Capacity::fits`;
  - on failure, blink the on-board LED and start no run (design §5.5).
- Pins: active low gets the pull-up, active high the pull-down.
- The loop:
  - a 1 ms scan;
  - indicators;
  - `bootloader`: GPREGRET `0x57`, then reset;
  - `reset`.
- USB:
  - a keyboard interface with the boot subclass, `SET_PROTOCOL` and the LED output report;
  - a consumer interface;
  - suspend, resume and remote wakeup.
- CI builds the engine and runs `cargo-deny` on its workspace.
- Open for the owner then: what the engine does when the interpreter faults during a run.
