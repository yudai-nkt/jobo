# Milestone 4, Plan 6b: The Engine — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the engine: the prebuilt Embassy executable for `nRF52840` with `adafruit_nrf52`. `jobo build` turns it, with one program's bytecode, into a UF2 firmware that runs the program on a bare XIAO nRF52840. Every engine failure is visible over USB, because the owner has no debug probe.

**Architecture:**
- **What stays in the host-tested crates.** Everything that can be tested on the development machine goes into `jobo-device` (Tasks 1–3):
  - const constructors for every pool element, so the engine's pools can be `static` arrays;
  - a new capacity, the nesting levels the engine's stack holds;
  - opening the bytecode region against the engine's descriptor;
  - the text of the engine's status, written without `format!`.
- **The engine.** It lives in its own Cargo workspace under `engine/` (design §5.5) and is a thin layer of hardware glue (Tasks 4–7):
  - start-up;
  - a table of the 48 pins;
  - a scan loop every 1 ms;
  - USB: HID keyboard, HID consumer control and a CDC-ACM serial interface for diagnostics;
  - the panic handler;
  - entry to the bootloader, and reset.
- **Tests.** The engine has no host tests. It is verified in three ways:
  - by building it, for `thumbv7em-none-eabihf`, in release, with clippy and cargo-deny;
  - by `jobo build` on the real engine binary in CI;
  - by bring-up on the bare XIAO (Task 8's procedure).
- **The USB seam for #117.** The USB code is confined to `engine/src/usb.rs`. The main loop exchanges plain messages with it through `embassy-sync` channels.

**Tech Stack:**
- `embassy-nrf` 0.11 (features `nrf52840`, `time-driver-rtc1`, `gpiote`);
- `embassy-usb` 0.7;
- `embassy-executor` 0.10 (`platform-cortex-m`, `executor-thread`);
- `embassy-time` 0.5;
- `embassy-sync` 0.9;
- `static_cell` 2;
- `cortex-m` 0.7, `cortex-m-rt` 0.7 (feature `paint-stack`);
- `llvm-tools` (rustup component) for `llvm-objcopy`.

**Spec:**
- Milestone 4 design, `docs/superpowers/specs/2026-12-15-milestone-4-device-design.md`:
  - §5.3 (fixed storage);
  - §5.5 (the engine);
  - §6.4 (board facts);
  - §6.5 (`reset` and `bootloader`);
  - §8 (bring-up).
- `docs/implementation/engine.md` (descriptor, pools, flash layout, UF2).
- Rules 4.12, 4.13, 4.20–4.22, 6.9.
- Plan 6a's `jobo-device` caller order (`Keyboard` docs): connect → protocol → suspend/resume → inputs → step.

## The owner decides (Claude's calls in this plan)

The owner accepted all seven on 2026-12-18, with the notes marked **Owner:** below.

1. **Start-up failures are reported over USB, not by blinking an on-board LED.**
   - Design §5.5 says the engine blinks "an on-board LED (the board's own)". But the engine is per MCU and bootloader, not per board, so it cannot know which pin is an LED. On another nRF52840 board, driving the XIAO's LED pin could drive a pin that is wired to a switch.
   - Instead, the engine always enumerates on USB. When it cannot start a run, it sends no keys, and its diagnostics interface (item 2) says why: no bytecode, wrong target, a pool too small (named, with need and capacity), or the interpreter refusing the bytecode.
   - Alternative: put the board's status LED in the bytecode. That helps only when the bytecode can be read at all.
   - Cost if wrong: small. An LED can be added later, once the bytecode names one.

2. **The diagnostics channel is a CDC-ACM serial interface, in every build.**
   - Without a probe, USB is the only way to see inside the engine. Engine logs go out as plain text lines, readable with `screen /dev/tty.usbmodem*`. The engine repeats its status every second while the port is open.
   - The interface is present in the build the owner assembles with too, because problems found at assembly need it most.
   - Alternative: only in a debug build. That saves one interface and a few KB, but leaves the shipped device opaque.
   - Cost: two more endpoints. The nRF52840 has 8 each way.
   - **Owner:** if flash or RAM runs short later, the interface is a candidate to drop.

3. **A runtime panic (#114) marks itself and resets; the next start reports it and does not run.**
   - The panic handler writes a marker to `GPREGRET2`, which survives a reset but not a power cycle, and resets the MCU.
   - At start, the engine reads and clears the marker. If it was set, the engine enumerates with diagnostics ("the last run panicked") and runs nothing until the device is unplugged. This avoids a reset loop.
   - Unplugging and replugging gives an ordinary start.
   - **Owner:** what to do on each diagnostic, this one included, is written down for users (Task 8, `engine.md`), until a documentation site exists.
   - Alternatives:
     - halt, which is silent;
     - enter the bootloader, which is confusing, since the drive appears on its own.

4. **The engine has two small `unsafe` blocks; the library crates keep none.**
   - (a) **The bytecode region as a slice:** `core::slice::from_raw_parts(0xDD000 as *const u8, 0x10000)`. Flash is mapped and never written while the engine runs.
   - (b) **The stack's high-water mark:** reading the painted stack for diagnostics (item 5).
   - Each block is in its own module (`flash.rs`, `stack.rs`) with a `// SAFETY:` comment, and `#![deny(unsafe_op_in_unsafe_fn)]` is set. This is the trigger #92 (miri) waits for. miri cannot run these addresses, so #92 stays open for the library crates.
   - Alternative for (a): copy the bytecode into RAM through `Nvmc`'s safe read. That costs up to 64 KB of the 256 KB RAM.

5. **The engine states how many nesting levels its stack holds, and bring-up measures it.**
   - The interpreter uses native stack for each nesting level, and the format allows 1024. At 100–300 bytes a level, 1024 levels do not fit in the RAM.
   - `Capacity` gains `depth`: the nesting levels the engine's stack holds. `need` gives the program's `Info.depth`. `jobo build` and the engine compare them like any pool, and name the shortfall "nesting levels".
   - The engine reserves a stack of 96 KiB and starts with `depth: 128`, a guess of 750 bytes a level. Bring-up runs a deeply nested program, reads the high-water mark (item 4b), and sets the real figure.
   - The Nape program needs 6.
   - **Owner:** an interpreter that does not recurse on the native stack is #118, after the MVP.

6. **USB VID/PID: pid.codes' test pair `0x1209:0x0001` for the MVP; a real PID before release is #119.**
   - pid.codes gives free PIDs to open-source hardware, but a request takes days.
   - The test PIDs may collide with other people's test devices, and that is acceptable for one owner's keyboard.
   - Product string: "Jobo keyboard". Manufacturer: "Jobo".
   - **Owner:** #119 also covers per-keyboard overrides and a note that products use their own IDs. A shared free ID (V-USB's, as keyberon uses) was considered and rejected.

7. **The pools' capacities: about 127 KiB of the RAM.**
   - The capacities, with each slot's size measured on the host (alignment matches `thumbv7em`):
     - words 8192 (32 KiB);
     - activations 256 (10 KiB);
     - claims 512 (8 KiB);
     - deferred 512 (12 KiB);
     - scoped 256 (4 KiB);
     - slots 256 (3 KiB);
     - layouts 512 (6 KiB);
     - keys 128 (12 KiB);
     - encoders 16;
     - held 1024 (12 KiB);
     - backlog 512 (28 KiB);
     - depth 128.
   - The Nape program needs at most 118 of any pool (its backlog).
   - With the 96 KiB stack and USB's buffers, this leaves roughly 25 KiB free. The figures can be tuned after bring-up without touching any program.
   - **Owner:** accepted for now.

## Global Constraints

- The clean room (CLAUDE.md):
  - Never read QMK, TMK, Vial or kanata source.
  - Never read ChibiOS.
  - Embassy, RMK, ZMK and the Adafruit nRF52 bootloader (MIT) may be read.
  - Subagents are told so.
- **Never use `grep`, `rg` or `egrep`.** Use the LSP, `ast-grep` or Python.
- The library crates (`jobo-device` and the rest) stay `#![no_std]`, with no allocator and no `unsafe`. The compiler-side rules (no `format!`) apply to `jobo-device`.
- The engine is not a compiler crate: `core::fmt` may be used there, for diagnostics.
- English in committed docs. Spec and doc edits go in their own commit, before the code.
- Run `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` before each commit. In `engine/`, the same with `--manifest-path engine/Cargo.toml`.
- Terms: engine, bytecode, firmware, interpreter (`engine.md`). Never "prebuilt firmware".
- Flash layout: application at `0x27000`; bytecode region `0xDD000`–`0xED000`; bootloader from `0xF4000` (confirmed against the bootloader's own linker script, `linker/nrf52840.ld`).
- RAM: `0x20000008`, length `256K - 8`. The SoftDevice is not enabled, and the MBR keeps the first 8 bytes.
- Bootloader entry: write `0x57` (`DFU_MAGIC_UF2_RESET`) to `POWER.GPREGRET`, then reset. Source: the bootloader's `src/main.c`.
- Scan period: 1 ms. LF clock: internal RC. HF clock: external crystal (needed by USB).

## Review Focus

1. **An erased or stale bytecode region** (all `0xFF`, or the bytecode of an earlier build): the engine must enumerate and report "no bytecode" or "wrong target". It must never run, and never panic. Test: Task 3's `open` tests on an erased region and a bad CRC.
2. **The host sends an LED report before `configured`, or right after a protocol switch:** it must enter the boundary as a host event and nothing else. Test: Task 6's `UsbEvent` translation test in `jobo-device`.
3. **A suspend that arrives while reports wait in the backlog:** no write may be attempted while suspended. The report waits for `resume` or for remote wakeup (Rule 4.21). Test: Task 6's `no_report_while_suspended`.
4. **A panic during the first start after flashing:** the marker must stop a reset loop. Tests: Task 7's `a_marked_start_reports_the_panic_and_runs_nothing`, and bring-up step 7 (Task 8).
5. **A program whose nesting exceeds the engine's depth:** `jobo build` refuses it and names "nesting levels". Test: Task 2's `a_deep_program_is_short_of_nesting_levels`.

---

### Task 1: Const constructors for every pool element

**Files:**
- Modify:
  - `crates/jobo-runtime/src/{queue.rs, claims.rs, defer.rs, state.rs, event.rs}`;
  - `crates/jobo-interp/src/storage.rs`;
  - `crates/jobo-bytecode/src/layout.rs`;
  - `crates/jobo-boundary/src/{key.rs, encoder.rs}`;
  - `crates/jobo-delivery/src/delivery.rs`.
- Test: `crates/jobo-device/tests/statics.rs`.

**Interfaces:**
- Produces: a `pub const EMPTY: Self` on each of `ActivationSlot`, `ClaimSlot`, `DeferredSlot`, `ScopedSlot`, `ActSlot`, `Layout`, `KeyState`, `EncoderState`, `Input` and `Report`. Each equals that type's `Default` where one exists.
  - For `Input`, `EMPTY` is `Input::Press(Key(0))`. For `Report`, it is the empty keyboard report, as its `Default` impl gives today.
  - The engine holds each pool as `static_cell::ConstStaticCell<[T; N]>`, made by `ConstStaticCell::new([T::EMPTY; N])`. That puts it in `.data` or `.bss`, never on the stack, and `take()` gives `&'static mut [T; N]` once.

- [ ] **Step 1: Write the failing test.** `crates/jobo-device/tests/statics.rs`:
  - `const` arrays of each type, built from `[T::EMPTY; 4]`;
  - `pools_from_consts`: a `Pools` over `&mut` copies of them gives `capacity()` with 4 in each field (held is `min(stamps, inputs)`);
  - `empty_is_default`: `T::EMPTY == T::default()` for every type with `Default` and `PartialEq`. For the types without `PartialEq`, compare `{:?}` (tests may format).
- [ ] **Step 2:** `cargo test -p jobo-device --test statics`. Expected: FAIL, no `EMPTY`.
- [ ] **Step 3:** Add each `EMPTY` as a `const` built field by field. Where a field's type has no const constructor, give that type an `EMPTY` too. `KeyState`'s and `EncoderState`'s settings get `KeySetting::EMPTY` and `EncoderSetting { resolution: 1, reversed: false }`.
- [ ] **Step 4:** `cargo test --workspace`, then the thumbv7em and wasm builds of the no_std crates (CI's list). Expected: all pass.
- [ ] **Step 5: Commit** `feat: const EMPTY for every pool element, for the engine's static pools`.

### Task 2: The nesting levels as a capacity

**Files:**
- Modify (doc first, own commit):
  - `docs/implementation/engine.md` (descriptor word 19 = depth; `DESCRIPTOR_WORDS` 20);
  - design §5.5 (items 1–5 of this plan: start-up failures over USB, CDC diagnostics, the panic marker, the two `unsafe` blocks, depth).
- Modify (code):
  - `crates/jobo-device/src/pools.rs` (`Pool::Depth`, `Capacity.depth`, `POOLS` length 12);
  - `crates/jobo-device/src/descriptor.rs`;
  - `crates/jobo-device/src/keyboard.rs` (`new` checks depth through `fits`);
  - `crates/jobo-cli/src/build.rs` (`pool_name(Pool::Depth) = "nesting levels"`).
- Test:
  - `crates/jobo-device/tests/keyboard.rs`;
  - `crates/jobo-cli/tests/build.rs`.

**Interfaces:**
- Produces: `Capacity { …, depth: u32 }` (last field). `need(code, layouts)` sets `depth = info.depth`. `Pools` has no slice for it: `Pools::capacity` takes the stack's level count from a new field `Pools.depth: u32`, which the caller states.

- [ ] **Step 1: Failing tests:**
  - `jobo-device`: `the_need_includes_depth` (`need` on the Nape bytecode gives `depth == 6`);
  - `a_shallow_stack_is_short` (`Keyboard::new` with `Pools.depth = 5` gives `Err(Start::Short(Shortfall { pool: Pool::Depth, need: 6, have: 5 }))`);
  - `jobo-cli`: `a_deep_program_is_short_of_nesting_levels` (descriptor depth 5, Nape → exit 1, stderr names "nesting levels", "needs 6" and "has 5");
  - the descriptor round trip with 20 words.
- [ ] **Step 2:** Run them. Expected: FAIL to compile.
- [ ] **Step 3:** Implement. `DESCRIPTOR_VERSION` stays 1 (before the first release, engine and `jobo build` come from one build, `engine.md`).
- [ ] **Step 4:** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** the docs (`docs: the engine's start-up failures, diagnostics, panic marker and nesting levels`), then the code (`feat: the nesting levels the engine's stack holds, as a capacity`).

### Task 3: Opening the region, and the status text

**Files:**
- Create: `crates/jobo-device/src/status.rs`.
- Test: `crates/jobo-device/tests/status.rs`.

**Interfaces:**
- Produces:
  - `pub fn open<'a>(region: &'a [u8], d: &Descriptor) -> Result<Bytecode<'a>, Status>`: `Bytecode::in_region`, then the target words against `(d.mcu, d.bootloader)`.
  - `pub enum Status`:
    - `Running`;
    - `NoBytecode(BytecodeError)`;
    - `Target { engine: (u32, u32), program: (u32, u32) }`;
    - `Start(Start)`;
    - `Fault(Fault)`;
    - `Panicked`.
  - `pub fn describe(s: &Status, out: &mut dyn FnMut(&str))`: one line, in pieces, numbers in decimal through a private `fn decimal(n: u64, buf: &mut [u8; 20]) -> &str`. Target names come from `jobo_bytecode::target`, as `jobo build`'s `target_name` does.

- [ ] **Step 1: Failing tests:**
  - `an_erased_region_is_no_bytecode`: `[0xFF; 4096]` gives `Err(Status::NoBytecode(_))`;
  - `a_bad_checksum_is_no_bytecode`;
  - `another_target_is_named`: the Nape bytecode against a descriptor with mcu 0 gives `Target { engine: (0, 1), program: (1, 1) }`;
  - `the_nape_bytecode_opens`;
  - `describe` texts, asserted whole:
    - `Short(Words, 24, 3)` gives `"cannot start: the program needs 24 words, the engine has 3"`;
    - `Target` gives `"cannot start: the engine is for nRF52840 with bootloader adafruit_nrf52, the program for Virtual with no bootloader"`;
    - `Panicked` gives `"the last run panicked; unplug the keyboard to start again"`;
    - `Running` gives `"running"`.
- [ ] **Step 2:** Run. Expected: FAIL (no module).
- [ ] **Step 3:** Implement. The pool names are the same words `jobo build` uses. Move `pool_name` from `jobo-cli` into `jobo-device` as `Pool::name(self) -> &'static str`, and use it in both.
- [ ] **Step 4:** `cargo test --workspace` and clippy. Expected: PASS.
- [ ] **Step 5: Commit** `feat(device): open the bytecode region against the descriptor, and the engine's status text`.

### Task 4: The engine workspace, its start-up and its descriptor

**Files:**
- Create:
  - `engine/Cargo.toml` (workspace with one package `jobo-engine`, path dependencies on `../crates/*`, `[profile.release] opt-level = "s", lto = true, debug = true, panic = "abort"`);
  - `engine/.cargo/config.toml` (`build.target = "thumbv7em-none-eabihf"`, `rustflags = ["-C", "link-arg=-Tlink.x"]`);
  - `engine/memory.x`:
    - FLASH `0x27000`, length `0xDD000 - 0x27000`;
    - RAM `0x20000008`, length `256K - 8`;
    - `ASSERT(_stack_start - _stack_end >= 96K, "the engine's stack is under 96 KiB")`. In cortex-m-rt 0.7.7, `_stack_end` is the end of the statics, so the link fails if the pools grow into the stack;
  - `engine/build.rs` (copies `memory.x` to `OUT_DIR`);
  - `engine/build.sh` (`cargo build --release`, then the sysroot's `llvm-objcopy -O binary` to `target/thumbv7em-none-eabihf/release/jobo-engine.bin`);
  - `engine/src/main.rs`;
  - `engine/src/flash.rs`;
  - `engine/src/pools.rs`;
  - `engine/src/usb.rs`, with only the CDC-ACM interface for now (Task 6 adds the HID interfaces, Task 7 the full diagnostics).
- Modify: `rust-toolchain.toml` (add the `llvm-tools` component).

**Interfaces:**
- Produces:
  - `#[used] static DESCRIPTOR: [u32; DESCRIPTOR_WORDS]` from `Descriptor { mcu: Mcu::Nrf52840.word(), bootloader: Bootloader::AdafruitNrf52.word(), app_address: 0x27000, bytecode_address: 0xDD000, bytecode_len: 0x10000, capacity: CAPACITY }.to_words()`;
  - `pub const CAPACITY: Capacity` (item 7's numbers);
  - `flash::region() -> &'static [u8]`;
  - `pools::take() -> Pools<'static>` (the `ConstStaticCell`s of Task 1, called once; `depth` from `CAPACITY`).

- [ ] **Step 1:** Write the files. `main` initialises `embassy_nrf` (LF RC, HF crystal), takes the pools, calls `jobo_device::open` and `Keyboard::new`, and stores the resulting `Status`. It starts USB with the CDC-ACM interface alone (VID/PID and strings of item 6) and, while DTR is set, writes the status line every second through `jobo_device::describe`. Tasks 5–7 add scanning, the HID interfaces and the rest of the diagnostics.
- [ ] **Step 2:** `cd engine && ./build.sh`. Expected: builds. The `.bin` exists and is smaller than `0xDD000 - 0x27000` bytes.
- [ ] **Step 3:** `cargo run -p jobo-cli -- build crates/jobo-cli/tests/programs/nape.jobo -o /tmp/nape.uf2`. Expected: exit 0. This is the first time `jobo build` reads a real engine.
- [ ] **Step 4:** clippy on `engine/` with `-D warnings`, and `cargo deny --manifest-path engine/Cargo.toml check --config deny.toml`. Expected: clean.
- [ ] **Step 5: Commit** `feat(engine): the engine workspace, its descriptor and start-up`.
- [ ] **Step 6: The first check on hardware (the owner).** Without a probe, a wrong clock, memory layout or vector table shows nothing at all, so it is caught here, before Tasks 5–7 build on it. Push the branch and ask the owner to:
  1. double-tap reset on the bare XIAO and read `INFO_UF2.TXT`;
  2. copy `/tmp/nape.uf2` to the drive;
  3. run `screen /dev/tty.usbmodem*`.

  Expected: the port appears and prints `running` every second. Execution waits for the result. If nothing appears, debug this before Task 5.

### Task 5: Pins and the scan loop

**Files:**
- Create: `engine/src/pins.rs`, `engine/src/scan.rs`.
- Modify: `engine/src/main.rs`.

**Interfaces:**
- Consumes: `Bytecode::key_wiring`, `indicator_pin`; `Keyboard::scan`, `step`.
- Produces:
  - `pins::table(p: Peripherals) -> [Option<Peri<'static, AnyPin>>; 48]`: every `p.P0_00`…`p.P1_15` by index, written out, no `AnyPin::steal`;
  - `scan::Keys { inputs: [Option<Input<'static>>; CAPACITY.keys as usize] }`, with `fn closed(&self, k: u16) -> bool`;
  - `scan::Indicators`;
  - the loop: `Ticker::every(1 ms)` →
    1. `kb.scan(now, &mut |k| keys.closed(k))`;
    2. drain the USB event channel (Task 6) in the caller order;
    3. `kb.step(now, &mut |i, on| indicators.set(i, on))`;
    4. act on `Action`;
    5. `poll` while not suspended and the writer is free.

- Key pins: `Pull::Up` when active low, `Pull::Down` when active high (design §5.5). `KeyWiring::Other` is never configured: sema refuses matrices for the device (6a).
- Indicators: `Output` at the unlit level; `set(i, on)` drives `lit_high == on`.
- `now` is `Instant::now().as_micros()`.

- [ ] **Step 1:** Write the modules. A pin index ≥ 48, or one already taken, makes the status `Start(Start::Bytecode)` and nothing runs. Sema cannot produce this; damaged bytecode can.
- [ ] **Step 2:** `./build.sh` and clippy. Expected: clean.
- [ ] **Step 3: Commit** `feat(engine): direct-pin keys and indicators, scanned every 1 ms`.

### Task 6: USB

**Files:**
- Create:
  - `crates/jobo-device/src/link.rs` (the messages, host-testable);
  - `crates/jobo-device/tests/link.rs`.
- Modify: `engine/src/usb.rs` (from Task 4), `engine/src/main.rs`, `engine/src/scan.rs`.

**Interfaces:**
- Produces (in `jobo-device`):
  - `pub enum UsbEvent { Configured, Deconfigured, Suspended, Resumed, Protocol(Protocol), Leds(u8) }`;
  - `pub fn deliver(kb: &mut Keyboard<'_>, now: Time, e: UsbEvent, leds: &mut u8) -> bool`: translates one event in the caller order. `Leds` goes through `jobo_usb::decode_leds` against `*leds`. Returns `false` when the boundary takes no more this scan; the caller keeps the event for the next.
- `usb.rs`:
  - `Builder` with VID/PID from item 6, `supports_remote_wakeup` from the bytecode's host setting;
  - a keyboard HID interface (`HidSubclass::Boot`, `HidBootProtocol::Keyboard`, report descriptor from `jobo_usb::keyboard_descriptor(KeyboardFormat::of(capacity, Protocol::Report))`, `poll_ms: 1`);
  - a consumer HID interface (`jobo_usb::consumer_descriptor()`, no boot);
  - the CDC-ACM interface (from Task 4).
  - A `RequestHandler` sends `Protocol` and `Leds` (from `set_report` and the OUT endpoint).
  - A device `Handler` sends `Configured`, `Deconfigured`, `Suspended` and `Resumed`.
  - Reports come from the loop on a channel: they are encoded with `encode_keyboard` (format from the current protocol) and `encode_consumer`, then written.
  - `wake()` → `UsbDevice::remote_wakeup()`.
  - Channels: `Channel<CriticalSectionRawMutex, UsbEvent, 16>` in, `Channel<…, Report, 4>` out.

- [ ] **Step 1: Failing tests** in `crates/jobo-device/tests/link.rs`. Each runs the Nape bytecode, whose `CapsInd` is bound to `host.caps_lock`:
  - `leds_light_the_bound_indicator`: `deliver(Leds(0b10))`, then `step` calls the indicator with `(0, true)`;
  - `leds_before_configured_are_host_events`: the same, with no `Configured` first (Review Focus 2);
  - `a_repeated_led_byte_is_no_event`: `Leds(0b10)` twice, so the indicator is called once;
  - `no_report_while_suspended`: `Configured`, `Suspended`, a key pressed, then `step`, then `poll` gives `None`; after `Resumed`, `poll` gives the report (Review Focus 3);
  - `a_full_scan_hands_the_event_back`: once the boundary's held inputs are full, `deliver` returns `false`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement `link.rs`, then `usb.rs`. The loop never calls `poll` between `Suspended` and `Resumed` (Review Focus 3).
- [ ] **Step 4:** `cargo test --workspace`, `./build.sh`, clippy. Expected: PASS and clean.
- [ ] **Step 5: Commit** `feat: USB HID keyboard and consumer control, and the USB events in the caller order`.

### Task 7: Diagnostics, panics, `reset` and `bootloader`

**Files:**
- Create: `engine/src/diag.rs`, `engine/src/fault.rs`, `engine/src/stack.rs`.
- Modify: `engine/src/main.rs`, `engine/Cargo.toml` (`cortex-m-rt` feature `paint-stack`).

**Interfaces:**
- `diag.rs`: while the CDC port's DTR is set, every second write one line each:
  1. `jobo engine <version>`;
  2. `describe(&status)`;
  3. `stack: <high-water> of <size> bytes`;
  4. if `kb.fault()` is set, its text.
- `fault.rs`:
  - `#[panic_handler]` writes `PANIC_MARK = 0xA5` to `POWER.GPREGRET2` through `embassy_nrf::pac`, then `cortex_m::peripheral::SCB::sys_reset()`;
  - `fn take_mark() -> bool` reads and clears it at start;
  - `fn enter_bootloader() -> !` writes `0x57` to `GPREGRET`, then resets;
  - `fn reset() -> !`.
- `Action::Reset` → `reset()`; `Action::Bootloader` → `enter_bootloader()`. `Keyboard::step` gives them only once delivery allows (Rule 6.9).
- `stack.rs`: `high_water() -> usize`. It walks up from the stack's bottom past the `paint-stack` pattern, in one `unsafe` block (owner item 4b).
- The host-testable piece is the decision, in `jobo-device`: `pub fn start_status(marked: bool, opened: Result<(), Status>) -> Status`. A marked start is `Panicked`, whatever the bytecode (Review Focus 4).

- [ ] **Step 1: Failing test:** `a_marked_start_reports_the_panic_and_runs_nothing` in `crates/jobo-device/tests/status.rs`.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement `start_status`, then the engine modules.
- [ ] **Step 4:** `cargo test --workspace`, `./build.sh`, clippy. Expected: PASS and clean.
- [ ] **Step 5: Commit** `feat(engine): diagnostics over USB serial, the panic marker, reset and bootloader entry`.

### Task 8: CI, cargo-deny, docs and the bring-up procedure

**Files:**
- Modify:
  - `.github/workflows/ci.yml`: a job `engine` that installs the toolchain (with `llvm-tools`), runs `engine/build.sh`, clippy on `engine/`, `cargo deny --manifest-path engine/Cargo.toml check --config deny.toml`, then `jobo build` of `crates/jobo-cli/tests/programs/nape.jobo` with that engine, expecting exit 0;
  - `CLAUDE.md` (the engine workspace; `unsafe` allowed only in `engine/src/{flash,stack}.rs`);
  - `docs/implementation/engine.md` (building the engine, diagnostics, the panic marker). It ends with a table for users: every status line `describe` writes, what it means, and what to do. For "the last run panicked": unplug and replug; if it happens again, open an issue with the program and what was pressed.
- Create: `docs/implementation/bring-up.md`.

**The bring-up procedure (the document's steps):**
1. Read the bare XIAO's `INFO_UF2.TXT` (double-tap reset). Check the bootloader version and the SoftDevice. Check the layout against `engine.md`.
2. `engine/build.sh`, then `jobo build nape.jobo -o nape.uf2`, then copy it to the drive.
3. `screen /dev/tty.usbmodem*`. Expected: `running`.
4. Short `D0` to GND. Expected: `a` typed. Then Caps Lock on the host. Expected: the red LED lights.
5. `jobo build` a program that ends in `bootloader`, on a key. Expected: the drive reappears.
6. A program with nesting deeper than 128. Expected: `jobo build` refuses it. Then raise `depth`, rebuild the engine, run, and read the stack's high-water mark. Set `depth` to `floor((96 KiB − base) / per-level × 0.8)`.
7. Unplug and replug while a panic is marked (provoked by a debug build with a deliberate panic on a key). Expected: diagnostics show the panic once, then a normal start.

- [ ] **Step 1:** Write the CI job and run it on the branch. Expected: green.
- [ ] **Step 2:** Write the docs.
- [ ] **Step 3: Commit** `ci: build the engine and run jobo build with it; docs: building the engine and the bring-up procedure`.
