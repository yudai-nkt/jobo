# Matrix scanning

Date: 2026-12-31
Status: draft; D1–D4 decided by the owner (2026-12-31, §8); plans M1 and M2 follow approval

This document designs matrix scanning: the engine reads keys wired in a
diode matrix (Rule 4.6), not only keys on direct pins. It extends the
[milestone 4 device design](2026-12-15-milestone-4-device-design.md)
(cited as "M4 §n") and is written to fit the [RP2040
design](https://github.com/yudai-nkt/jobo/pull/150) (draft PR #150,
cited as "RP §n"), whose plans R1–R4 it interleaves with (§10).

Terms are those of `engine.md`: the **engine** is the prebuilt
executable for one pair of MCU and bootloader; a **firmware** is the
engine plus one program's bytecode, written as one UF2 file by `jobo
build`.

## 1. Intent and why

The owner's next keyboard is a unibody wired keyboard PCB with the
RP2040 mounted directly, about 40 keys, almost certainly wired as a
diode matrix: 40 direct-pin keys need 40 GPIOs, and the RP2040 has 30.
Jobo checks matrices today (sema implements Rule 4.6, TVs 4.8, 4.9,
4.17), but nothing runs them:
- the bytecode's Hardware section writes a matrix key as kind 1,
  "other", with no pins (`bytecode-format.md`, section 12);
- `jobo build` refuses a program with a matrix (`device_cannot`, M4
  §2);
- the engine refuses such bytecode at start-up with "a key of the
  program is on no direct pin".

So the keyboard needs both the RP2040 engine (PR #150) and this.

## 2. Goals, non-goals, anti-goals

### Goals

- `jobo build` accepts a program whose keys are on plain diode
  matrices (diodes `RowToCol` or `ColToRow`), mixed with direct-pin
  keys and encoders, and the engine scans them, with the meaning the
  specification gives (Rule 7.26).
- Everything that can be decided without the hardware lives in
  `crates/embedded/` and is tested on the host, against a simulated
  matrix with diodes (CLAUDE.md): the order of selections, which pin
  answers for which key, and what a reading means. The engine only
  drives and reads pins and waits a few microseconds.
- One scan model for every MCU. Per MCU only the pin driver and two
  timing constants differ.
- Wiring mistakes that no static check can catch (a diode facing the
  other way, a missing diode, a crossing wired to no key) show up in the
  diagnostics instead of as a dead or stuck key (D3).

### Non-goals

- Round-robin matrices (Rule 4.7). Sema leaves them out entirely today
  (`features.rs`, `Feature::RoundRobin`), and their electrical
  assumptions are an open question of ch. 4. The scan model below
  covers them without change (§5.1), so they are an addition later, not
  a redesign.
- Duplex matrices on the device, unless the owner decides otherwise
  (D1; §5.6 explains why).
- Idle scanning and waking by interrupt (Rule 4.17), as in M4 §2. §5.4
  notes how the model allows it later.
- Shift registers and I/O expanders (ch. 4's open questions).
- A `jobo` command that prints a matrix's state. The diagnostics
  (D3) cover bring-up.

### Anti-goals

- **Scan positions in the language.** Rows and columns stay out of
  keymaps (ch. 4, Overview). The bytecode may carry pins; the language
  keeps names.
- **Two outputs driving against each other.** Whatever the wiring, the
  engine never drives two pins at once (§5.2). A matrix without diodes,
  or with diodes facing the other way, gives wrong readings, never a
  short between two outputs.
- **A matrix-specific path through the input boundary.** A matrix key
  is debounced, timestamped and ordered exactly like a direct-pin key:
  the boundary sees one reading per key per scan, as now.

## 3. What the specification already fixes

Nothing in this design changes a rule. What it relies on:

- **Rule 4.6.** A matrix declares rows, columns and diode direction;
  a key is one row pin and one column pin; a pin is a row or a column of
  one matrix. Every switch has a diode in series, facing as declared;
  "a matrix without diodes is outside the contract".
- **Rule 4.3.** A matrix is one use of each of its pins; its pins
  exist, are not reserved, and are used by nothing else. Sema checks
  this (`use_pin`), including a pin that is both a row and a column.
- **Rule 4.4.** No two keys share a crossing (sema's `cross`).
- **Rule 4.12.** A timestamp is within *P* of the first contact; *P*
  is at least the scan period of the scan method plus clock error.
  Rule 4.14: changes seen in one scan share a timestamp, releases first.
- **Rule 4.16.** A key closed at the start of a run is silent until
  seen open. A key that reads closed forever (a stuck line) therefore
  never types.
- **Ch. 10's MCU descriptions** give one scan period per MCU, for
  every scan method (`mcu.rs`: 1 ms on the nRF52840; RP §5.2: 1 ms on
  the RP2040).

The language does not say which side of a matrix is driven, at which
level, or how long a line settles: those are the implementation's.

## 4. Electrical first principles

The design follows from how a diode matrix conducts; this section is
the argument, from the circuit alone.

**A key conducts one way.** A switch in series with a diode from
anode *A* to cathode *K* conducts, when closed, only from *A* to *K*.
`ColToRow` puts the anode on the column and the cathode on the row;
`RowToCol` the reverse. So for every key there is a **drive pin** (the
cathode's line) and a **read pin** (the anode's line): pull the read
pin up weakly, drive the drive pin low, and the read pin reads low
exactly when the switch is closed.

**One line driven at a time.** If every matrix line idles as an input
with its pull-up, and one line at a time (a **selection**) is driven
low, then a read pin is pulled low only by a path of forward-biased
diodes from it to the driven line. Through other keys such a path
alternates sides: read pin → (key) → a line of the drive side → (key)
→ a line of the read side → … → the driven line. In a plain matrix it
cannot leave the read pin's first hop: from a drive-side line, the only
diodes lead *into* it (they all have their cathode there), so no second
hop exists. **A plain matrix with diodes is therefore free of ghosting
for every combination of pressed keys**, which is what Rule 4.6
assumes.

**Line capacitance.** When a selection ends, a read line that a closed
key held low returns high only through its pull-up: a rise time of a
few *R*·*C*. With the line, pin and diode capacitance at tens of pF:
- the nRF52840's pull-up of about 13 kΩ (11–16 kΩ in its product
  specification) gives under a microsecond;
- the RP2040's of about 50–80 kΩ (to be confirmed against its
  datasheet's GPIO electrical characteristics in plan M2) gives a few
  microseconds.

If the next selection is read before the line is back, the key of the
previous selection reads closed on the next one as well: a phantom key
in the next row, which is ghosting by timing, not by wiring. The falling
edge at the start of a selection is driven by an output through a
forward-biased diode and is fast, but the read must still wait for the
pin's input path to see it.

**Thresholds.** Inputs read low below *V*<sub>IL</sub> (0.3 · VDD ≈
1.0 V on the nRF52840; the RP2040's value is to be confirmed in plan
M2) and high above *V*<sub>IH</sub>; between the two the reading is
undefined. This matters for §5.6.

## 5. Design

### 5.1 The bytecode: a key is a pair of pins

The Hardware section's per-key wiring keeps its three words. Kind 1
changes meaning (D2):

| kind | words | meaning |
|---|---|---|
| 0 | `0, pin, level` | a direct-pin key, as now |
| 1 | `1, drive pin, read pin` | a key read by driving `drive pin` low and reading `read pin` with its pull-up; the two pins differ |

The compiler resolves rows, columns and diode direction into the pair:
a `ColToRow` key is (row pin, column pin), a `RowToCol` key (column
pin, row pin), and a duplex key the same by its own direction. The
engine therefore never learns what a row or a column is, nor which way
the diodes face: everything it needs is the pairs. Round-robin keys
(Rule 4.7) are already pairs of exactly this form (`drive:` and
`read:`), so they need no new kind when they come; their interrupt pin
would be a new entry in the section then.

The matrix's lines are derived: every pin that is a drive or a read
pin of some kind-1 key. A declared row or column with no key on it is
not set up; it stays in the MCU's reset state, unused.

`KeyWiring::Other` goes away; `KeyWiring::Pair { drive, read }`
replaces it. The reader gives `None` for a kind-1 entry whose pins are
equal. Since the section keeps three words per key, its length and the
offsets of everything after it are unchanged.

**Version.** `bytecode-format.md` keeps the version at 0 until Jobo's
first release, and an engine and a bytecode must come from the same
build of Jobo, so the change takes no new version. After the first
release the same change would take one (an existing encoding means
something else). `bytecode-format.md`'s section 12 is updated in the
same commit as the writer and the reader.

### 5.2 The scan model, in `jobo-device`

A new module of `jobo-device` (no_std, no allocator, no panics, no
formatting) owns everything about a scan except touching pins:

```rust
/// The engine's pins, as the scan sees them. Pin `n` is the MCU's pin
/// `n` (`intrinsic.mcu`'s numbering); a mask has bit `n` for pin `n`
/// (MCUs have at most 64 pins, `Mcu::pins`).
pub trait Lines {
    /// The levels of every pin in `pins`: bit set = high.
    fn read(&mut self, pins: u64) -> u64;
    /// Drives `pin` low; every other line stays an input with its pull-up.
    fn select(&mut self, pin: u32);
    /// Back to an input with its pull-up.
    fn deselect(&mut self, pin: u32);
    /// Busy-waits about `us` microseconds.
    fn wait_us(&mut self, us: u32);
}
```

At start-up, `jobo-device` builds a **plan** from the bytecode: the
mask of direct-pin keys' pins, the mask of drive pins, the mask of read
pins, and per key its wiring as a small fixed record (so the scan does
not decode bytecode words). The plan is a fixed-size struct sized by
the MCU's at most 64 pins, plus a per-key slice the engine gives
(`CAPACITY.keys` entries), like today's per-key array in `scan.rs`.

**One scan,** at scan time *now*:
1. read the direct pins' levels once;
2. for each drive pin *d*, in ascending pin number:
   1. wait until every read line reads high, at most *T*<sub>rec</sub>
      (§5.3); a line still low then is recorded as stuck (D3);
   2. `select(d)`, wait *T*<sub>set</sub>, read the read pins into
      `seen[d]`, `deselect(d)`;
3. hand the boundary one reading per key, in declaration order, as
   today's `Keyboard::scan(now, closed)`: a direct key is closed when
   its pin is at its active level; a pair key (*d*, *r*) when bit *r*
   of `seen[d]` is low.

`seen` is one `u64` per possible drive pin, 512 bytes, in the plan.

**Timestamps.** Every reading of the scan is stamped *now*, the time
read before step 1, as direct pins are today. A switch on the line
selected *δ* after *now* is seen at most one scan period after it
moved, and at most *δ* before (it can be stamped before the physical
change by less than the scan's duration *D*). With *D* well under the
scan period (§5.5), the stamp stays within one scan period of the
first contact, so *P* is still the scan period plus clock error, and
Rule 4.14's "one scan, one timestamp" holds as the boundary already
implements it. Nothing in `jobo-boundary` changes: debounce (eager and
deferred), Rule 4.16, the horizon and re-stamping see one boolean per
key per scan, as now.

**Safety.** Only one pin is ever an output, and only low. No wiring,
correct or not, can make two outputs fight; the worst a defect does is
read wrongly. Duplex and round-robin wiring fit the same sequence: a
pin is a read line in some selections and the driven line in another,
and the idle state (input with pull-up) is the same for both roles.

**Host tests** drive the module with a simulated matrix implementing
`Lines`: switches with diodes facing either way (or missing), the
forward-path rule of §4 to compute what each read pin sees, and an
optional "slow line" that keeps reading low for a number of `wait_us`
microseconds after it was released. They check: every single key,
every pair and triple of keys on a 3×3 matrix read exactly as pressed;
no phantom key in the next selection when the recovery wait is
honored, and one when it is skipped (so the wait is shown to matter);
the hints of D3; a direct key next to a matrix (TV 4.17's program).

### 5.3 The engine's part per MCU

The owner chose, for the RP2040 design's D4 (RP §5.4), an engine
made of a shared library crate and one binary crate per MCU, all in
the `crates/engine/` workspace. RP §5.4 proposes the names, which R2
settles:
- **`jobo-engine`** (`crates/engine/lib/`), the library: what is the
  same on every MCU, generic over the MCU's types, including
  `scan.rs`, and `flash.rs` and `stack.rs`, which hold the engine's
  only `unsafe`;
- **`jobo-engine-nrf52840`** (`crates/engine/nrf52840/`) and
  **`jobo-engine-rp2040`** (`crates/engine/rp2040/`), the binaries:
  init, pins, the concrete Embassy tasks, `memory.x`, the panic marker,
  the flash region's symbols, the wake function, and the matrix's
  per-MCU items below;
- later, `jobo-engine-usbip` for the development machine
  ([#117](https://github.com/yudai-nkt/jobo/issues/117)), which has no
  pins to scan.

**Two boundaries, two traits.**
- **`jobo_device::Lines`** (§5.2) is the boundary between the scan
  algorithm and pins. It is what the host tests drive with the
  simulated matrix, so it stays in `crates/embedded/`, free of any HAL.
- **A pin trait in `jobo-engine`** is the boundary between the library
  and each MCU's binary crate. The library implements `Lines`
  once, generic over it: the table of lines by MCU pin number, `select`
  and `deselect`, the reads, the polled recovery and the busy-wait. The
  binary crate implements the pin trait for its HAL's `Flex` pin and
  hands the library its pins and a timing value.

So the per-MCU matrix part is four items, all in the binary crate
(`jobo-engine-nrf52840`, `jobo-engine-rp2040`):
1. making a pin a line at rest: input with pull-up (the pin trait);
2. driving it low: output level low, then output (the pin trait, which
   also reads a pin's level);
3. *T*<sub>set</sub> and *T*<sub>rec</sub>;
4. the core clock in Hz, which turns microseconds into the cycles of
   the busy-wait (a cycle-counted delay from the `cortex-m` crate, the
   same on both MCUs, so it is the library's).

Items 3 and 4 travel as one `const` value of a timing struct that
`jobo-engine` defines, beside the pin trait; each binary crate defines
its value.

**No `unsafe` in the binary crates.** The trait implementations call
only the HALs' safe `Flex` methods, the busy-wait is `cortex-m`'s safe
cycle delay in `jobo-engine`, and pins are read one by one, never
through raw port registers. The engine's `unsafe` stays in
`jobo-engine`'s `flash.rs` and `stack.rs`, as RP §5.4 keeps it. The HALs' `Flex` differ in small ways (`embassy-nrf`
takes the pull in `set_as_input` and a drive strength in
`set_as_output`; `embassy-rp` sets the pull separately), which is why
items 1 and 2 are the binary crate's.

*Claude's call:* the pin trait covers every use of a pin, not only
matrix lines: input with a pull (up or down) for direct keys and
encoder phases, output at a level for indicators and matrix lines,
setting the level, and reading it. Then the library's scanning of
direct keys, encoders and matrices, and the indicators, are all
written over one trait, which is the "scanning over a pin trait" of
RP §5.4. A trait for matrix lines alone would leave a second one for
R2 to add beside it.

| | *T*<sub>set</sub>, after `select` | *T*<sub>rec</sub>, the most to wait for read lines to return high |
|---|---|---|
| nRF52840 | 1 µs | 20 µs |
| RP2040 | 1 µs | 50 µs |

*Claude's call:* the values come from §4's rise times with a margin of
about ten, and are checked on hardware where D4's test allows, and on
the PCB in R4c. Since step 2.1 polls, the usual wait is the actual rise
time, not *T*<sub>rec</sub>; the bound only matters for a line that is
held low by a fault.

**Written so that R2 moves it, not redoes it.** M2 lands on today's
single-crate engine, laid out the way R2 splits it:
- `scan.rs` holds the pin trait, the timing struct, the `Lines`
  implementation, the probe's bookkeeping and the direct-key and
  encoder reads, all generic over the pin trait, with no `embassy_nrf`
  import. R2 moves the file into `jobo-engine` as it is.
- `pins.rs`, already the only file that knows the nRF52840's pins,
  gains the trait's implementation for `embassy_nrf::gpio::Flex` and the
  nRF52840's timing value. Today's per-pin `Input` and `Output` become
  `Flex` there, so every pin goes through the trait. R2 moves the file
  into `jobo-engine-nrf52840` as it is.
- `main.rs` creates the scan with the concrete pin type and timing;
  R2 splits it like the rest of `main.rs`.

R2 then changes paths and `use` lines in these files, not their code,
and R3 writes the RP2040's trait implementation and timing value in
`jobo-engine-rp2040` and nothing else for matrices. The one risk of
rework is that R2's own design of the pin trait differs from M2's; the
plan for M2 therefore takes the trait's name and methods from PR #150's
§5.4 as it stands when M2 is written, and R2's plan reuses M2's trait.

Pin setup: every line as an input with pull-up; `select` sets the
output level low before switching the pin to an output, so no high
glitch is driven. Busy-waiting uses a cycle-counted delay at the known
core clock (64 MHz on the nRF52840, 125 MHz on the RP2040), since a
1 µs wait is below the time driver's useful resolution. No `unsafe`:
pins are read one by one through the HAL (`Flex::is_high`); reading
a whole port register at once is an optimization for later, if a
measurement asks for it.

`jobo-device`'s start-up check (`wired`) changes:
- a kind-1 key is accepted; its two pins must exist, not be reserved,
  and differ;
- every line counts as one use: a line may serve many keys, as drive
  or read, but no line may also be a direct-pin key's pin, an encoder
  phase or an indicator;
- `Wiring::NotDirect` and its status line go away.

### 5.4 Interrupts later

Waking by interrupt (Rule 4.17) is out of scope, but the model allows
it: drive every drive line low at once (all outputs at the same level,
so still no contention) and sense a falling edge on any read line. The
spec already counts matrices among wiring that can wake the MCU.

### 5.5 Scan budget for about 40 keys

A 40-key matrix is 4×10, 5×8 or similar; with `ColToRow` on a 4×10
it is 4 selections (the drive side is the cathode side, whichever it
is: up to 10 selections for a 10×4 `RowToCol`).

| per selection | nRF52840 | RP2040 |
|---|---|---|
| recovery (typical, polled) | < 1 µs | a few µs |
| *T*<sub>set</sub> | 1 µs | 1 µs |
| reading 10 pins one by one | ≈ 1–2 µs | ≈ 1 µs |
| select, deselect | < 0.5 µs | < 0.5 µs |

So a scan takes some 10–60 µs typically, and at most about 10 × (1 +
50 + 2) ≈ 0.5 ms in the worst case of ten selections each waiting the
full *T*<sub>rec</sub> on the RP2040, which only a fault reaches. Every
`PROBE_EVERY`-th scan (§5.8) also runs the reverse probe, one selection
per read pin: on a 4×10 `ColToRow` matrix, 4 + 10 = 14 selections,
some 70 µs typically, and 14 × 53 µs ≈ 0.75 ms in the same fault case.
That still fits the 1 ms period, but leaves the rest of the loop little
room on such a scan; a stuck line is reported by its hint, and the
plan for M2 measures the probe scan with the `scan:` line. The
scan period is 1 ms on both MCUs, and the rest of the loop (the
runtime, the interpreter, USB) runs in the remainder. *Claude's call:*
the diagnostics gain a line with the longest scan since start
(`scan: 34 µs at most`), so bring-up measures it rather than trusting
this table.

Choosing the side with fewer lines to drive (driving high with
pull-downs on the other side) would halve the selections of a
`RowToCol` matrix. Rejected for now: the budget does not need it, and
one polarity keeps the model and its tests single.

### 5.6 Duplex matrices: ghosting with three keys

§4's argument does not hold for a duplex matrix, where keys at one
crossing face both ways. Select row *R0* (keys `ColToRow` are read at
columns). Press three keys:
- *A* at (*R1*, *C*), `ColToRow`: conducts *C* → *R1*;
- *B* at (*R1*, *C'*), `RowToCol`: conducts *R1* → *C'*;
- *D* at (*R0*, *C'*), `ColToRow`: conducts *C'* → *R0*.

Then *C* reaches the driven *R0* through three forward diodes, *C* →
*R1* → *C'* → *R0*, and the unpressed key at (*R0*, *C*, `ColToRow`)
may read closed. Whether it does depends on three diode drops at the
pull-up's small current against the input threshold: with silicon
signal diodes (about 0.4–0.6 V each at tens to hundreds of µA) *C* sits
around 1.2–1.8 V, inside the undefined band of §4 on the nRF52840;
with Schottky diodes it reads low. So a duplex matrix can ghost, and
Rule 4.6's assumption ("without diodes some combinations … make other
keys appear pressed", implying that with them none do) does not cover
it.

Driving unselected lines high would block the path at *R1*, but then
*B* and *D* connect a high output to the low one through two diodes,
which breaks §5.2's safety property. The engine itself handles duplex
keys with no extra code (they are pairs); the question is whether the
contract can promise them. This is D1, and in any case a specification
question for an issue (§11).

### 5.7 What `jobo build` and sema check

Unchanged, and already enough for plain matrices: pins exist and are
not reserved, a pin has one use (a row and a column of one matrix, two
matrices, a matrix and a direct key), a key on two rows, a crossing
used twice, the grid's shape, the on-board part warning (Rule 4.3).

Changed: `DeviceLimit::Matrix` ("the engine scans only direct-pin
keys so far") is removed once the engine scans matrices (plan M2).
With D1's recommendation, a `DeviceLimit::Duplex` takes its place for
a matrix with `diodes: PerKey`: "`Mx` is a duplex matrix, which `jobo
build` does not build yet: with three keys pressed it can read a key
that is not (issue #…)". `jobo check` keeps accepting it, as for
every device limit (M4 §5.7).

### 5.8 Start-up status and diagnostics

Status lines in `engine.md`:
- removed: "a key of the program is on no direct pin, the only scan
  method the engine has";
- added: "a matrix key of the program drives and reads pin `<pin>`"
  (a kind-1 key with equal pins; only damaged bytecode has one);
- unchanged and now also covering lines: "the program uses pin
  `<pin>` twice", "… which the MCU does not have", "… which the engine
  reserves".

Diagnostics while running (D3): the existing three lines, then
`scan: <n> µs at most`, then, only if something was seen since start,
up to one **wiring hint** per kind:
- `wiring: pin <r> conducts to pin <d> against the diodes` — a
  reverse probe (below) read a closed switch on a declared key's
  crossing the wrong way: `diodes:` is declared the wrong way round, or
  this key's diode is missing (bridged) or reversed;
- `wiring: pin <r> conducts to pin <d>, where no key is declared` —
  a selection or the probe saw conduction between two lines where no
  key is declared in either direction: a crossing wired to no key, or
  two lines shorted together (two columns bridged by solder, say);
- `wiring: pin <r> stays low with no line driven` — the recovery wait
  ran out: a short to ground or a stuck line.

Every selection reads all the other lines, not only the read pins of
its own keys; a line that reads low where no declared key explains it
sets a hint and is never handed to the boundary as a key. The
**reverse probe**: every `PROBE_EVERY`-th scan, with `PROBE_EVERY` = 16
(D3), after the normal selections, the engine selects each read pin
once and reads every other line. In a
plain matrix with correct diodes nothing can conduct to a read-side
line (§4: every diode has its anode there), nor from one drive-side
line to another, so any such reading is evidence of a fault, never a
false alarm. A crossing declared in both
directions (duplex) is skipped. Probe readings never reach the input
boundary; they only set the hint. Cost: up to *c* extra selections
every 16 ms, *c* being the number of read pins.

*Why every 16th scan.* The faults the probe finds (one reversed or
missing diode, a wrong `diodes:`) show only while the affected key is
held: an unpressed key conducts in neither direction. So the probe
must run while keys are held, at an interval shorter than a typical
tap, which lasts some tens of milliseconds; at every 64th scan (64 ms)
a short tap could fall between two probes and its fault go unseen.
A probe costs *c* selections of a few µs each, tens of µs against the
1 ms scan period, so every 16th scan is cheap; probing every scan
would add that time to every scan for no gain. `PROBE_EVERY` is a named
constant of `jobo-device`, so a measurement can change it in one
place.

Pins are named as `intrinsic.mcu` names them (`P0_02`, `GPIO26`),
as the start-up statuses already do. The engine has no key names, so
hints name pins; the user maps them to their declaration.

## 6. Changes to the specification

None for plain matrices. D1's duplex question becomes an issue; if
the owner wants duplex matrices in the contract, the fix is a
specification change first (for example, stating the assumption about
diode drops, or making the three-key pattern of §5.6 outside the
contract as matrices without diodes are), in its own commit, before
any code (working agreement).

## 7. Testing

### 7.1 Host

- `jobo-bytecode` and `jobo-ir`: the pair kind round-trips; equal pins
  and a kind past 1 do not read; a `ColToRow`, a `RowToCol` and a
  duplex key lower to the pairs of §5.1.
- `jobo-device`: the simulated matrix of §5.2, and `wired` with lines
  shared by keys, a line also used by a direct key, an encoder or an
  indicator, a reserved line, equal pins.
- `jobo-sema` and `jobo-cli`: the tests that expect `device_cannot`
  for a matrix (`tests/device.rs`, `tests/build.rs`'s
  `a_device_limit_writes_nothing`) now expect a UF2 for a plain matrix,
  and `device_cannot` for a duplex one (with D1's recommendation).

### 7.2 Conformance

No new vector is needed: the scan method is below the boundary, and
ch. 4 says hardware settings change latency, not meaning. The static
TVs 4.8, 4.9 and 4.17 already pass. A 3×3 program whose keymap types a
letter per key is added to the CLI's test programs, so CI builds a
matrix firmware for each engine.

### 7.3 Hardware

The Nape's keys are on direct pins and its XIAO is soldered in, so it
cannot test a matrix. The owner has spare boards for both MCUs (a bare
XIAO nRF52840, a SparkFun Pro Micro RP2040, a Waveshare RP2040-Tiny)
but may not have time to build a breadboard matrix. So the hardware
test before the keyboard PCB was offered at three costs (D4).

**Decided by the owner (D4, 2026-12-31): (b), the minimal wire test,
with the fourth pin**, on the spare XIAO nRF52840 in plan M2 and on
the SparkFun Pro Micro RP2040 in plan R4a, after R4a's direct-pin
checks. The RP2040-Tiny is not used for it. No breadboard, no diodes,
no soldering. The PCB's matrix is tested in R4c with the board
declaration R4b wrote from the traced pin map. (a) and (c) are kept
below as the alternatives that were weighed.

The order of boards keeps faults apart: a failure on the XIAO nRF52840,
whose engine is already proven, is a matrix fault; a failure on the
Pro Micro RP2040 after that is an RP2040 fault (its pin trait
implementation or timing value); a failure on the PCB after both points
at its pin map, its diodes or its soldering.

#### (a) Full breadboard, about an hour, a few parts

A 2×3 matrix on five GPIOs. Five crossings are declared as keys, each a
jumper wire in series with a 1N4148 facing as `diodes:` says; the sixth
is left undeclared. A key is pressed while its jumper is plugged in, so
any number can be held at once. Checks:
1. each declared key types its letter; no hint; the `scan:` value is
   recorded;
2. two keys on one row, then two on one column, then three keys at
   three corners of a 2×2 square: exactly those type, the fourth does
   not (the diodes stop the ghost);
3. a key held on the first row never makes the key below it type (the
   recovery wait works); optionally, with *T*<sub>rec</sub> set to 0 by a
   bring-up feature, see whether it does, to learn the margin;
4. one diode turned around: that key does not type, and the "against
   the diodes" hint names its pins; a plain wire instead of a diode:
   the key types, and the same hint appears;
5. a jumper at the undeclared crossing: the "where no key is declared"
   hint names its pins;
6. `diodes:` declared the wrong way round: no key types, and any key
   gives the "against the diodes" hint;
7. a column's line connected to GND, then the board plugged in: the
   "stays low" hint appears, and that column's keys type nothing
   (Rule 4.16: they read closed from the start of the run).

#### (b) Minimal wire test, about ten minutes, no breadboard, no diodes (chosen)

Two drive pins *d1*, *d2* and two read pins *r1*, *r2*: the program
declares `rows: [d1, d2], cols: [r1, r2], diodes: ColToRow` with three
keys, at (*d1*, *r1*), (*d1*, *r2*) and (*d2*, *r1*); the crossing
(*d2*, *r2*) is left undeclared. A key is pressed by touching a jumper
or any bare wire between its two pins. Checks:
1. each of the three keys types its letter, once per touch; the
   `scan:` value is recorded. This proves the scan path on real pins:
   the pin trait's implementation (§5.3), *T*<sub>set</sub>, the
   one-line-low sequence and the per-key reading into the boundary;
2. every touch held for a moment also gives the "against the diodes"
   hint, as it must: a bare wire conducts both ways, which is exactly
   what the reverse probe reports. This proves the probe and that hint;
3. hold *d1*–*r1*: the key at (*d2*, *r1*) never types, since *r1*
   must be back high before *d2* is selected. This proves the
   recovery wait (*T*<sub>rec</sub>), which the fourth pin, *d2*, is
   there for;
4. *d2*–*r2*, the undeclared crossing, and *r1*–*r2* touched together:
   each gives the "where no key is declared" hint naming its pins;
5. *r1* touched to GND while plugging the board in: the "stays low"
   hint appears and the keys on *r1* type nothing.

It cannot test, and leaves to the PCB:
- **diode polarity**: with bare wires a scan that drives the wrong side
  works just as well, so only real diodes show that the engine drives
  the cathode side;
- **ghosting** and keys held together across rows and columns (two
  wires at once is possible but fiddly);
- "against the diodes" is exercised only in its missing-diode form,
  never for a reversed diode or a wrong `diodes:`.

**Headers.** None are needed. The XIAO's pins are castellated
half-holes on a 2.54 mm pitch: a jumper's male pin or a stripped wire
pressed into a half-hole makes contact while held, enough for single
touches. Debounce absorbs a contact that chatters briefly. A
letter repeated while a wire is held means the contact broke for longer
than the debounce duration, not a scan bug: hold firmly, or use small
hook clips. The Pro Micro RP2040 has plated through-holes, into which a
male pin can be pushed at a slight angle.

#### (c) No hardware test before the PCB

The host tests of M1 and M2 (the simulated matrix of §5.2: every key,
every pair and triple, slow lines, reversed and missing diodes) stand in
for the breadboard, and the first matrix on hardware is the PCB in R4c.
R4b reduces the ambiguity: it traces the PCB with a multimeter, so the
rows, columns and the diodes' direction (in the meter's diode mode) are
known before any key is pressed, and the board declaration matches the
board. What R4c cannot then tell apart is an engine fault on real pins
(the pin driver items, *T*<sub>set</sub>, *T*<sub>rec</sub>) from a
local PCB fault, except by pattern: one dead key is a switch or joint,
one dead line a trace or joint, every key dead an engine fault.

#### What each option needs

| part | (a) | (b) | (c) |
|---|---|---|---|
| 1N4148 signal diodes, through-hole | about 10 (6 used) | — | — |
| solderless breadboard, half size or larger | 1 | — | — |
| male–male jumper wires | about 20 | 3–4, or any bare wire offcut | — |
| pin headers soldered onto the dev boards | yes (2 × 7 for the XIAO, 2 × 12 for the Pro Micro) | no | — |
| small hook clips | instead of headers, less reliable | optional, for steadier contact | — |
| 6 × 6 mm tactile switches | optional, to type by hand | — | — |
| multimeter with continuity and diode modes | for R4b anyway | for R4b anyway | for R4b (essential) |
| USB cable per board | 1 | 1 | — |

## 8. Owner decides

Each item: what, the alternatives, the recommendation, what a user
sees, and the owner's decision.

- **D1. Scope: which matrices the device builds.** *Decided by the
  owner (2026-12-31): (a).*
  (a) plain matrices only; duplex refused by `jobo build` until the
  specification settles §5.6; round-robin later (it is a left-out
  feature in sema). (b) plain and duplex now, accepting §5.6's
  three-key ghost as a known gap. (c) all three now, which first
  needs sema to check round-robin matrices and ch. 4's open question
  on their electrical assumptions answered.
  *Recommended:* (a). The keyboard needs only a plain matrix; the
  engine's code already handles duplex pairs, so lifting the refusal
  later is a sema change plus the spec fix. *User sees:* a plain
  matrix builds; `diodes: PerKey` gives `device_cannot` naming the
  issue; `jobo check` accepts both.

- **D2. How the bytecode carries a matrix key.** *Decided by the owner
  (2026-12-31): (a).* (a) a pair of pins per key, drive and read
  (§5.1), with the matrix's lines derived; (b) a matrix table (rows,
  columns, diode direction) and per key a matrix, row and column
  index. *Recommended:* (a): the engine needs no notion of rows,
  columns or direction, the section's shape does not change, and
  round-robin keys fit it as they are. (b) would let the engine name
  "row 2, column 3" in hints and set up keyless lines, but rows and
  columns are not in the language either, and an unused line needs no
  setup. *User sees:* nothing; hints name pins either way.

- **D3. Wiring hints in the diagnostics** (§5.8). *Decided by the
  owner (2026-12-31): (a), with the reverse probe every 16th scan
  (`PROBE_EVERY` = 16) instead of the proposed 64th.* (a) the
  scan-time line and the three hints, with the reverse probe; (b) the
  scan-time line and the stuck-line hint only, no probe; (c) nothing
  new. *Recommended:* (a): a wrong `diodes:` otherwise looks like a
  dead keyboard with `running` on the diagnostics, and a new PCB is
  exactly when that happens; the probe cannot raise a false alarm on a
  plain matrix. Every 16th scan because the faults it finds show only
  while a key is held, so it must run within a short tap; it costs up
  to *c* selections every 16 ms (§5.8). *User sees:* on the serial
  port, for example `wiring: pin GPIO3 conducts to pin GPIO26 against
  the diodes`.

- **D4. The hardware test before the keyboard PCB** (§7.3).
  *Decided by the owner (2026-12-31): (b), the minimal wire test with
  the fourth pin, on the spare XIAO nRF52840 in M2 and on the SparkFun
  Pro Micro RP2040 in R4a; not on the RP2040-Tiny. No breadboard, no
  diodes, no soldering.* The plan order is the same for every option
  (§10); only how much M2 and R4a test on hardware changes.
  - (a) **Full breadboard**, about an hour per board plus soldering
    headers and buying diodes: everything, including ghosting, diode
    polarity and the recovery wait, is proven before the PCB.
  - (b) **Minimal wire test**, about ten minutes per board, nothing to
    buy or solder: the scan path on real pins, the settle time, the
    recovery wait (with the fourth pin) and the hints are proven on
    each MCU; diode polarity and ghosting are left to the PCB.
  - (c) **None**: the host simulation only; the PCB in R4c is the first
    matrix on hardware, with R4b's multimeter tracing as the safeguard.

  *Recommended:* (b) with the fourth pin. It costs about twenty minutes
  in total and removes the most likely class of first-hardware failure,
  an engine that does not drive or read real pins as designed, from the
  PCB's list of suspects. What it leaves (polarity, ghosting) the host
  tests already cover, and on the PCB they show up as distinct
  symptoms.

  *User sees,* when the PCB's keys misbehave in R4c:
  - with (a): the engine is proven on both MCUs, so a fault is the PCB
    or its declaration;
  - with (b): the same, except that every key dead with "against the
    diodes" hints is either a wrong `diodes:` or an engine polarity bug;
    R4b's traced diode direction decides which;
  - with (c): every key dead, keys typing wrongly or phantom keys could
    each be the engine on real pins or the PCB; the patterns above and
    R4b's tracing narrow it, but a whole-matrix failure stays ambiguous.

*Claude's calls,* listed for review: the drive-low, pull-up, one
line at a time scheme (§4, §5.2); ascending pin order of selections;
*T*<sub>set</sub> and *T*<sub>rec</sub> per MCU, polled (§5.3); one
timestamp per scan, read before the scan (§5.2); the `scan: … µs`
diagnostics line (§5.5); hints name pins; no specification change for
plain matrices.

## 9. Risks and what is not confirmed

- The RP2040's pull-up range and *V*<sub>IL</sub> are from memory of
  its datasheet, not reread here; plan M2 checks them (and the
  nRF52840's) against the documents before fixing the constants.
- The keyboard PCB's matrix (size, diode direction, which pins) is not
  known to this design; it changes only the board and keyboard
  declarations, not the design. Its flash chip matters to RP D3
  (boot2), not here.
- Per-pin reads through the HAL are assumed fast enough (§5.5); the
  scan-time line measures it.
- The duplex analysis (§5.6) is from the circuit, not measured.

## 10. Plans, written one at a time after approval

The R plans are those of the RP2040 design,
[PR #150](https://github.com/yudai-nkt/jobo/pull/150), whose §10 gives
the same combined order. D4 chose the minimal wire test (§7.3 (b)).

| # | Plan | After | Needs hardware |
|---|---|---|---|
| M1 | Host side: the pair kind in `jobo-ir`'s writer, `jobo-bytecode`'s reader and `from_bytecode`; sema lowers matrix keys to pairs; `jobo-device`'s plan, scan sequence and hints over `Lines`, with the simulated matrix; `wired` for lines; `bytecode-format.md`. `jobo build` still refuses matrices | — (parallel with R1) | no |
| R1 | As PR #150 (host side of the RP2040) | — (parallel with M1) | no |
| M2 | nRF52840 engine, laid out as R2 will split it (§5.3): in `scan.rs`, the pin trait, the timing struct and `Lines` generic over the trait, the probe and the diagnostics lines; in `pins.rs`, the trait for `embassy_nrf`'s `Flex` (every pin, not only lines) and the nRF52840's timing value; `DeviceLimit::Matrix` removed, `DeviceLimit::Duplex` added (D1); a 3×3 test program; `engine.md`; §7.3 (b)'s wire test and its program added to `bring-up.md`, and run on the spare XIAO nRF52840 | M1, R1 | the spare XIAO nRF52840 and three or four jumper wires |
| R2 | As PR #150: `scan.rs` moves into `jobo-engine` and `pins.rs`, with M2's trait implementation and timing value, into `jobo-engine-nrf52840`, each as it is (§5.3); its quick check on the spare XIAO nRF52840 repeats §7.3 (b)'s wire test | M2 | the spare XIAO nRF52840 |
| R3 | As PR #150, plus, in `jobo-engine-rp2040`, the pin trait for `embassy_rp`'s `Flex` and the RP2040's timing value (§5.3) | R2 | no (built, not run) |
| R4a | As PR #150 on the dev board (checks 1–9), then §7.3 (b)'s wire test on the SparkFun Pro Micro RP2040 after its direct-pin checks | R3 | the Pro Micro RP2040 and three or four jumper wires |
| R4b | As PR #150 on the keyboard PCB before matrix scanning: inspection, boot, flash, backup, enumeration, panic; it writes the keyboard's board declaration from the traced pin map, which R4c needs | R4a | the keyboard PCB |
| R4c | As PR #150: the PCB's matrix keys, with R4b's board declaration (its checks include §7.3 (a)'s checks 1 and 2 on the real matrix: every key, then rows, columns and the three-key ghost pattern, which the wire test left to the PCB, and the diode polarity with them) | R4b | the keyboard PCB |
| K | The keyboard's program: its hardware declaration and keymap on R4c's board declaration, typed on | R4c | the keyboard PCB |

Order: M1 ‖ R1 → M2 → R2 → R3 → R4a → R4b → R4c → K. M1 touches the
Hardware section and `jobo-device`, R1 the `target` module, the CLI's
engine lookup and the boards, so the two run in parallel lanes with
little overlap. M2 and R1 both touch `jobo-sema`'s `device.rs` (M2 the
matrix limit, R1 the remote-wakeup refusal); whichever lands second
rebases. M2 waits for R1 as well as M1 only to keep that rebase on one
side, as PR #150's table has it.

**M2 before R2 still avoids rework** with the library-and-binaries
engine. M2 writes the generic code and the nRF52840's items in the two
files R2 moves whole (§5.3), `scan.rs` into `jobo-engine` and `pins.rs`
into `jobo-engine-nrf52840`; R2 adds crates and moves files, as it
would for the rest of the engine. Were M2 after R2 instead, it would
write the same code straight into those two crates; the code is the same either
way, so the order is chosen by the hardware test alone: M2 first puts the
matrix on the proven nRF52840 engine before any engine restructuring.

## 11. Issues

- To open after approval: duplex matrices can read a key that is not
  pressed with three keys held (§5.6), a specification question for
  Rule 4.6, next to ch. 4's open question on round-robin matrices.
- Touched: [#94](https://github.com/yudai-nkt/jobo/issues/94) (the
  scan time joins the measured costs),
  [#143](https://github.com/yudai-nkt/jobo/issues/143) (diagnostics
  lines), [#90](https://github.com/yudai-nkt/jobo/issues/90) (the
  simulated matrix is a natural property test: any set of pressed keys
  reads as itself).
