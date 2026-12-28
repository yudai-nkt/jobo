# Milestone 4 — Running Jobo on a Keyboard

Date: 2026-12-15
Status: approved (PR #93); updated 2026-12-15: the program's "image" is now called its **bytecode**, so that "image" means only a firmware image; updated 2026-12-17 (plan 6a): the prebuilt executable is called the **engine**, and a **firmware** is the engine plus one program's bytecode, written as a UF2 file

This document designs milestone 4: the device back end, and everything
a program accepted by the compiler needs to run on a real keyboard. It
builds on the [compiler design](2026-12-08-jobo-compiler-design.md)
(cited as "compiler design §n"), whose sections 4.4, 5.2 and 5.3 left
the device artifact open and announced the input boundary and delivery
components.

## 1. Intent and why

The owner assembles an MVP keyboard on **2026-12-28** and wants to use
it with firmware built by Jobo. Until now Jobo ran only on a
development machine: the IR interpreter drives the runtime from
scenarios. Milestone 4 makes the same program run on the device, with
the same meaning.

Two wishes of the owner shape the design beyond "it runs":

- **Users of Jobo do not need a Rust toolchain.** Installing the `jobo`
  executable is enough to build firmware.
- **One implementation of the semantics** (compiler design §2,
  anti-goals): what the conformance suite checks on the development
  machine is the code that runs on the device.

Success on 2026-12-28: a keymap for the owner's device, written in
Jobo, built with `jobo build`, flashed by copying a UF2 file, types on
the assembled device.

**The device** is Nape, a trackball device on a XIAO nRF52840 (its
current ZMK configuration is public). What Jobo uses of it:
- six direct-pin keys, active low: three on the front at `D10`, `D9`,
  `D8`, three on the back at `D1`, `D2`, `D3`;
- the XIAO's on-board RGB LED, usable as indicators;
- no encoder. The trackball (`D0`, `D4`, `D5`, `D6`) is not declared
  and stays unused; so do Bluetooth and the battery.

Its ZMK keymap outputs mouse buttons, which are pointer output and not
in the specification. **Decided with the owner:** the MVP keymap uses
key intents and consumer controls only (shortcuts, media keys), with
layers, tap-hold and a two-key combo as needed; mouse buttons come
after the MVP, with pointer output.

## 2. Goals, non-goals, anti-goals

### Goals

- `jobo build <file>` produces a UF2 file for the program, without a
  Rust toolchain on the user's machine.
- Every program the compiler accepts for the target board runs on it,
  with layers, tap-hold, deferring and everything else the compiler
  implements (Rule 7.26 allows no partial meaning).
- The input boundary (Rules 4.12–4.16) and delivery (Rules 4.20–4.23)
  are built as `no_std` components shared by host and device (compiler
  design §5.3).
- Memory is bounded at compile time (Rule 7.27), and storage is sized
  from those bounds, on the host as on the device.
- The open specification questions that block the above are settled in
  the specification (§6).

### Non-goals (for milestone 4)

- Matrices, round-robin matrices, split keyboards and links (Rules 4.6,
  4.7, 4.10, 4.19), idle scanning and deep sleep (Rules 4.17, 4.18), boot
  keys (Rule 6.11), BLE, RP2040. The device back end rejects programs
  that use them (Rule 7.26) and the documentation says so; `jobo check`
  keeps accepting them for `Virtual`.
- The build report (Rule 7.24), which Rule 7.26 lets an implementation
  leave out. The bounds it would show are still computed where the
  firmware needs them (*L*, the backlog capacity).
- Milestone 3's warnings (plans 3a, 3b), with one exception: the burst
  of Rule 7.23 is computed, because it sizes the output backlog (Rule
  7.26 says the definition applies even when the warning is left out).
- **After the MVP (owner's decision):** kani (#91), and full
  conformance coverage of the input boundary's and delivery's vectors.
  Both components get unit tests in this milestone.
- Packaging releases with the prebuilt engine inside the `jobo`
  executable. In this milestone `jobo build` finds the prebuilt engine
  in the repository's build output (§5.6).

### Anti-goals

- **A second implementation of behavior execution** (generated Rust next
  to the host interpreter). It would let host and device drift.
- **A path on the host that the device does not take.** The host runs
  the same encoded bytecode through the same interpreter (§5.2); no host
  shortcut executes `jobo_ir::Program` directly.
- **Allocation on the device**, or memory whose size is found at run
  time.
- **Firmware that runs a program it was not built for.** The bytecode
  carries what it was built for and the firmware checks it (§5.5).

## 3. Constraints

- Target: Seeed XIAO nRF52840, and XIAO nRF52840 Sense with the same
  image and board declaration. The Sense's IMU and microphone sit on
  internal pins; a program that does not declare them leaves them
  unused (`order.md`).
- Bootloader as shipped: Seeed's UF2 bootloader, derived from
  Adafruit's nRF52 bootloader, with the SoftDevice S140 in flash. The
  application starts after the SoftDevice; the SoftDevice is kept,
  never overwritten, or the bootloader stops working. The exact
  addresses are read from the board's `INFO_UF2.TXT` and checked at
  bring-up (§8).
- Foundation: Embassy (compiler design §4.1); `embassy-nrf`,
  `embassy-usb`. MIT or Apache-2.0, readable under the clean room.
- Compiler crates stay buildable for `wasm32-unknown-unknown` and
  follow CLAUDE.md's size rules; `jobo-interp` and the new components
  are `no_std` without an allocator, like `jobo-runtime`.
- Schedule: 13 calendar days including today (§9).

## 4. Approaches and decisions

### 4.1 How a program executes on the device

| Considered | Trade-off | Decision |
|---|---|---|
| **An interpreter on the device, the program as data** | One interpreter for host and device; the conformance suite checks the device's code. Slower and larger than native code, which a keyboard's event rate does not notice on a 64 MHz MCU. | **Chosen by the owner** |
| Rust generated from the IR | Fast and small, types map to Rust types; but a second implementation of behavior execution, a per-case `rustc` run to check it, and a Rust toolchain on every user's machine. | Rejected: anti-goal, and the owner's wish |

### 4.2 How the firmware is built

| Considered | Trade-off | Decision |
|---|---|---|
| **Prebuilt firmware per MCU and bootloader, plus the program's bytecode** (the prebuilt part is now called the engine) | `jobo build` needs no Rust toolchain; the firmware reads pin assignments and storage sizes from the bytecode at start-up. Needs a binary format for it and a reserved flash region. | **Chosen by the owner** |
| Build the firmware with `cargo` per program, the IR as Rust constants | Simplest; pin setup as plain Rust. Needs Rust on every user's machine. | Rejected: the owner's wish |

### 4.3 Responsibilities (decided with the owner)

```
device:
  pins ─▶ input boundary ─▶ ┌ runtime ⇄ interp ┐ ─▶ delivery ─▶ USB HID
  USB  ─▶ (Rules 4.12–4.16) │ (ch. 3–5) (bytecode) │    (Rules 4.20–4.23)
                            └──────────────────-┘ ─▶ indicator pins
host scenarios (`jobo run`, `jobo test`, conformance):
  scenario lines ─────────▶ ┌ runtime ⇄ interp ┐ ─▶ committed outputs,
                            └──────────────────-┘    compared or printed
```

The boxed part is the same code on host and device and on the same
path in both. The input boundary and delivery are `no_std` code shared
with the host too, but host scenarios start and end at the layer
boundary (§5.8), so on the host they run under unit tests (and, after
the MVP, the ch. 4 cases that wait for them). Indicator changes go to
the pins without delivery (Rule 4.25). On the device, the firmware
crate (Embassy) does pin scanning, USB and waiting for time; on the
host, a scenario crate (std) reads lines and compares outputs.

- **runtime** is unchanged in role: the order of reactions, claims,
  deferring, semantic time; it knows no IR. The `Behaviors` trait stays
  the boundary. Kept a separate crate so it is tested with doubles and
  stays the target of later model checking.
- **interp** keeps its role (the behavior side) and becomes `no_std`
  without an allocator: values of fixed size, frames in storage the
  caller gives, the program read from encoded **bytecode**.
- **The scenario driver and the test-block runner** leave `jobo-interp`
  for a host-only crate (std).
- On the device, Embassy's `async` drives the outside: sleeping until
  the next scan, timer or USB event. The order of reactions inside is
  the runtime's, in the synchronous model of ch. 5 (Rule 5.1): a
  reaction is an instant that no other input interrupts. Activations are
  not Embassy tasks (compiler design §4.2).

The names follow the usual vocabulary of language implementations:
lowering, IR, bytecode, interp is a bytecode interpreter,
runtime is a runtime system. Separating the runtime (event order) from
the code that runs reactions is usual for synchronous languages (Céu).

### 4.4 Other decisions with the owner

- **MCU pin names** of `nRF52840` are `P0_13`, `P1_06`: port, an
  underscore, the pin as two digits, as Embassy names them. Rule 10.10
  leaves MCU descriptions to the implementation, so this is no change
  to the specification; `Virtual` keeps `P0`–`P29`.
- **Board facts (#37):** only a `bootloader` setting now (§6.4).
- **Boot protocol (Rule 4.22):** a new input event, seen only by
  delivery (§6.3).
- **`become` cycles (#59) and deferred storage (#61):** a static check
  and a bound that follows from it (§6.1, §6.2).
- **Reset on the device (#83):** a hardware reset of the MCU (§6.5).
- **Order of cuts if late:** encoders and indicators on the device come
  last and go first; kani and the boundary's conformance coverage are
  after the MVP.

## 5. Design

### 5.1 Values of fixed size

Every Jobo type has finitely many values (Rule 7.2), so every type has a
size known at compile time. The lowering gives each type a **layout**;
the interpreter stores values in fixed-size slots according to it.

*Claude's call, on the representation:*
- Scalars (`Bool`, `Int` as `i32`, `Duration` as `u64` µs, host keys,
  modifiers, consumer controls, LEDs, input sources, keys, enumeration
  variants without payload) are fixed-width words.
- Sets are **bit sets** over their element type, which is enumerable
  (Rule 7.11): a set of modifiers is 8 bits, a set of keys one bit per
  key.
- Records and variants with payloads are laid out inline: a variant is
  its tag followed by the largest payload of its type.
- `Option<T>` is a tag and `T`.
- Behavior and function values are the index of the declaration and
  their arguments, laid out inline. Rule 7.10 makes their structure
  known at compile time, so the largest one is known.
- `Value` in `jobo-ir` stays as the compiler's representation, for
  compile-time evaluation and the lowering; the interpreter's
  representation is separate and lives in the interpreter or the bytecode
  reader.

The IR gains the type information the layouts need: each local slot,
parameter, state variable, expression result, and the payloads of
constructors carry a layout index. Exactly which IR nodes carry it is
the builder's.

### 5.2 The bytecode

`jobo_ir::Program` stays the compiler's in-memory form. A new
**encoder** (std, in the compiler's crates) turns a program into
bytecode: a byte sequence. A new **reader** (`no_std`, no allocator) gives
the interpreter read-only access to it without copying.

The bytecode holds:
- a header: format version, a checksum, the MCU and bootloader it was
  built for, and the storage sizes of §5.3;
- the hardware summary: each key's pin and active level, debounce
  settings, encoders' pins, resolution and reversal, indicators' pins
  and lit level, the host connection's options, and *L*;
- types' layouts, functions, behaviors (blocks, statements,
  expressions), the keymap, the indicator bindings, initial state.

On the host, `jobo run`, `jobo test` and the conformance runner encode
the program and run the bytecode, so every passing case also checks the
encoder and the reader. *Claude's call:* the format is the
implementation's own, little-endian, with indices instead of pointers;
no serialization library is used, to keep the compiler crates small.

### 5.3 Memory bounds (Rule 7.27)

The compiler computes, and writes into the bytecode header, the size of
each piece of storage the runtime, interpreter, input boundary and
delivery need:
- activations: one per input source plus residents (Rule 5.14); each
  activation's frame sized by its behaviors' largest locals;
- claims per activation (Rules 3.13, 5.17);
- scoped writes (Rule 6.7), shared state (Rule 3.6);
- deferred events: *N* plus the longest chain of `become tap` within
  one reaction (§6.2);
- the output backlog: the largest burst of report changes (Rules 4.23,
  7.23), defined as the report changes one timestamp can commit (§6.6);
- items waiting to enter a report (Rule 4.22): bounded by the program's
  output items;
- input events waiting in the input boundary: bounded by the keys and
  encoders, since each source has at most one change in flight per
  debounce interval (Claude's call; Rule 7.27 leaves it to the
  implementation).

Every component takes its storage as slices, as `jobo-runtime` does
today. On the host the scenario driver allocates the slices from these
sizes; it no longer sizes generously (compiler design §5.2), so the
host exercises the bounds.

The prebuilt engine reserves its storage in RAM, as one pool per kind
of slot and one pool of words (the owner's choice in plan 6a,
2026-12-17: no `unsafe`, and counts mean the same on the development
machine and the MCU). `jobo build` compares the program's needs with
each pool and rejects a program that does not fit, naming the pool, how
much it needs and how much there is; the engine checks again at
start-up. This replaces "found when the
firmware is linked" in `order.md` and Rule 7.27's Consequences, which
say "normally"; `order.md` is updated, and the specification needs no
change.

### 5.4 Input boundary and delivery

Two new `no_std` crates, as compiler design §5.1 planned
(`jobo-boundary`, `jobo-delivery`; names are the builder's).

**Input boundary** (Rules 4.12–4.16): takes raw switch readings with
their scan times; debounces per key (eager or deferred, Rule 4.11),
giving each change the timestamp of its first contact (Rule 4.12);
decodes encoder phases (Rule 4.15); holds events until nothing earlier
can still arrive and releases them in timestamp order by *L* (Rule
4.13), re-stamping late ones; ignores keys held at the start of a run
until seen open (Rule 4.16). It hands the runtime batches of one
timestamp; the runtime orders a batch (Rule 4.14). It also tells the
firmware the next time it must be woken (the next release of a held
event).

**Delivery** (Rules 4.20–4.23): takes committed report changes and
`bootloader`/`reset` output events; knows connection, suspension and
the protocol the host chose (§6.3); applies the capacity (Rule 4.22),
the backlog and its overflow (Rule 4.23), the minimum interval, the
re-send on connect and resume (Rule 4.21), and remote wakeup; tells the
firmware when a `bootloader` or `reset` may take effect (Rule 6.9: once
every earlier output has been delivered).

Indicator changes bypass delivery (Rule 4.25: not ordered against
delivered reports) and go straight to the pins.

*Note (2026-12-16, plan 4):* the input boundary is `jobo-boundary`. Its
caller drives it once per scan: the host events that arrived, the
scan's key readings and encoder phases, then `release`, which hands the
runtime every batch at or before the *horizon* and returns it; the
caller then advances the runtime's timers to just past the horizon. The
horizon is the scan time, held back to just before the first change
still waiting in deferred debounce, and to *L* before the scan time
when events come over a link. Since the firmware scans every scan
period, the boundary computes no wake-up time; idle scanning (Rule
4.17) would need one. The settings come from the bytecode's Hardware
section, and the holding storage is sized by `held_capacity`.

*Note (2026-12-17, plan 5b):* delivery is `jobo-delivery`.
- **The caller's order.** At each timestamp, the caller gives it:
  1. the host's protocol events;
  2. then `suspend` or `resume`, which also reach the runtime as host
     events;
  3. then every output the runtime commits;
  4. then `settle`, the end of the timestamp.

  It asks for the next report with `poll` whenever the host can take
  one, and asks `wake` and `action` whether to wake the host and
  whether a `bootloader` or `reset` may take effect.
- **Restarts.** Connecting, resuming, a protocol change and an overflow
  deliver the current reports at `settle`. Suspension discards what is
  queued.
- **The backlog** holds whole reports, `backlog_len(burst)` slots of
  56 bytes. Nape's burst takes about 20 KB.
- **The settings.** The capacity and remote wakeup come from the
  Hardware section. The minimum interval comes from the prebuilt
  firmware's USB code (0), since a program cannot declare one (#108).

### 5.5 The engine

A firmware is the engine plus one program's bytecode. The engine is
the prebuilt part, the same for every program.


A crate built with Embassy for `thumbv7em-none-eabihf`, one image per
pair of MCU and bootloader (now one: `nRF52840` and `adafruit_nrf52`).
*Claude's call:* it lives in its own Cargo workspace under `engine/`,
outside the main workspace, so that `cargo test` on the compiler does
not build Embassy; `cargo-deny` and CI cover it too.

At start-up it:
1. finds the bytecode in its flash region, checks the format version, the
   checksum and that the bytecode was built for this MCU and bootloader;
   on a mismatch, or when a pool is too small, it does not start a run.
   It still enumerates on USB, sends no keys, and its diagnostics say
   why (plan 6b, owner's decision of 2026-12-18). It does not blink an
   LED: the engine is per MCU and bootloader, not per board, so it
   cannot know which pin is one;
2. configures the pins the bytecode names (`embassy-nrf` can take a pin by
   number at run time). *Claude's call:* a direct-pin key that is
   active low gets the internal pull-up, active high the pull-down,
   since Jobo has no pull setting and the common wiring (a switch to
   ground) needs it;
3. carves the arena into the slices of §5.3;
4. starts USB HID (keyboard with boot protocol support, and consumer
   control on an interface of its own, without one: the boot protocol
   limits host keys only, Rule 4.22, decided in the retrospective of
   2026-12-17) and the run.

Its loop: scan the direct-pin keys and encoder phases every scan period
(*Claude's call:* 1 ms, the `scan_period` of the `nRF52840`
description), feed the input boundary, feed the runtime with what the
boundary releases and with timers due, hand outputs to delivery and
indicators, and wait with Embassy for the next scan, timer, or USB
event. Host events (LED reports, suspend, resume, protocol) come from
USB and enter the input boundary with their arrival time (Rule 4.12).

On `reset`, once delivery allows, the firmware resets the MCU (§6.5).
On `bootloader`, it enters the UF2 bootloader the way that bootloader
expects (a magic value in a retained register, then a reset; checked at
bring-up).

*Diagnostics (plan 6b, owner's decisions of 2026-12-18):* the owner
has no debug probe, so the engine reports over USB, in every build:
- a CDC-ACM serial interface beside the HID interfaces, which writes
  the engine's status as a line of text every second while the host
  holds the port open. It may be dropped if flash or RAM run short;
- a runtime panic (#114) writes a marker to `GPREGRET2`, which
  survives a reset but not a power cycle, and resets. The next start
  clears the marker, reports that the last run panicked, and runs
  nothing until the keyboard is unplugged, so a panic cannot loop.

The engine's own `unsafe` is two blocks: reading the bytecode region
of flash as a slice, and reading the painted stack for its high-water
mark. The crates it links keep none.

*Stack:* the interpreter nests on the native stack, so the engine
states how many nesting levels its stack holds, and `jobo build`
checks the program against it like a pool (`engine.md`).

*Low-frequency clock:* the internal RC oscillator, calibrated, which
works on every board; USB already requires the 32 MHz crystal. No
board setting is needed for clocks (§6.4).

### 5.6 `jobo build`

`jobo build <file> [-o out.uf2]`:
1. checks the program (as `jobo check`) and lowers it;
2. rejects features the device back end leaves out (§2), and boards
   whose MCU and bootloader pair has no prebuilt engine;
3. computes the bounds and checks them against the engine's pools;
4. encodes the bytecode;
5. writes a UF2 file with the prebuilt engine's blocks and the
   bytecode's blocks at the bytecode region's address, with the nRF52840
   family ID, so a UF2 bootloader of another chip family refuses it.

*Claude's call:* the prebuilt engine carries a small descriptor the
CLI reads (MCU, bootloader, bytecode region, pool capacities), so the CLI does
not hard-code addresses. In this milestone the CLI finds the prebuilt
engine under `engine/target/…` or by an `--engine` option; shipping
it inside release builds of `jobo` comes later (§2).

### 5.7 Which commands accept what (Claude's call)

- `jobo check`, `jobo run` and `jobo test` give the language's verdict
  and run any accepted program, whatever its board: the interpreter does
  not depend on the MCU, since scanning is not simulated. The owner's
  real XIAO program and its test blocks run on the host before flashing.
- `jobo build` additionally rejects what the device back end cannot do
  (§2: matrices, halves, power settings, boot keys) and boards without
  a prebuilt engine, as it rejects a program too large for the engine's pools.
  These are limits of one back end, reported by the command that uses
  it, and they keep Rule 7.27's "no verdict depends on the board" true
  for `jobo check`. The documentation lists them, as Rule 7.26 asks.

### 5.8 What the host scenarios exercise (Claude's call)

Scenario lines and the specification's vectors stand at the layer
boundary: their events are already debounced, timestamped and in
order. The scenario driver therefore keeps feeding the runtime
directly, and compares committed outputs, as today; the 261 passing
cases are unchanged by the input boundary and delivery. The anti-goal
of §2 is about executing the program: the host and the device run the
same bytecode through the same interpreter. The two new components are
tested by unit tests now, and by the ch. 4 cases marked `waits_for`
after the MVP, with an input form that carries arrival times and
connection state (designed then).

### 5.9 USB identity (Claude's call)

For the MVP the firmware uses a pid.codes test VID/PID (0x1209, a
test PID), the manufacturer string "Jobo" and the product string
"Jobo keyboard". Test PIDs are for development only, so an issue is
opened to request a pid.codes PID for Jobo before anyone else uses the
firmware. Since hosts cache descriptors by VID/PID, bring-up (§8)
tests the boot-protocol descriptor on a host that has not seen the
device before, or clears its cache.

### 5.10 The board declaration

The `nRF52840` MCU description is added to `intrinsic.mcu`: its pins
`P0_00`–`P0_31` and `P1_00`–`P1_15`, the pins it reserves, and its scan
period. The pin-name parser accepts the port form for this MCU.

A board declaration for the XIAO nRF52840 ships with Jobo: printed
names `D0`–`D10` mapped to MCU pins, the on-board RGB LED as on-board
parts (usable as indicators, with Rule 4.3's warning), pins the board
uses itself (QSPI flash, battery charging) reserved, and
`bootloader: adafruit_nrf52`. *Claude's call:* it goes in a module of
the standard library's package under a `boards` namespace; whether
boards belong in the standard library is #29's question, and moving
the module later changes only an import.

## 6. Changes to the specification

Each goes in its own commit before the code that uses it (repository
practice), with test vectors.

### 6.1 `become` without a wait (#59)

Rule 5.17 gains: no cycle of `become` and `become tap` passes through
no `await`. The check builds a graph from each behavior to the
behaviors it can become without first waiting; a target that is a
behavior value is resolved through the structure Rule 7.10 makes known
at compile time (keymap entries, arguments); where it cannot be
resolved, every behavior that value could be is a target. A cycle is an
**error**, with a row in Rule 7.20's table. Rule 7.27 cites it.

### 6.2 Storage for deferred events (#61)

With §6.1, the number of `become tap` hand-overs within one reaction
has a bound *C* known at compile time (the longest chain without an
`await`). The deferred-event storage is *N* + *C* (Rule 5.13's *N*).
Rule 5.13 and Rule 7.27 state it; Rule 5.7 is unchanged.

*Updated 2026-12-16 (plan 3):* *N* + *C* counts one chain of hand-overs.
Deferred events replayed through several chains in one step can need
more: a chain starts at each of the *S* activations, or at a press, of
which a step has at most *N* + 1. The storage is *N* + 1 + *C* · (*S* +
*N* + 1); `jobo-runtime`'s `defer.rs` gives the argument. Rule 7.27's
wording ("bounded by the deferral capacity and by the `become tap`
hand-overs one reaction can make") covers it unchanged.

### 6.3 The host choosing a protocol (Rule 4.22)

A new input event, written `protocol(boot)` and `protocol(report)` in
vectors (spelling settled in the specification commit, in the style of
the existing host events). It is processed by delivery only: no
behavior sees it, and no program reads it (host state, Rule 4.24, is
unchanged), because the protocol changes no program's meaning. A run
starts in report protocol; USB's bus reset returns to it. Alternatives
rejected with the owner: a run-wide setting (cannot express a host
switching mid-run), an argument of a connection event (`SET_PROTOCOL`
arrives independently of connection), always six keys (drops Rule
4.22's unlimited default).

### 6.4 Board facts (#37)

A board gains the setting `bootloader:`, whose values are a closed
vocabulary the implementation provides as declarations of a module of
`intrinsic` (as Rule 10.10 does for MCUs; Rule 10.2 allows it), now one
value, `adafruit_nrf52` (UF2, SoftDevice S140 kept, the application
after it). A board for which code is generated names one; Rule 11.20's
table gains the row. Clock, external flash and power get no words: the
firmware works without them (§5.5), and a word is added when a board
needs one. #37 stays open for those.

### 6.5 A new run after reset (#83)

Reading the rules again while writing this design: Rule 4.24 already
says host state is false "at the start of a run", and Rule 4.25 that
every indicator "counts as off" before a run's first output. Rule 6.9
already makes `reset` start a new run. So the specification already
answers #83's questions as the owner chose; no rule changes. A
*Consequences* sentence in Rule 6.9 notes that the host sends its LED
state again after the keyboard reconnects, which arrives as host
events. The device implements `reset` as a hardware reset of the MCU
(§5.5), as other keyboard firmware does. #83 is closed with this
explanation.

### 6.6 The burst that sizes the output backlog (Rules 4.23, 7.23)

Rule 4.23's Consequences promise that a program accepted without a
`sustained_overproduction` finding never fills the backlog. Rule 7.23
analyzes only timer-paced loops, so input can still outrun the delivery
rate *R*: no finite queue survives input that produces faster than *R*
for long enough. Human typing alone stays far below *R* (about 35 report
changes per second for a fast typist against about 1000 for USB), but
behaviors multiply output (a macro typing 50 characters per press), and
a minimum interval (Rule 4.20) lowers *R*.

**Decided with the owner:**
- Rule 7.23 defines a **burst** as the report changes the program can
  commit at one timestamp: every input event of one scan, the replay of
  deferred events, the timers of that timestamp, `become` chains (bounded
  by §6.1) and bounded loops. The compiler computes its largest value,
  which sizes the backlog.
- Rule 4.23's Consequences say what is true: one timestamp's burst never
  fills the backlog; input that keeps producing faster than *R* can, and
  then Rule 4.23's resynchronization applies (no key is left stuck).

Rejected: analyzing the input rate from the number of keys and their
debounce to keep the old promise. Sustained input faster than *R* fills
any finite queue, so the promise cannot be kept, and the analysis would
cost days.

*Revised when plan 5a was planned and executed (2026-12-16/17):*
- **The burst needed a step that ends.** A loop that goes round with a
  total timeout of zero never ends its step, so it is now an error (Rule
  5.17, #101; TV 7.65).
- **Catch-up counts once per loop.** Timers that catch up (Rule 5.8) can
  repeat a timer-paced loop any number of times at one timestamp. The
  burst counts the first iteration only, and beyond that Rule 4.23's
  resynchronization applies (#104).
- **The bound.** The compiler bounds the burst by the reactions of one
  timestamp times the changes of one reaction. That grows with the
  square of the keys. For programs whose reactions to other keys do not
  repeat (plain keys, tap-hold, combos, layers, timer-paced repeats), it
  also has a bound linear in the keys, and writes the smaller one:
  `docs/implementation/bytecode-format.md` gives both.
- **Measured.** Six keys with two tap-holds give 348 report changes,
  against 972 for the quadratic bound. With 36 keys the linear bound is
  888.
- **Later.** A per-scan budget for key changes would make every
  program's bound linear (#105). The owner left it for after the MVP.

## 7. Testing

- Unit tests next to the code for the reader and encoder (round trip of
  every IR construct), layouts, the bounds, the input boundary
  (debounce modes, encoder decoding, *L* and re-stamping, Rule 4.16)
  and delivery (capacity, backlog overflow, connect, suspend, protocol).
- The conformance suite, now running encoded bytecode with storage sized
  from the bounds, keeps its 261 passing cases. Cases that wait for the
  boundary or delivery stay skipped until after the MVP (owner's
  decision), except those the unit tests make cheap to enable.
- CI builds `jobo-interp`, the bytecode reader and the two new crates for
  `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`, and builds the
  engine workspace.
- On the device: the step-1 timeline of `order.md` by hand, and the
  checklist of §8.

## 8. Bring-up

On the bare XIAO, before assembly (then on Nape, with a keymap for its
six keys):
- read `INFO_UF2.TXT`; confirm the application address, the family ID
  and how to enter the bootloader;
- flash a UF2 built by `jobo build` from a program with one key on a
  jumper wire and the on-board LED as a Caps Lock indicator;
- check typing, Caps Lock from the host on Windows, Linux and macOS
  (whether macOS sends LED state after reconnecting is unknown),
  `reset` and `bootloader` keys, a boot-protocol host if one is at hand
  (a BIOS);
- the same image on the Sense.

## 9. Order of work and schedule

Today is 2026-12-15; the keyboard is assembled on 2026-12-28.

| # | Work | Days |
|---|---|---|
| 1 | Specification: §6.1–6.6 | 1 |
| 2 | Typed IR, layouts, fixed-size values, bytecode encoder and reader, `no_std` interpreter; scenario driver moved out | 3 |
| 3 | Memory bounds (§5.3), including the `become` check and the burst | 1 |
| 4 | Input boundary | 1 |
| 5 | Delivery | 1–2 |
| 6 | MCU description, board declaration, firmware, `jobo build`, UF2 | 2–3 |
| 7 | Bring-up on the bare board | 1 |

About 10–12 days of 13. If behind, cut in this order: encoders on the
device, then indicators on the device (the interpreter still supports
both on the host); then the boot-protocol path of delivery (Rule 4.22's
six-key limit applied always is *not* an acceptable cut: Rule 7.26).

## 10. Left to the builder

- Which IR nodes carry layouts; the exact layout algorithm.
- The bytecode's byte format, within §5.2.
- Crate names and the split of the bytecode reader (own crate or inside
  `jobo-interp`).
- The input boundary's and delivery's Rust shapes and how the firmware
  waits for the next event.
- Where in flash the bytecode region sits, and the arena's size, within
  the bootloader's layout.
- The order of pull requests within §9.

## 11. Issues

- Settled here: #59, #61, #83 (closed by §6.5), #37 in part.
- After the MVP: #91 (kani), the boundary's and delivery's conformance
  coverage.
- #92 (miri) if `unsafe` appears outside the engine crate; the
  engine's pin-by-number setup is `unsafe` in `embassy-nrf` and is
  kept in the engine crate.
