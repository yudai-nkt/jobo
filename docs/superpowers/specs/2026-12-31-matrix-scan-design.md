# Matrix scanning

Date: 2026-12-31
Status: draft, for the owner's review (no plan or code before approval)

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

The shared `scan.rs` (RP §5.4 makes it shared between MCUs) implements
`Lines` over `Flex` pins of the HAL (`embassy-nrf` and `embassy-rp`
both have a `Flex` that switches between input with pull and output),
taken by number from `Pins` as today. Per MCU, the `mcu` module gives
two constants:

| | *T*<sub>set</sub>, after `select` | *T*<sub>rec</sub>, the most to wait for read lines to return high |
|---|---|---|
| nRF52840 | 1 µs | 20 µs |
| RP2040 | 1 µs | 50 µs |

*Claude's call:* the values come from §4's rise times with a margin of
about ten, and are checked at bring-up (§7.3). Since step 2.1 polls,
the usual wait is the actual rise time, not *T*<sub>rec</sub>; the
bound only matters for a line that is held low by a fault.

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
full *T*<sub>rec</sub> on the RP2040, which only a fault reaches. The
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
  a normal selection read a crossing between two lines that no key
  uses;
- `wiring: pin <r> stays low with no line driven` — the recovery wait
  ran out: a short to ground or a stuck line.

The **reverse probe**: every 64th scan, after the normal selections,
the engine selects each read pin once and reads the drive pins. In a
plain matrix with correct diodes nothing can conduct that way (§4: no
forward path leads from a cathode-side line), so any reading is
evidence of a fault, never a false alarm. A crossing declared in both
directions (duplex) is skipped. Probe readings never reach the input
boundary; they only set the hint. Cost: up to *c* extra selections
every 64 ms.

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
cannot test a matrix. A bare MCU board on a breadboard can: a 2×2 (or
2×3) matrix of jumper wires, each in series with a silicon signal diode
(1N4148), on two row and two or three column pins; touching a wire's
ends closes the switch. The RP2040 bring-up (RP §8, plan R4) already
uses a bare XIAO RP2040, so the matrix checks go there; on the
nRF52840 they need a spare bare XIAO nRF52840, if the owner has one
(D4).

Checks, appended to the bring-up procedure of the board:
1. each key types its letter; the diagnostics show no hint and the
   scan time;
2. two keys on one row, then on one column, then three keys at three
   corners of the 2×2: exactly those type, the fourth does not (the
   classic ghost pattern, which the diodes must stop);
3. hold a key on the first row and watch the key below it on the next
   row: it never types (the recovery wait works). Optionally, with a
   bring-up feature that sets *T*<sub>rec</sub> to 0, see whether it
   does, to learn the margin;
4. turn one diode around: that key does not type, and the hint
   "conducts … against the diodes" names its pins; replace a diode
   with a plain wire: the key types, and the same hint appears;
5. connect a row and a column where no key is declared: the hint
   "where no key is declared" names them;
6. declare the matrix with `diodes:` the wrong way round: no key types,
   and touching any key gives the "against the diodes" hint.

## 8. Owner decides

Each item: what, the alternatives, the recommendation, what a user
sees.

- **D1. Scope: which matrices the device builds.**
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

- **D2. How the bytecode carries a matrix key.** (a) a pair of pins
  per key, drive and read (§5.1), with the matrix's lines derived;
  (b) a matrix table (rows, columns, diode direction) and per key a
  matrix, row and column index. *Recommended:* (a): the engine needs no
  notion of rows, columns or direction, the section's shape does not
  change, and round-robin keys fit it as they are. (b) would let the
  engine name "row 2, column 3" in hints and set up keyless lines, but
  rows and columns are not in the language either, and an unused line
  needs no setup. *User sees:* nothing; hints name pins either way.

- **D3. Wiring hints in the diagnostics** (§5.8). (a) the scan-time
  line and the three hints, with the reverse probe every 64th scan;
  (b) the scan-time line and the stuck-line hint only, no probe; (c)
  nothing new. *Recommended:* (a): a wrong `diodes:` otherwise looks
  like a dead keyboard with `running` on the diagnostics, and a new
  PCB is exactly when that happens; the probe costs a few selections
  every 64 ms and cannot raise a false alarm on a plain matrix.
  *User sees:* on the serial port, for example `wiring: pin GPIO3
  conducts to pin GPIO26 against the diodes`.

- **D4. Order, and the hardware to test on** (§10). (a) host side (M1)
  now, in parallel with R1; the engine part (M2) after R2's engine
  restructure, so it is written once into the shared `scan.rs`; the
  hardware checks inside R4, on the bare XIAO RP2040 with a breadboard
  matrix. (b) M1 and M2 now on the nRF engine, before R2, tested on a
  spare bare XIAO nRF52840. (c) everything after R4, tested on the
  keyboard PCB itself. *Recommended:* (a); (b) as well if a spare
  nRF52840 board is at hand, for an earlier check; not (c): a first
  test on the PCB cannot tell a scan bug from a PCB or soldering
  fault. *User sees:* the keyboard can be flashed once R4 and M2 are
  in, plus its board declaration (§10). Needs from the owner: diodes
  and jumper wires for a breadboard, and whether a spare bare XIAO
  nRF52840 exists.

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

| # | Plan | After | Needs hardware |
|---|---|---|---|
| M1 | Host side: the pair kind in `jobo-ir`'s writer, `jobo-bytecode`'s reader and `from_bytecode`; sema lowers matrix keys to pairs; `jobo-device`'s plan, scan sequence and hints over `Lines`, with the simulated matrix; `wired` for lines; `bytecode-format.md`. `jobo build` still refuses matrices | — (parallel with R1) | no |
| M2 | Engine: `Lines` over `Flex` pins in the shared `scan.rs`, the per-MCU constants (nRF52840), the probe and the diagnostics lines; `DeviceLimit::Matrix` removed, `DeviceLimit::Duplex` added (D1); the 3×3 test program; `engine.md` | R2 | no (CI builds it) |
| R3 | As RP §10, plus the RP2040's two constants | M2 | no |
| R4 | As RP §10, plus §7.3's matrix checks on the bare XIAO RP2040 | R3 | yes |
| K | The keyboard: its board declaration (MCU pins directly, RP D3's flash chip), its hardware and keymap, flashed and typed on | R4 | yes |

Order: R1 ‖ M1 → R2 → M2 → R3 → R4 → K. M1 touches the Hardware
section and `jobo-device`, R1 the `target` module, the CLI's engine
lookup and the boards, so the two run in parallel lanes with little
overlap. If D4 (b) is chosen, M2's nRF part moves before R2 and §7.3's
checks run on the spare nRF board right after it; R2 then moves the
matrix code into the shared layout with the rest.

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
