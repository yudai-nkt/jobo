# 4. Hardware layer

## Overview

The hardware layer of a Jobo program says what the keyboard is made of:
which microcontroller and board it uses, how each switch is wired, what
the keys look like laid out, which encoders and indicator LEDs it has,
how its halves are linked if it is split, and how it talks to the host.
It is pure data. The compiler checks it and hands it to the runtime,
which scans the switches; users never program the scanning itself.

The chapter has two halves:

- **Declarations and their validity.** What can be declared, and which
  declarations are rejected before anything is flashed: a pin used
  twice, a pin the microcontroller does not have, two keys wired the same
  way, a layout that misses a key.
- **The layer-boundary contract.** Meaning is observed at the boundary
  between the hardware layer and the behavior layer (Principle 1.8). The
  contract says how the input events delivered at that boundary relate to
  what fingers physically did, and how the outputs committed there
  relate to what reaches the host. It is what lets a tap-hold timeout of
  `200ms` mean "finger down to finger up", whatever the debounce
  settings, the scan method or the link between split halves.

Two choices shape the chapter:

- **A physical key is identified by its name and nothing else.** Each key
  is declared once, together with its wiring. Scan positions (rows and
  columns, offsets into a combined matrix) never appear in the language,
  so the mapping between them and the keymap cannot drift.
- **Hardware settings change latency, never meaning.** Debounce, scan
  method, low-power scanning and the split link affect how late events
  arrive and how late outputs leave, within bounds the compiler computes
  and reports. As long as every switch stays closed (or open) for longer
  than its debounce duration and no event is later than the reported
  bound, they never change which outputs a given sequence of finger
  movements produces.

## Concepts

The concepts go from the parts a keyboard is built from, through how its
switches are wired and laid out, to the timing and delivery promised at
the layer boundary. A concept refers only to concepts above it or in
ch. 3.

*Parts*

- **Microcontroller** (MCU) — the chip that runs the firmware. Its
  description lists its **pins** (the electrical contacts the firmware can
  read or drive), the pins reserved for fixed purposes (such as USB), and
  what each pin can do (e.g. wake the chip by interrupt). MCU descriptions
  are provided by the implementation, not written in Jobo (Rule 10.10).
- **Connector** — a standard arrangement of named positions, such as the
  pin footprint shared by several interchangeable controller boards. It
  lists its positions and what each is for (power, ground, general
  purpose); it does not mention any MCU. It plays the role of an
  interface.
- **Board** — the circuit board that carries the MCU. Its description
  names the MCU; maps the pin names printed on the board, and the
  positions of each connector the board implements, to MCU pins; lists
  pins the board itself reserves (e.g. for its flash memory) and the
  on-board parts wired to pins (e.g. an LED); and may name facts the
  firmware needs to run on it, such as its bootloader (Rule 10.10). A board plays
  the role of an implementation of its connectors. A controller board
  that plugs into a keyboard is a board; so is a keyboard's own circuit
  board when the MCU is soldered onto it.
- **Pin reference** — how a declaration names a pin: an MCU pin name, a
  board's printed name, or a connector position. Every pin reference is
  resolved to an MCU pin before any check is made.

*Wiring and layout*

- **Half** — one of the parts of a split keyboard that has its own board
  and MCU. A keyboard that is not split has one half. The halves are
  joined by a **link**; the half connected to the host is the **host
  half**.
- **Scan method** — the way the runtime reads a group of switches. There
  are three: **direct pin**, **matrix** (including the *duplex* matrix,
  which places two keys at each crossing of a row and a column) and
  **round-robin matrix**.
- **Wiring** — the electrical connection of one physical key under its
  scan method: a pin for a direct-pin key, a row pin and a column pin for
  a matrix key, an ordered pair of pins for a round-robin key.
- **Layout** — a grid of physical key names in the order they appear to
  the eye, row by row, with marked gaps. A keymap can be written as a
  grid of the same shape (Rule 8.3).
- **Encoder phases** — the two signals (*A* and *B*) of a rotary encoder,
  whose sequence of changes tells which way it turned. The encoder's
  **resolution** is the number of phase changes per detent.
- **Indicator** — a single-color LED on the keyboard that the program
  turns on and off. It is distinct from the host's LEDs (Caps Lock and
  so on), which are state on the host reported by host events (ch. 3).

*Timing at the boundary*

- **Physical time** — real time since the start of the run, in the same
  unit as semantic time (ch. 3). Semantic time is defined by the
  specification; physical time is what an ideal clock would read. The
  clocks on a keyboard (one per half) approximate it, and their error
  counts toward the timestamp precision below. The contract bounds how
  far semantic and physical time may be apart.
- **Scan** — one reading of the switches of a scan method. The time
  between scans is the **scan period**.
- **Debounce** — filtering out the brief flickering of a switch's
  contacts as it closes or opens. **Eager** debounce accepts a change at
  once and then ignores the switch for the debounce duration; **deferred**
  debounce reads the switch again one debounce duration after it first
  changed, and accepts the change only if the switch still reads
  changed then.
- **Timestamp precision** (*P*) — the largest difference the contract
  allows between an input event's timestamp, which is a semantic time,
  and the physical time of the movement it reports.
- **Delivery bound** (*L*) — the largest delay the contract allows
  between an input event's timestamp and the physical time it is
  delivered to the behavior layer. An event delivered later than that is
  a **late event**.
- **Idle scanning** — scanning paused or slowed down while no switch is
  active, to save power, within a run. On wiring that cannot wake the MCU
  by interrupt, the scan period while idle (*P_idle*) bounds the
  precision of the first change after idling.
- **Deep sleep** — a power state in which the keyboard keeps no program
  state. It ends the run; waking up starts a new run.

*Outputs at the boundary*

- **Host connection** — the declared connection to the host (USB in this
  revision): which half provides it, how many host keys and consumer
  controls a report it sends can carry (its **report capacity**), and
  options for compatibility with hosts, such as **remote wakeup** (asking
  a suspended host to resume).
- **Protocol** — the report format the host has chosen for the host
  connection: the boot protocol, which some computers use before an
  operating system starts and which carries six host keys, or the
  report protocol (Rule 4.22).
- **Delivered report** — a report as received by the host, as opposed to
  a report change committed at the boundary (ch. 3).
- **Output delivery bound** (*L_out*) and **delivery rate** (*R*) — the
  largest delay between a report change's timestamp and its delivery,
  not counting waits for earlier deliveries, and the number of report
  changes per second the host connection can deliver.
- **Host state** — built-in, read-only state that mirrors the host
  events of ch. 3: whether each host LED is on, and whether the host is
  suspended.
- **Indicator binding** — a declaration in the behavior layer that gives
  an indicator's level as a pure function of shared state and host state.

**Layer-boundary contract.** Rules 4.12–4.23 together form the
layer-boundary contract referred to by ch. 1 and ch. 3. Rules 4.1–4.11 are
the declarations and their checks; Rule 4.24 adds host state, and Rule
4.25 adds indicators to the observable output.

**Build report.** Several rules require the compiler to compute a bound
from the declarations and the implementation's capabilities and to show
it to the user when it builds the firmware: *P* (Rule 4.12), *L*
(Rule 4.13), the fastest encoder rotation read without loss (Rule 4.15),
*P_idle* (Rule 4.17), and *L_out* and *R* (Rules 4.20, 4.23). The specification fixes what each
bound means, not its value, which depends on the hardware.

## Rules

### Rule 4.1: Hardware declarations are checked data

The hardware layer consists of declarations only: it has no behavior
over time and no effects (durations appear in it only as data, such as
debounce durations). A hardware layer that violates a rule of
this chapter is a static **error**, except for the one case that
Rule 4.3 (below) makes a **warning**: a hardware layer is rejected when it
describes hardware that cannot work as declared, and warned about only
when it may be right but looks like a mistake.

*Consequences:* mistakes in wiring descriptions are found at compile time,
not as keys that do nothing or keys that seem stuck. Since the hardware
layer has no behavior, Principle 1.5's translation into behaviors does not
apply to it; its meaning is the hardware it describes.

### Rule 4.2: Boards, connectors and pin references

Each half uses exactly one board. A pin reference in a half is resolved
through that half's board:

- an MCU pin name denotes that pin of the board's MCU;
- a printed name denotes the MCU pin the board maps it to;
- a connector position denotes the MCU pin the board maps it to, and is an
  error if the board does not implement that connector or the position is
  not a general-purpose position.

A pin reference that does not resolve is an error. The checks of
Rules 4.3–4.11 apply to the resolved MCU pins.

*Reading:* a keyboard written against a connector works with any board
that implements the connector, the way code written against an interface
works with any implementation of it. Different names for the same MCU pin
are the same pin.

*Consequences:* swapping one controller board for another with the same
footprint (for instance, from a USB-only controller to a wireless one)
changes only which board is chosen; the keyboard's declarations stay as
they are. A keyboard with the MCU on its own circuit board declares that
board and uses MCU pin names directly.
Because checks run on resolved pins, using one MCU pin under two names is
caught by Rule 4.3. How boards, connectors and MCUs are packaged as
libraries, and where the board of a keyboard written against a
connector is chosen, is fixed in ch. 10 (Rule 10.10).

### Rule 4.3: Pin use

Within one half, every resolved pin

- exists on the MCU;
- is not reserved by the MCU or the board; and
- has at most one use, where the uses are: the pin of a direct-pin key;
  a row or column pin of one matrix; a pin of one round-robin matrix; its
  interrupt pin (Rule 4.7, below); an encoder phase; an indicator; the
  link; and the detection of the host half or of handedness (Rule 4.10,
  below).

Using, for a physical key, a pin that the board wires to an on-board
part is a **warning**.

*Consequences:* the same pin cannot silently serve two purposes, and
pins that the firmware needs for itself (USB, flash memory) cannot be
taken. A pin used by many keys of one matrix counts as one use: the
matrix. The warning covers boards whose on-board LED shares a pin
that a keyboard may deliberately reuse.

### Rule 4.4: Physical keys and their wiring

A physical key is declared once, by a name and a wiring under one scan
method; the name may be declared in a keyset and the wiring in a
hardware declaration that implements it (Rule 10.9). Physical keys,
encoders and
indicators share one set of names: no two of them, across all halves,
have the same name. No two physical keys have the same wiring. Keys of
different scan methods may be mixed in one keyboard; one keyboard may
have any number of matrices and round-robin matrices.

*Consequences:* the name is the key's only identity. The keymap and the
layouts refer to names, so nothing can drift between a scan position and
a keymap position. An extra switch next to a matrix is a direct-pin key,
with no special mechanism. The largest number of keys a scan method can
hold (*n*, *r*·*c*, *n*(*n*−1), …) follows from unique wiring and is not a
separate rule.

### Rule 4.5: Direct-pin keys

A direct-pin key is wired to one pin and declares whether the pin reads
low or high while the switch is closed.

*Consequences:* one pin per key; nothing limits how many keys are pressed
at once. A wrong active level makes a key read as always pressed, which
no static check can catch; such a key produces no input events at all
(Rule 4.16, below).

### Rule 4.6: Matrices

A matrix declares its row pins, its column pins and the direction of its
diodes: row to column, column to row, or **per key**, which makes it a
duplex matrix. A matrix key is wired to one row pin and one column pin of
its matrix; in a duplex matrix it also states its direction. A pin is a
row pin or a column pin of one matrix, not both. A duplex matrix has at
most one key per row pin, column pin and direction. The contract assumes
that every switch of a matrix has a diode in series, facing as declared;
the compiler cannot check this, and a matrix without diodes is outside
the contract.

*Reading:* rows and columns are two sets of pins; each key sits where a
row crosses a column. A duplex matrix places up to two keys at each
crossing, with diodes facing opposite ways, so *r* row pins and *c*
column pins carry up to 2·*r*·*c* keys.

*Consequences:* wiring a key between two row pins, or two column pins, is
an error. Matrices without diodes are not supported: without diodes some
combinations of pressed keys make other keys appear pressed
("ghosting"), which would break Rule 4.12 (below).

### Rule 4.7: Round-robin matrices

A round-robin matrix declares a set of pins, each of which both drives
and reads, and optionally an interrupt pin. Every switch has a diode in
series. A round-robin key is wired to an ordered pair of two different
pins of its matrix: the pin that drives and the pin that reads. The
interrupt pin is wired to no key.

*Reading:* any ordered pair of distinct pins can carry a key, so *n* pins
carry up to *n*(*n*−1) keys. The interrupt pin lets the MCU sleep until
a switch is pressed. With it, *n* pins in total carry up to
(*n*−1)(*n*−2) keys, because one pin is spent on the interrupt.

*Consequences:* low-power operation is not a separate scan method: the
interrupt pin is a fact about the wiring, and when to slow down or pause
scanning is a power setting common to all methods (Rule 4.17, below).
Direct-pin keys and matrices can wake the MCU without an extra pin; a
round-robin matrix needs one because each of its pins also serves as a
column.

### Rule 4.8: Layouts

A keyboard may declare layouts, as part of its keyset (Rule 10.6). A
layout is a sequence of rows; each row
is a sequence of cells, and rows may have different numbers of cells;
each cell is a physical key name or a gap. A cell naming something that
is not a physical key is an error, and so is a key that appears twice in
one layout; the error names the row. If the keyboard declares any
layout, every physical key appears in at least one of its layouts; the
error for a missing key names the key.

A layout has a name, by which grids refer to it (Rule 8.3). The name may
be left out only if the keyboard declares exactly one layout (a layout
inherited without a name is named after its keyset, Rule 10.7). Two layouts
of one keyboard with the same name are an error, and so is a layout
without a name next to another layout.

*Consequences:* a keymap can be written as a grid with the same shape as
a layout (Rule 8.3), which keeps the visual arrangement of the keys in the
source, without positions that can drift: each cell names its key.
Mistakes are reported where they are, not as a total count that is off
by one. A keyboard with one layout needs no name for it, and a grid of
that keyboard needs none either. A keyboard with several layouts (for
example, alternative bottom rows on one circuit board) needs no choice
among them: each grid names the layout it follows (Rule 8.3).

### Rule 4.9: Encoders

An encoder declares the pins of its two phases, its resolution, which is
1, 2 or 4, and optionally that its directions are reversed. It has no
debounce setting. A push switch on an encoder is declared as a separate
physical key.

*Consequences:* an encoder contributes the input sources `e.cw` and
`e.ccw` (ch. 3); its push switch is an ordinary key in the keymap, with
no special mechanism. The phases need no debounce because their sequence
of changes is decoded as a whole (Rule 4.15, below). Reversal fixes an
encoder mounted or wired the other way round without touching the
keymap.

### Rule 4.10: Split halves

In a split keyboard, every pin reference, except those of host-half
detection and handedness (below), is qualified by its half (for example,
`LeftHalf.D3`, `RightHalf.D3`), and Rules 4.2–4.9 apply per half.
The hardware layer declares the link and which half is the host half:
either one fixed half, or detected when the keyboard is powered, in which
case it declares how (for example, by sensing USB power on a pin). The
hardware layer may also declare **handedness**: how a half tells which
one it is (for example, by the level of a pin). If it does, the
implementation may build one firmware image that runs on either half;
if it does not, the implementation builds one image per half. The pins
of host-half detection and of handedness are not qualified: each names
the pin of that name on every half, since a half reads them before it
knows which half it is. Such a pin counts as used on every half (Rule
4.3), and a half without it is an error. If the keyboard implements a keyset that
declares halves, each key and encoder is wired on the half the keyset
assigns it to (Rule 10.9). When the halves connect, they check that they
run the same program; if they do not, they treat each other as not
connected (Rule 4.19, below).

*Consequences:* a split keyboard is one keyboard to the behavior layer:
keys of both halves are declared by name in one program and used in one
keymap. There are no offsets placing one half's keys in a combined
matrix, so no offset can be wrong. Whether the implementation builds one
firmware image for both halves or one per half is its own choice where
handedness is declared (Principle 1.8); without it, each half's image
knows which half it is. Flashing only one half with a newer program leaves the
other half's keys unresponsive instead of misbehaving.

### Rule 4.11: Debounce settings

The hardware layer gives a debounce setting for presses and one for
releases, each a mode (eager or deferred) and a duration, as a default for
the whole keyboard; any physical key may override either. Debounce
settings apply to physical keys, not to encoders.

*Consequences:* a key whose contacts bounce for longer than the
others', such as a worn switch, can get a longer duration or deferred
debounce without slowing down the others. Debounce filters contact
bounce, as Rule 4.12's contract describes it, not electrical noise on a
line (#112). By Rule 4.12
(below), these settings change how late events arrive, never their
timestamps, so changing them never changes what a program means.

### Rule 4.12: Input event timestamps

The timestamp of a press or release of a physical key is within *P* of
the physical time at which the switch first closed (or opened) in the
change that debouncing confirms. *P* is at least the scan period of the
key's scan method, plus the error of the clock of the key's half; the
compiler computes *P* for the keyboard and shows it in the build report.
The contract assumes that a switch's contacts stop flickering within its
debounce duration, and that a finger keeps a switch closed (or open)
for longer than the debounce duration; a shorter contact may be
filtered out.

A host event's timestamp is the physical time at which the host half
receives it, within *P*. Host events the host sends in separate
messages have different timestamps.

Three kinds of input event are exceptions to these bounds, and their
timestamps are given by the rules that create them: late events
(Rule 4.13, below), releases made up when a link is lost (Rule 4.19,
below), and the first change detected after idle scanning on wiring
that cannot wake the MCU by interrupt, whose precision is *P_idle*
(Rule 4.17, below).

*Reading:* the timestamp says when the finger moved, not when the
firmware became sure of it. With deferred debounce, a press is confirmed
some milliseconds after the contacts first touch, but its timestamp is
the moment they touched (up to one scan).

*Consequences:* durations measured between input events do not depend on
debounce settings. A program whose `tap_or_hold` uses `term: 200ms`
treats a key held for 198 ms as tapped whether presses are debounced
eagerly or deferred (TV 4.18). The cost of deferred debounce is that
events arrive later; Rule 4.13 (below) makes that harmless to the order
of events and timeouts.

### Rule 4.13: Delivery bound and processing order

Every input event arrives at the behavior layer no later than physical
time *t* + *L*, where *t* is its timestamp, unless it is late (below);
an event that arrives at exactly *t* + *L* is not late. Input events and
timers that are due (Rule 5.8) are processed in timestamp order (Rule
3.4): one with timestamp *t* is processed only once every input event
with a timestamp up to *t* that is not late has arrived, and by physical
time *t* + *L* at the latest. A timer that is not due at its deadline
counts, for this rule, as having the timestamp of the step that makes
it due (Rule 5.4). The compiler computes the least *L* that the declarations allow
and shows it in the build report; the hardware layer may declare a
larger *L*, and declaring a smaller one is an error.

A late event — one that arrives after *t* + *L* — is given a new
timestamp when it arrives at physical time *a*: the later of *a* − *L*
and 1 µs after the latest timestamp already processed. Late events that
arrive together are given new timestamps one at a time, in the order of
their original timestamps, and those with equal original timestamps in
the order of Rule 4.14 (below). A new timestamp is never one already
processed, so a late event is ordered among the events and timers of
its new timestamp by Rules 4.14 and 5.4 like any other.

*Reading:* the behavior layer runs at most *L* behind the switches. It
handles an event or a timeout once nothing that happened earlier can
still be on its way: a timeout due at 200 ms waits until any release
that happened before 200 ms, but is still being debounced or is still on
the link, has arrived. An event that is later still is treated as if it
had happened when it arrived, never at a moment already handled.

*Consequences:* as long as no event is late, the order of events and
timeouts is exact: a release that happened before a timeout is processed
before it, even when debouncing or a link delayed its arrival. The price
is latency of up to *L* between a timestamp and the outputs it causes.
An implementation waits only while something earlier may still be on its
way (for instance, while another key's change is still being debounced),
so with eager debounce on a keyboard that is not split, *L* is about one
scan period and the wait is negligible. Apart from the events of a link
that was lost (Rule 4.19), a late event is never dropped (a dropped
release would leave a key stuck) and never processed with a
timestamp the behavior layer has already moved past (which would break
Rule 3.4). Its order relative to other keys' events may differ from the
physical order, but a key's own press and release are never swapped,
and the meaning stays a function of the events as delivered (Principle
1.9). The input events of a run therefore always form one sequence
ordered by timestamp. Declaring a larger *L* (for a wireless link, say)
trades latency for fewer late events.

### Rule 4.14: Order of input events with the same timestamp

Input events with the same timestamp are delivered in this order:

1. host events, in the order the host sent them;
2. releases of physical keys, in the order the keys are declared;
3. encoder steps, encoders in the order they are declared and the steps
   of one encoder in the order it turned;
4. presses of physical keys, in the order the keys are declared.

Each encoder step is processed as a press and a release of `e.d`
(Rule 3.9), so its two halves stay together.

*Reading:* events share a timestamp when one scan sees several changes;
which of them physically came first is then unknown. Releases go first,
so a release and a press seen in the same scan never count as two keys
held at once.

*Consequences:* together with Rule 3.4, the input events of a run form
one totally ordered sequence, and the order never depends on wiring. A
fast roll whose release and press land in one scan reads as two separate
keys, not an overlap, which avoids unintended holds of tap-hold keys
(TV 4.20). Two presses seen in one scan (a chord) are both presses, so
releases-first does not affect them. One key cannot have both a press and
a release in one scan, since a scan sees only the current state. A host
event comes first because the host state it reports already holds at
that time. Events and timers at the same timestamp are ordered by ch. 5.

### Rule 4.15: Encoder steps

A step of an encoder is delivered when its phases complete one detent's
worth of valid changes in one direction; its timestamp follows Rule 4.12
for the change that completed the detent. Steps detected in one scan
share a timestamp and are delivered in the order the encoder turned. The
compiler shows in the build report the fastest rotation, in steps per
second, at which the phases are read after every change.

Up to that speed, every step is delivered, in the right direction.
Faster, the runtime ignores changes of the phases that cannot follow the
previous ones (evidence that a change was missed), so steps may be lost.
Rotation fast enough that three changes are missed between two reads
looks exactly like one change backwards and cannot be told apart from
it; the contract makes no promise about direction at such speeds.

*Reading:* the phases change in a fixed cycle of four positions, one
change at a time. Two changes missed between two reads are visible as an
impossible jump and are ignored. Three changes missed look like one
change the other way.

*Consequences:* within the reported speed an encoder is exact; somewhat
beyond it, steps are dropped rather than reversed, so a volume knob
turned up quickly does not turn the volume down. Turning back and forth
within a detent produces no step.

### Rule 4.16: Keys held at the start of a run

At the start of every run, a physical key whose switch is closed
produces no input event until it has been seen open; from then on it
behaves normally.

*Reading:* keys resting under fingers when the keyboard is plugged in
type nothing, and neither does the key pressed to wake the keyboard
from deep sleep (Rule 4.18, below).

*Consequences:* the first input event of every physical key in a run is
a press, as Rule 3.4 requires, with no special case at the start of a
run. A key wired with the wrong active level (Rule 4.5) reads as closed
from the start and so produces no input events at all. Entering the
bootloader by holding a key at power-on is declared in the hardware
layer and happens before the run starts (ch. 6).

### Rule 4.17: Idle scanning

The hardware layer may declare a power setting under which the runtime
pauses or slows down scanning while no switch is active. Idle scanning
happens within a run: shared state and activations are kept. A half
whose wiring can wake the MCU by interrupt (direct-pin keys, matrices,
and round-robin matrices with an interrupt pin) keeps the precision of
Rule 4.12 while idle. Otherwise the scan period while idle, *P_idle*,
bounds the precision of the first change detected after idling, and a
press shorter than *P_idle* may be missed; the compiler shows *P_idle*
in the build report next to *P*.

*Consequences:* on wiring that can raise an interrupt, saving power
never loses an input and never changes what a program means. On wiring
that cannot, it widens the timestamp precision of the first event after
a pause and may miss a very short first tap; the build report makes the
trade-off visible.

### Rule 4.18: Deep sleep

Deep sleep happens only if the hardware layer declares it, in its power
setting, with a duration *d*. The keyboard enters deep sleep between two
steps of a run (ch. 5) when no physical key is pressed and *d* has
passed since the last input event (since the start of the run, if there
was none). Entering deep sleep ends every claim, outputs the report
changes that result, at the timestamp at which *d* passed, and then ends
the run (Rule 5.18); waking up starts a new one, in which shared state
holds its initial values (Rule 3.6) and Rule 4.16 applies.

*Reading:* when the keyboard has been left alone for *d*, it sleeps;
the user presses any key to wake it, and then types.

*Consequences:* a program never loses its state to power saving unless
deep sleep is declared, and idle scanning (Rule 4.17) never needs a
waking press. A key held down keeps the keyboard awake, and the host is
never left with a key held when the keyboard sleeps (TV 5.23); timers
still waiting end with the run. A tap made while the keyboard is waking up may be lost;
since a held waking key is ignored as well (Rule 4.16), the outcome does
not depend on how long the waking key was held, which the user could not
see.

### Rule 4.19: The link between halves

Input events of every half are timestamped on the half that detects
them, so Rule 4.12 holds for every half; how the halves agree on time is
up to the implementation. Delay on the link counts toward *L*, and an
event delayed beyond it is late (Rule 4.13).

The host half considers the link **lost** when nothing has arrived from
the other half for the link timeout, which the compiler computes from
the link and which the hardware layer may raise. Then every physical key
of the other half that has a press without a matching release is
released: the releases are delivered with the timestamp at which the
loss is detected, in the order of Rule 4.14. Events of the other half
that were detected before the loss but arrive after it are discarded.
When the link is restored, the other half's keys whose switches are
closed produce no input event until they have been seen open, as at the
start of a run (Rule 4.16).

*Consequences:* a roll across the two halves is ordered as precisely as
a roll on one half. A short stall makes events late; only a stall longer
than the link timeout counts as a loss. A broken link never leaves a
key stuck, and presses and releases still alternate for every key (Rule
3.4): a release that was on its way when the link was lost is discarded,
since its key has already been released. Keys of the host half and the
shared state are not affected by the loss.

### Rule 4.20: Delivery of report changes

While the host is connected and not suspended, the report changes
committed at the boundary (Rule 3.15) are delivered to the host in the
order they were committed, each as a separate delivered report: none is
merged with another and none is dropped, except as Rules 4.22 and 4.23
(below) state. A report change is never delivered before physical time
equal to its timestamp. The host connection may declare a minimum
interval between delivered reports. A report change is delivered no
later than *L_out* after the latest of its timestamp, the delivery of
the previous report, and that delivery plus the minimum interval. The
compiler shows *L_out* in the build report; it is at least *L*.

*Consequences:* a tap — a report with an item followed at the same
timestamp by one without it — reaches the host as two reports, so it is
never lost by merging. Hosts that miss very short taps are accommodated
by the minimum interval, which delays delivery but changes neither the
reports nor their order, so no behavior and no test vector of the
behavior layer depends on the host.

### Rule 4.21: Host connection and suspend

"Connected" and "suspended" here describe the actual state of the host
connection. Suspension is reported to the behavior layer by the host
events `suspend` and `resume` (Rule 4.24, below); connection is not
reported, and the moment of a connection is the physical time at which
the host half detects it, within *P*, like a host event's timestamp. Report changes committed while the host is not connected, or
while it is suspended, are not delivered, and are not delivered later
either. When the host connects or resumes, the current keyboard report
and then the current consumer report are delivered, once each, even if
they are empty, and limited by Rule 4.22 (below); "current" means after
every input event and timer with the timestamp of the `resume` event
(or of the connection) has been processed. If the host connection
declares remote wakeup (`remote_wakeup: true`, Rule 11.20), a report change committed while the host is
suspended asks the host to resume, and is itself not delivered.

*Consequences:* what is typed while the keyboard is unplugged is lost,
as with any keyboard, and is not typed all at once when it is plugged
in. After connecting or resuming, the host's idea of which keys are held
matches the keyboard's, including any change that behaviors made in
reaction to `resume`.

### Rule 4.22: Report capacity

The host connection's report capacity limits how many host keys a
delivered keyboard report contains, and how many consumer controls a
delivered consumer report contains; modifiers are not limited. The
capacity is declared with the host connection (`capacity: 6`, Rule
11.20) as a positive integer, a capacity of 0 being an error since
nothing could be delivered; by default it is unlimited (*N-key
rollover*), and it becomes six host keys while the boot protocol is
chosen (below), which some computers use before an operating system
starts. When a committed report has more items than the
capacity, the delivered report contains those that entered the report
earliest, up to the capacity; an item that was removed and added back
(Rule 3.16) entered when it was added back. A delivered report that
would not differ from the previous one is not delivered.

The host chooses between the boot protocol and the report protocol by
**protocol events**, `protocol boot` and `protocol report`, whose
timestamp is the physical time at which the host half receives them,
within *P*, as for host events (Rule 4.12). They are not input events
(Rule 3.4): no behavior receives them, and no program can read the
protocol, since it changes no committed output. A connection starts in
the report protocol (Rule 4.21). The protocol events of a timestamp
apply before its input events. When the protocol changes while the host
is connected and not suspended, delivery starts over as when the output
backlog overflows (Rule 4.23): the report changes waiting to be
delivered, those of that timestamp included, are discarded, and the
current keyboard report and then the current consumer report are
delivered under the new capacity, once each, where "current" means
after every input event and timer of that timestamp has been processed.
Otherwise nothing is delivered.

*Reading:* items over the limit wait; as earlier ones leave, waiting
items join in the order they entered.

*Consequences:* with six host keys and a seventh held, the seventh is
typed as soon as one of the first six is released. A host key claimed
and released while it is waiting never reaches the host; this, Rule 4.21
and Rule 4.23 are the only cases in which a committed report change has
no counterpart at the host. Held keys are never reported as released by
the limit, which would happen if the newest items were kept instead.
The committed output, and so the meaning of the program, does not depend
on the capacity. A computer that starts in the boot protocol before its
operating system and then switches to the report protocol gets every
held key once it switches (TV 4.43). Consumer controls have no boot
format, and a host in the boot protocol, such as a computer before its
operating system starts, normally reads no consumer report at all; the
boot protocol leaves their capacity as declared.

### Rule 4.23: Output backlog

Report changes waiting to be delivered are held in a queue whose
capacity the compiler derives from the largest number of report changes
the program can commit in a burst (Rule 7.23). The compiler shows the
delivery rate *R* in the build report (Rule 7.24), and reports programs
that can commit report changes faster than *R* for a sustained time
(Rule 7.23 defines this and its verdict). If the queue is full when a report
change is committed, the queued report changes are discarded, and the
current keyboard report and then the current consumer report are
delivered as if the host had just connected (Rule 4.21).

*Consequences:* a burst (Rule 7.23) never fills an empty queue. Report
changes committed faster than *R* for long enough can fill it, whether
a timer paces them (TV 4.30) or input does, such as a macro pressed
again before its taps are delivered; human typing alone stays far below
the rate of a USB host connection. So can a timer-paced loop catching
up after a long deferral (Rule 5.8), which commits the iterations it
missed at one timestamp (Rule 7.23). If the queue fills, intermediate
taps may be lost, but the host
always ends up with the correct set of held keys: no key is left stuck,
which would happen if the newest changes were dropped (a dropped release
leaves its key held at the host), and the keyboard never stops
responding. An overflow discards everything queued, including report
changes of the same timestamp committed before the one that
overflowed: a tap-hold decided as a tap, whose decision lets a
timer-paced loop behind it catch up far enough to overflow, can
therefore lose that tap (#111).

### Rule 4.24: Host state

Host state consists of one `Bool` for each host LED (Rule 7.3's
`HostLed`: `host.num_lock` for `Num`, `host.caps_lock` for `Caps`,
`host.scroll_lock` for `Scroll`, `host.compose` for `Compose`,
`host.kana` for `Kana`) and `host.suspended`. All are false at the start of a run. Processing a host
event (Rule 3.4) first updates host state — `led l on` and `led l off`
set *l*'s value, `suspend` and `resume` set `host.suspended` — and then
delivers the event to behaviors (ch. 5). No program can write host state.
Behaviors read it like shared state, as an effect (ch. 6). The keymap
does not read host state (Rule 3.8 takes shared state only).

*Consequences:* a behavior that needs to know whether Caps Lock is on
can ask, instead of tracking host events itself, and indicator bindings
(Rule 4.25, below) can show host state directly. Host events still
produce no output by themselves (Rule 3.5).

### Rule 4.25: Indicators and their bindings

An indicator is declared by a name, which belongs to the keyboard's
keyset (Rule 10.6), and is wired in the hardware layer by a pin and
whether it is lit when the pin is driven low or high. In the behavior
layer, each indicator has exactly one binding: an expression of type
`Bool` over shared state and host state that calls no behavior and
performs no effect. Bindings are evaluated each time processing finishes
a timestamp: when every input event and timer with that timestamp has
been processed (at timestamp 0, also the activation of resident
behaviors, Rule 3.10). Each indicator whose value differs from the last
one output produces an *indicator change*, an output event with that
timestamp, after the report changes of that timestamp and in the order
the indicators are declared. Before the first output of a run, every
indicator counts as off. An indicator change takes effect on the LED by
physical time *t* + *L*, where *t* is its timestamp.

*Reading:* an indicator shows a fact about the state, written once as an
expression. The state can change several times at one timestamp; only
the value once that timestamp is finished counts, so an indicator never
flickers within a timestamp.

*Consequences:* the common cases are one line each: a Caps Lock light
(`host.caps_lock`), a layer light (`lower || raise`). Since an indicator
has a single binding, two behaviors cannot fight over one LED; when one
LED should show several things, the binding states their priority. A
flash or blink is a behavior that changes a state variable on a timer,
with the indicator bound to that variable; the binding itself stays a
pure expression, so time is handled only by behaviors. Like the keymap
(Rule 3.8), a binding is a declaration of the behavior layer that is not
a behavior: it derives an output from state, the way reports are derived
from claims (Rule 3.14), so it needs no semantics of its own; reading
state in a binding is not an effect, because no behavior performs it.
Indicator changes are output events, part of the observable output
(ch. 3), and test vectors check them; they are not ordered against
delivered reports.

## Examples

Board, connector and MCU names in the examples are placeholders, not
products.

**A small macropad.** Four direct-pin keys on a controller board, an
encoder with a push switch, and one indicator.

```
hardware Pad {
  board: VirtualBoard;                     // from a board library (Rule 10.10)

  keys {
    K0 = direct(D2, active: Low);
    K1 = direct(D3, active: Low);
    K2 = direct(D4, active: Low);
    K3 = direct(D5, active: Low);
    KE = direct(D8, active: Low);       // the encoder's push switch
  };
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);
  indicator CapsInd = led(D9, lit: High);

  layout {
    K0 K1 KE;
    K2 K3 _;
  };

  debounce: debounce(press: eager(5ms), release: eager(5ms));
  host: usb();
}

bind CapsInd = host.caps_lock;          // behavior layer (Rule 4.25)
```

**A keyboard written against a connector.** The same declarations work
with any board that implements `FootprintX`; swapping a USB-only
controller for a wireless one changes only the `board:` line.

```
hardware PadX {
  board: AnyBoardWith(FootprintX);
  keys {
    K0 = direct(FootprintX.p3, active: Low);
    …
  };
}
```

**A matrix with a grid shorthand, and an extra direct-pin key.** The grid
assigns key names to row and column crossings; it means exactly the same
as writing `K00 = Mx(R0, C0)`, `K01 = Mx(R0, C1)`, … for each key.

```
// R0, R1, C0, C1, C2 stand for pin references
matrix Mx = matrix(rows: [R0, R1], cols: [C0, C1, C2], diodes: ColToRow);
keys {
  Mx {
    K00 K01 K02;
    K10 K11 K12;
  };
  Kx = direct(D9, active: Low);
};
```

**A split keyboard.** Pin names repeat across halves without conflict;
there are no offsets.

```
halves {
  LeftHalf:  VirtualBoard;
  RightHalf: VirtualBoard;
  link: serial(LeftHalf.D1, RightHalf.D1);
  host_half: detected(by: usb_power(D0));
  handedness: pin(D5, low: LeftHalf, high: RightHalf);
};
keys {
  LA = direct(LeftHalf.D2,  active: Low);
  RA = direct(RightHalf.D2, active: Low);
};
```

**A layer light with priority.** One LED shows Caps Lock when it is on,
and otherwise whether the `lower` layer is active (`lower` is shared
state, ch. 3).

```
bind StatusInd = host.caps_lock || lower;
```

**A flash on an event.** A behavior sets `flash` for 100 ms when a combo
fires; the indicator follows `flash`. (`match await` is ch. 5
vocabulary; the standard library may provide this as a ready-made
behavior, ch. 9.)

```
state flash: Bool = false;
behavior signal() {
  flash := true;
  match await {
    after(100ms) => ();
    press(self)  => take;   // pressed again within 100 ms (Rule 5.14)
  };
  flash := false;
}
bind ComboInd = flash;
```

## Negative examples

Each is rejected (or, for the on-board part, warned about); see TV
4.2–4.16, TV 4.35, TV 4.36 and TV 4.42.

- A pin used for a key and for an indicator.
- A pin that the MCU does not have, or one reserved for USB.
- One MCU pin used under its printed name and under a connector position.
- Two keys with the same name, or the same wiring.
- A matrix key between two row pins.
- Two keys at one crossing of a duplex matrix facing the same way.
- A round-robin key from a pin to itself, or a key on the interrupt pin.
- The only layout of a keyboard leaves out a key, or lists one twice.
- Two layouts with the same name, or a layout without a name next to another.
- An encoder with resolution 3.
- A delivery bound smaller than the compiler computed.
- A split keyboard that detects its host half without saying how.
- An indicator binding that reads undeclared state, or calls a behavior.

## Test vectors

**Static vectors** give a hardware layer, or the parts of one, and a
verdict. Unless stated, the board is `VirtualBoard`, whose MCU is `Virtual`
(Rule 10.10: pins `P0`–`P29`, of which `P24` and `P25` are reserved for
USB), and whose printed names
`D0`–`D20` map to `P0`–`P20`; the board wires an on-board LED to `P21`.

**Dynamic vectors** are read as the [Notation guide](02-notation.md#test-vectors) says. Unless a setup says
otherwise, `tap_or_hold` with three arguments is the simple tap-hold of
ch. 5's Examples. Vectors about the contract use the [vector
notation](02-notation.md#vector-notation): `physical` nodes for what
happens at the switches and on the link, `arrives=` for when the
boundary hands an event over, `start` for the state before the run,
`delivered` nodes for what the host receives, and `either` where more
than one outcome is allowed. In a timeline with `physical` nodes, the
inputs of the `at` nodes are what the boundary delivers to the behavior
layer, in order. The text below a block says why the outcome follows,
and which outcomes are allowed where there are several.

Unless stated, the vectors assume a scan period of 1 ms, eager debounce of
5 ms, clocks with no error (so a timestamp equals the physical time of
the scan that saw the change) and *L* = 1 ms.

### TV 4.1 — A small macropad *(static)*

The first example above.

Expected: **accepted**. Follows from: Rules 4.2, 4.3, 4.4, 4.5, 4.8,
4.9, 4.11, 4.25.

### TV 4.2 — One pin, two uses *(static)*

```
keys { K0 = direct(D2, active: Low); };
indicator I0 = led(D2, lit: High);
```

Expected: **error** — pin `P2` is used by key `K0` and by indicator `I0`.
Follows from: Rule 4.3.

### TV 4.3 — A pin the MCU does not have, and a reserved pin *(static)*

```
keys {
  K0 = direct(P31, active: Low);
  K1 = direct(P24, active: Low);
};
```

Expected: **error** (each key) — the MCU has no pin `P31`; `P24` is
reserved for USB. Follows from: Rule 4.3.

### TV 4.4 — Two names for one pin *(static)*

`VirtualBoard` prints the name `D3` on its MCU pin `P3`, and implements
`FootprintX`, whose position `p3` it also maps to `P3`. A board's printed
name and a connector position are both pin references (Rule 4.2).

```
keys {
  K0 = direct(D3, active: Low);
  K1 = direct(FootprintX.p3, active: Low);
};
```

Expected: **error** — `D3` and `FootprintX.p3` both resolve to `P3`.
Follows from: Rules 4.2, 4.3.

### TV 4.5 — A connector the board does not implement *(static)*

```
keys { K0 = direct(FootprintY.p3, active: Low); };
```

Expected: **error** — `VirtualBoard` does not implement `FootprintY`.
Follows from: Rule 4.2.

### TV 4.6 — A key on a pin wired to an on-board part *(static)*

```
keys { K0 = direct(P21, active: Low); };
```

Expected: **warning** — `P21` drives the board's on-board LED. Follows
from: Rules 4.1, 4.3. (Using `P21` for an indicator is accepted without a
warning.)

### TV 4.7 — Duplicate names and duplicate wiring *(static)*

```
matrix Mx = matrix(rows: [D0, D1], cols: [D2, D3], diodes: ColToRow);
keys {
  K0 = Mx(D0, D2);
  K0 = Mx(D1, D3);
  K1 = Mx(D0, D2);
};
```

Expected: **error** — `K0` is declared twice; the first `K0` and `K1`
have the same wiring. Follows from: Rule 4.4.

### TV 4.8 — A matrix key between two row pins *(static)*

```
matrix Mx = matrix(rows: [D0, D1], cols: [D2, D3], diodes: ColToRow);
keys { K0 = Mx(D0, D1); };
```

Expected: **error** — `D0` and `D1` are both row pins. Follows from:
Rule 4.6.

### TV 4.9 — Duplex matrix *(static)*

```
matrix Mx = matrix(rows: [D0], cols: [D2], diodes: PerKey);
keys {
  K0 = Mx(D0, D2, RowToCol);
  K1 = Mx(D0, D2, ColToRow);
};
```

Expected: **accepted** (two keys at one crossing, facing opposite ways).
Changing `K1` to `RowToCol` gives an **error**: two keys at one
crossing facing the same way. Follows from: Rules 4.4, 4.6.

### TV 4.10 — Round-robin wiring *(static)*

```
round_robin RR = round_robin(pins: [D0, D1, D2], interrupt: D3);
keys {
  K0 = RR(drive: D0, read: D1);
  K1 = RR(drive: D1, read: D0);
  K2 = RR(drive: D2, read: D2);
  K3 = RR(drive: D0, read: D3);
};
```

Expected: `K0` and `K1` are **accepted** (opposite pairs are different
wiring); `K2` is an **error** (a pin paired with itself); `K3` is an
**error** (`D3` is the interrupt pin and is not a pin of the matrix).
Follows from: Rules 4.3, 4.4, 4.7.

### TV 4.11 — The only layout misses a key *(static)*

```
keys { K0 = …; K1 = …; K2 = …; };
layout {
  K0 K1 _;
  K1 K9;
};
```

Expected: **error** — row 2 lists `K1` a second time and names `K9`,
which is not a physical key; `K2` appears nowhere in the keyboard's only
layout. (Rows of different lengths are allowed.) Follows from: Rule 4.8.

### TV 4.12 — Encoder resolution *(static)*

```
encoder E0 = encoder(a: D6, b: D7, resolution: 3);
```

Expected: **error** — the resolution must be 1, 2 or 4. Follows from:
Rule 4.9.

### TV 4.13 — Delivery bound below the computed one *(static)*

The compiler computes *L* = 6 ms for the declarations.

```
latency: 2ms;
```

Expected: **error** — the declared *L* is smaller than 6 ms. Declaring
`latency: 20ms` is accepted. Follows from: Rule 4.13.

### TV 4.14 — Split keyboard *(static)*

```
halves {
  LeftHalf: VirtualBoard;  RightHalf: VirtualBoard;
  link: serial(LeftHalf.D1, RightHalf.D1);
  host_half: detected();
};
keys {
  LA = direct(LeftHalf.D2,  active: Low);
  RA = direct(RightHalf.D2, active: Low);
};
```

Expected: **error** — the host half is detected but no method is
declared. With `host_half: detected(by: usb_power(D0));`, **accepted**:
`LeftHalf.D2` and `RightHalf.D2` are different pins. Follows from: Rules 4.3,
4.10.

### TV 4.15 — Indicator binding reads undeclared state *(static)*

```
bind I0 = raise;
```

with no shared state `raise` declared.

Expected: **error** — `raise` is not declared. Follows from: Rule 4.25.

### TV 4.16 — Indicator binding calls a behavior *(static)*

```
bind I0 = signal();
```

Expected: **error** — a binding calls no behavior and performs no
effect. Follows from: Rule 4.25.

### TV 4.17 — An extra direct-pin key next to a matrix *(static)*

The third example above (matrix `Mx` with grid shorthand, and `Kx`).

Expected: **accepted**. Follows from: Rules 4.3, 4.4, 4.5, 4.6.

### TV 4.18 — Deferred debounce does not shift timestamps *(dynamic)*

Setup: presses debounced deferred, 5 ms; releases eager. *L* = 6 ms.
`K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms)` (released before
*term*, it taps).

```kdl
physical 0 { closes K0 }
at 0 { press K0 arrives=5 }   // confirmed at 5, stamped 0
physical 198 { opens K0 }
at 198 {
    release K0
    expect { kb A; kb }
}
```

Follows from: Rules 4.11, 4.12, 4.13. (The release arrived at 198, before
the timer due at 200 could be processed; by the semantics the key was
held for 198 ms.)

### TV 4.19 — A timeout waits for the delivery bound *(dynamic)*

Setup: as TV 4.18, but the key is held: `tap_or_hold` becomes its *hold*
once *term* has passed with the key still held, and claims it until the
key is released.

```kdl
physical 0 { closes K0 }
at 0 { press K0 arrives=5 }
at 200 { expect { kb LShift } }   // the timer, processed by physical 206
physical 300 { opens K0 }
at 300 {
    release K0
    expect { kb }
}
```

Follows from: Rules 4.12, 4.13. (The timer is processed once no earlier
release can still arrive, and by physical 206 at the latest; the hold is
committed with timestamp 200.)

### TV 4.20 — A roll within one scan reads as release first *(dynamic)*

Setup: `K1` is declared before `K0`.
`K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide:
hold_on_other_press)`, the standard library's (Rule 9.6), which holds as
soon as another key is pressed; `K1 => B`. Physically, K1 closes 0.3 ms
before K0 opens, within one scan period.

```kdl
physical 0 { closes K0 }
at 0 { press K0 }
physical 120.3 { closes K1 }
physical 120.6 { opens K0 }
at 121 {   // both changes seen by the scan at 121
    release K0
    press K1
    expect { kb A; kb; kb B }
}
physical 180 { opens K1 }
at 180 {
    release K1
    expect { kb }
}
```

Follows from: Rules 4.12, 4.14 (releases first, regardless of declaration
order). (Physically K1 closed first, but both changes were seen by the
scan at 121; at the boundary K0's release comes first, so K0 is a tap.)

This vector pins down why releases come before presses at one timestamp:
a fast roll from one key to the next often falls within one scan, and the
typist means "tap, then the next key". Were the press first, K1 would be
pressed while K0 is held, and this tap-or-hold behavior would choose
hold, giving Shift+B instead. The setup declares K1 first to show that declaration order
does not override this.

### TV 4.21 — Same-timestamp order *(dynamic)*

Setup: keys declared in the order `K0`, `K1`; `K0 => A`, `K1 => B`,
`E0.cw => VolumeUp`. All of the following are seen by one scan at 10 ms,
after `K0` was pressed at 0; the host sends `led Caps on` at 10 ms.

```kdl
at 0 {
    press K0
    expect { kb A }
}
at 10 {   // in the order the boundary delivers them
    led Caps on
    release K0
    step E0 cw
    press K1
    expect { kb; cc VolumeUp; cc; kb B }
}
```

Follows from: Rules 3.9, 4.14. (Host event, releases, steps, presses.)

### TV 4.22 — Two steps in one scan *(dynamic)*

Setup: `E0.cw => VolumeUp`. The encoder turns two detents clockwise
between two scans.

```kdl
at 20 {
    step E0 cw
    step E0 cw
    expect { cc VolumeUp; cc; cc VolumeUp; cc }
}
```

Follows from: Rules 4.14, 4.15.

### TV 4.23 — Missed encoder changes never reverse *(dynamic)*

Setup: `E0.cw => VolumeUp`, `E0.ccw => VolumeDown`. The encoder is turned
clockwise faster than it is read; between two scans the phases change by
two positions, so the direction cannot be told.

```kdl
physical 9 { detent E0 cw }   // turned from 0, every change read
at 9 {
    step E0 cw
    expect { cc VolumeUp; cc }
}
physical 12 { skips E0 }   // between 10 and 12: no step, and no VolumeDown
```

Follows from: Rule 4.15. (A step may be lost; no `VolumeDown` appears.)

### TV 4.24 — A late event is re-stamped *(dynamic)*

Setup: split keyboard, *L* = 10 ms, link timeout 100 ms. `RA` is on the
other half; `K0` is on the host half. `RA => A`, `K0 => B`. The link
stalls for 30 ms.

```kdl
physical 0 { closes RA }
at 0 {
    press RA arrives=4
    expect { kb A }
}
physical 50 {
    link stalls
    opens RA
}
physical 60 { closes K0 }
at 60 {
    press K0
    expect { kb A B }
}
at 70 {   // late: arrives at 80, stamped 80 − L
    release RA arrives=80
    expect { kb B }
}
physical 80 { link recovers }
physical 100 { opens K0 }
at 100 {
    release K0
    expect { kb }
}
```

Follows from: Rules 4.13, 4.19. (When the release arrives at 80, the
latest timestamp processed is 60, so it is stamped 80 − *L* = 70, after
the press of K0: later than its physical order, but never stuck.)

### TV 4.25 — A key held at the start of a run *(dynamic)*

Setup: `K0 => A`, `K1 => B`. The keyboard wakes from deep sleep because
K0 is pressed; the run starts with K0 closed.

```kdl
start { closed K0 }   // K0 woke the keyboard from deep sleep
physical 30 { closes K1 }
at 30 {
    press K1
    expect { kb B }
}
physical 40 { opens K1 }
at 40 {
    release K1
    expect { kb }
}
physical 60 { opens K0 }   // seen open: no input event
physical 100 { closes K0 }
at 100 {
    press K0
    expect { kb A }
}
physical 150 { opens K0 }
at 150 {
    release K0
    expect { kb }
}
```

Follows from: Rules 4.16, 4.18.

### TV 4.26 — Losing the link releases the other half's keys *(dynamic)*

Setup: `RA => LShift` on the other half; `K0 => A` on the host half.

```kdl
physical 0 { closes RA }
at 0 {
    press RA
    expect { kb LShift }
}
physical 50 { link lost }
at 50 {
    release RA   // made up for the loss
    expect { kb }
}
physical 60 { closes K0 }
at 60 {
    press K0
    expect { kb A }
}
physical 70 { opens K0 }
at 70 {
    release K0
    expect { kb }
}
physical 100 { link restored }   // RA still closed: no input event
physical 130 { opens RA }
physical 200 { closes RA }
at 200 {
    press RA
    expect { kb LShift }
}
```

Follows from: Rules 4.16, 4.19.

### TV 4.27 — A tap with a minimum interval *(dynamic)*

Setup: `E0.cw => VolumeUp`; the host connection declares a minimum
interval of 10 ms between delivered reports. Assume *L_out* = 1 ms.

```kdl
at 0 {
    step E0 cw
    expect { cc VolumeUp; cc }
    delivered from=0 to=1 { cc VolumeUp }   // at d
    delivered gap_from=10 gap_to=11 { cc }   // from d + 10 to d + 11
}
```

Follows from: Rule 4.20. (Two reports, in order; only delivery is
delayed.)

### TV 4.28 — Unplugged, then plugged in *(dynamic)*

Setup: `K0 => A`, `K1 => LShift`. The host is not connected until 100 ms.

```kdl
start { disconnected }
at 0 {
    press K0
    expect { kb A }
    delivered
}
at 50 {
    release K0
    expect { kb }
    delivered
}
at 60 {
    press K1
    expect { kb LShift }
    delivered
}
at 100 {
    connect
    delivered { kb LShift; cc }
}
at 150 {
    release K1
    expect { kb }
}
```

Follows from: Rule 4.21. (`A` is never typed; the host learns that Shift
is held.)

### TV 4.29 — Report capacity *(dynamic)*

Setup: the host chose the boot protocol (Rule 4.22) before the run, so
the capacity is six host keys.
Keys `KA`…`KG` output `A`…`G`.

```kdl
start { protocol boot }
at 0 {
    press KA
    expect { kb A }
}
at 10 {
    press KB
    expect { kb A B }
}
at 20 {
    press KC
    expect { kb A B C }
}
at 30 {
    press KD
    expect { kb A B C D }
}
at 40 {
    press KE
    expect { kb A B C D E }
}
at 50 {
    press KF
    expect { kb A B C D E F }
}
at 60 {
    press KG
    expect { kb A B C D E F G }
    delivered
}
at 70 {
    release KG
    expect { kb A B C D E F }
    delivered
}
at 80 {
    press KG
    expect { kb A B C D E F G }
    delivered
}
at 90 {
    release KC
    expect { kb A B D E F G }   // delivered as committed: G joins
}
```

Follows from: Rules 3.15, 4.22. (The tap of `G` at 60–70 never reaches
the host; the `G` held from 80 joins at 90.)

### TV 4.30 — Output backlog overflow *(dynamic)*

Setup: a program the compiler warned about (Rule 4.23): K0 is a behavior
that taps `A` every 0.5 ms while its key is held, and ends its claims when
it is released. The host connection delivers 1000 reports per second; the
queue is smaller than the number of report changes committed while K0 is
held.

```kdl
at 0 {
    press K0
    expect { kb A; kb }
}
at 0.5 { expect { kb A; kb } }
at 1 { expect { kb A; kb } }
at 1.5 { expect { kb A; kb } }
at 2 { expect { kb A; kb } }
at 2.5 { expect { kb A; kb } }
at 3 { expect { kb A; kb } }
at 3.5 { expect { kb A; kb } }
at 4 { expect { kb A; kb } }
at 4.5 { expect { kb A; kb } }
at 5 { expect { kb A; kb } }
at 5.5 { expect { kb A; kb } }
at 6 { expect { kb A; kb } }
at 6.5 { expect { kb A; kb } }
at 7 { expect { kb A; kb } }
at 7.5 { expect { kb A; kb } }
at 8 { expect { kb A; kb } }
at 8.5 { expect { kb A; kb } }
at 9 { expect { kb A; kb } }
at 9.5 { expect { kb A; kb } }
at 10 { expect { kb A; kb } }
at 10.5 { expect { kb A; kb } }
at 11 { expect { kb A; kb } }
at 11.5 { expect { kb A; kb } }
at 12 { expect { kb A; kb } }
at 12.5 { expect { kb A; kb } }
at 13 { expect { kb A; kb } }
at 13.5 { expect { kb A; kb } }
at 14 { expect { kb A; kb } }
at 14.5 { expect { kb A; kb } }
at 15 { expect { kb A; kb } }
at 15.5 { expect { kb A; kb } }
at 16 { expect { kb A; kb } }
at 16.5 { expect { kb A; kb } }
at 17 { expect { kb A; kb } }
at 17.5 { expect { kb A; kb } }
at 18 { expect { kb A; kb } }
at 18.5 { expect { kb A; kb } }
at 19 { expect { kb A; kb } }
at 19.5 { expect { kb A; kb } }
at 20 { expect { kb A; kb } }
at 20.5 { expect { kb A; kb } }
at 21 { expect { kb A; kb } }
at 21.5 { expect { kb A; kb } }
at 22 { expect { kb A; kb } }
at 22.5 { expect { kb A; kb } }
at 23 { expect { kb A; kb } }
at 23.5 { expect { kb A; kb } }
at 24 { expect { kb A; kb } }
at 24.5 { expect { kb A; kb } }
at 25 { expect { kb A; kb } }
at 25.5 { expect { kb A; kb } }
at 26 { expect { kb A; kb } }
at 26.5 { expect { kb A; kb } }
at 27 { expect { kb A; kb } }
at 27.5 { expect { kb A; kb } }
at 28 { expect { kb A; kb } }
at 28.5 { expect { kb A; kb } }
at 29 { expect { kb A; kb } }
at 29.5 { expect { kb A; kb } }
at 30 { expect { kb A; kb } }
at 30.5 { expect { kb A; kb } }
at 31 { expect { kb A; kb } }
at 31.5 { expect { kb A; kb } }
at 32 { expect { kb A; kb } }
at 32.5 { expect { kb A; kb } }
at 33 { expect { kb A; kb } }
at 33.5 { expect { kb A; kb } }
at 34 { expect { kb A; kb } }
at 34.5 { expect { kb A; kb } }
at 35 { expect { kb A; kb } }
at 35.5 { expect { kb A; kb } }
at 36 { expect { kb A; kb } }
at 36.5 { expect { kb A; kb } }
at 37 { expect { kb A; kb } }
at 37.5 { expect { kb A; kb } }
at 38 { expect { kb A; kb } }
at 38.5 { expect { kb A; kb } }
at 39 { expect { kb A; kb } }
at 39.5 { expect { kb A; kb } }
at 40 { expect { kb A; kb } }
at 40.2 { release K0 }   // the last committed report is kb
```

The block gives the committed outputs. Expected of the delivered reports
(properties, since how often the queue overflows depends on delivery
timing): they are delivered in order;
whenever the queue overflows, its contents are replaced by the current
keyboard report and the current consumer report; and the last delivered
keyboard report is the empty report `kb`, so the host does not see `A`
held after K0 is released. Follows from: Rules 4.20, 4.23.

### TV 4.31 — Indicator follows host state *(dynamic)*

Setup: `bind CapsInd = host.caps_lock`; `K0 => CapsLock`.

```kdl
at 0 {
    press K0
    expect { kb CapsLock }
}
at 10 {
    release K0
    expect { kb }
}
at 12 {
    led Caps on
    expect { ind CapsInd on }
}
at 100 {
    press K0
    expect { kb CapsLock }
}
at 110 {
    release K0
    expect { kb }
}
at 112 {
    led Caps off
    expect { ind CapsInd off }
}
```

Follows from: Rules 3.5, 4.24, 4.25. (The indicator follows the host's
report of its state, not the key.)

### TV 4.32 — Indicator for a layer, with no flicker *(dynamic)*

Setup: `state lower: Bool = false;`, `bind LowerInd = lower;`. When
activated, K1's behavior sets `lower` to true; K2's sets `lower` to
false and then to true at once; K3's sets `lower` to false. Each then
finishes.

```kdl
at 0 {
    press K1
    expect { ind LowerInd on }
}
at 10 { release K1 }
at 50 { press K2 }
at 60 { release K2 }
at 100 {
    press K3
    expect { ind LowerInd off }
}
at 110 { release K3 }
```

Follows from: Rule 4.25. (At 50, `lower` changes twice while one event is
processed and ends where it started, so no indicator change is output.)

### TV 4.33 — No input *(dynamic)*

Setup: the small macropad of TV 4.1, `bind CapsInd = host.caps_lock`, no
resident behaviors.

```kdl
// no input, no output
```

Follows from: Rules 4.24 (host state starts false), 4.25 (indicators
count as off), 3.15. (An indicator bound to `!host.caps_lock` would
output `ind CapsInd on` at the start of the run, after the start-up
processing at timestamp 0.)

### TV 4.34 — No flicker across events at one timestamp *(dynamic)*

Setup: `state lower: Bool = false;`, `bind LowerInd = lower;`,
`K1 => hold_lower()` and `K3 => hold_lower()`, where `hold_lower` is
ch. 3's first example (`lower` is true while its key is held). At 100 ms
one scan sees K1 released and K3 pressed.

```kdl
at 0 {
    press K1
    expect { ind LowerInd on }
}
at 100 {
    release K1
    press K3
}
at 150 {
    release K3
    expect { ind LowerInd off }
}
```

Follows from: Rules 4.14, 4.25. (`lower` is false after the release and
true again after the press; bindings are evaluated once timestamp 100 is
finished, when `lower` is true as before.)

### TV 4.35 — Indicator without a binding, or with two *(static)*

The hardware layer declares indicators `I0` and `I1`; the behavior layer
has `bind I1 = lower` twice and no binding for `I0`.

Expected: **error** — `I0` has no binding; `I1` has two. Follows from:
Rule 4.25.

### TV 4.36 — A connector position that is not general-purpose *(static)*

`FootprintX` declares position `vcc` as power.

```
keys { K0 = direct(FootprintX.vcc, active: Low); };
```

Expected: **error** — `vcc` is not a general-purpose position. Follows
from: Rule 4.2.

### TV 4.37 — Arriving exactly at the delivery bound, and just after *(dynamic)*

Setup: split keyboard, *L* = 10 ms, link timeout 100 ms. `RA` is on the
other half; `RA => A`. Nothing else happens.

```kdl
physical 0 { closes RA }
at 0 {
    press RA arrives=10   // at 0 + L: not late
    expect { kb A }
}
physical 50 { opens RA }
at 50.5 {   // late: arrives at 60.5, stamped 60.5 − L
    release RA arrives=60.5
    expect { kb }
}
```

Follows from: Rules 4.13, 4.19. (The press arrives at exactly 0 + *L*, so
it is not late and keeps its timestamp. The release arrives 0.5 ms after
50 + *L*, so it is late and is re-stamped 60.5 − *L* = 50.5.)

### TV 4.38 — A late event after an event processed early *(dynamic)*

Setup: split keyboard, *L* = 10 ms, link timeout 100 ms. `RA => A` on
the other half, `K0 => B` on the host half. RA's press is delayed on the
link.

```kdl
physical 0 { closes RA }   // the link delays it
physical 25 { closes K0 }
either {
    outcome {   // K0's press is processed before RA's arrives
        at 25 {
            press K0
            expect { kb B }
        }
        at 25.001 {
            press RA arrives=30
            expect { kb B A }
        }
    }
    outcome {
        at 20 {
            press RA arrives=30
            expect { kb A }
        }
        at 25 {
            press K0
            expect { kb A B }
        }
    }
}
```

Expected: one of the two outcomes of the block. The press of RA is late (it arrives after 0 + *L*) and is
re-stamped to the later of 30 − *L* = 20 and 1 µs after the latest
timestamp already processed. If the runtime has already processed K0's
press (it may, once it knows that nothing earlier is still on its way),
RA's press gets timestamp 25.001 and comes after it; otherwise it gets
20 and comes before it. Both outcomes keep the boundary sequence in timestamp order; which
one occurs depends on timing that the contract does not fix, because the
event was late. Follows from: Rule 4.13.

### TV 4.39 — Idle scanning without an interrupt *(dynamic)*

Setup: a round-robin matrix without an interrupt pin; the power setting
starts idle scanning after 1 s without activity, scanning every 20 ms
(at multiples of 20 ms) while idle, so *P_idle* = 20 ms. `K0 => A`.

```kdl
// no switch active from 0; idle scanning from 1000
physical 2005 { closes K0 }
at 2020 {   // seen by the idle scan at 2020
    press K0
    expect { kb A }
}
physical 2100 { opens K0 }
at 2100 {
    release K0
    expect { kb }
}
// idle scanning again from 3100
physical 3105 { closes K0 }
physical 3112 { opens K0 }   // between two idle scans: missed
```

Follows from: Rule 4.17. (The first press after idling is seen by the
idle scan at 2020, within *P_idle*; afterwards scanning is active again.
The tap from 3105 to 3112 falls between two idle scans and is missed.)

### TV 4.40 — A stall becomes a loss; the stale release is discarded *(dynamic)*

Setup: split keyboard, *L* = 10 ms, link timeout 100 ms. `RA => LShift`
on the other half.

```kdl
physical 0 { closes RA }
at 0 {
    press RA
    expect { kb LShift }
}
physical 50 {
    link stalls
    opens RA
}
physical 150 { link lost }
at 150 {
    release RA   // made up for the loss
    expect { kb }
}
physical 170 {
    link restored
    discarded release RA   // RA's release from 50
}
```

Follows from: Rule 4.19. (The made-up release at 150 already released
RA; the stale one would be a second release in a row.)

### TV 4.41 — Resuming delivers the current reports *(dynamic)*

Setup: `K0 => LShift`; no remote wakeup.

```kdl
at 0 {
    press K0
    expect { kb LShift }
}
at 10 { suspend }
at 20 {
    release K0
    expect { kb }
    delivered
}
at 50 {
    resume
    delivered { kb; cc }
}
```

Follows from: Rules 4.21, 4.24. (The release committed while the host was
suspended is not delivered, but the reports delivered on resume tell the
host that Shift is no longer held.)

### TV 4.42 — Layout names *(static)*

```
keys { K0 = …; K1 = …; };
layout { K0 K1; };
layout split { K0 _ K1; };
```

Expected: **error** — the first layout has no name, but the keyboard
declares two layouts. With the first written `layout wide { K0 K1; }`,
the keyboard is accepted; with it written `layout split { K0 K1; }`, it
is an error, since two layouts are named `split`. With the second
layout removed, the unnamed first one is accepted. Follows from: Rule
4.8.

### TV 4.43 — The host switches protocol *(dynamic)*

Setup: keys `KA`…`KG` output `A`…`G`.

```kdl
at 0 {
    protocol boot
    delivered { kb; cc }
}
at 10 {
    press KA
    expect { kb A }
}
at 20 {
    press KB
    expect { kb A B }
}
at 30 {
    press KC
    expect { kb A B C }
}
at 40 {
    press KD
    expect { kb A B C D }
}
at 50 {
    press KE
    expect { kb A B C D E }
}
at 60 {
    press KF
    expect { kb A B C D E F }
}
at 70 {
    press KG
    expect { kb A B C D E F G }
    delivered
}
at 80 {
    protocol report
    delivered { kb A B C D E F G; cc }
}
```

Follows from: Rules 4.21, 4.22, 4.23. (The host is connected from the
start, in the report protocol, so its switch at 0 is a change, and
delivery starts over with the current, empty reports. `G` waits while
the capacity is six host keys, and joins when the host switches back.)

### TV 4.44 — A burst is delivered whole *(dynamic)*

Setup: `behavior word() { tap H; tap E; tap L; tap L; tap O; }`;
`K0 => word()`. The host connection delivers 1000 reports per second;
*L_out* = 1 ms.

```kdl
at 0 {
    press K0
    expect { kb H; kb; kb E; kb; kb L; kb; kb L; kb; kb O; kb }
    delivered from=0 to=1 { kb H }
    delivered gap_from=0 gap_to=1 { kb }
    delivered gap_from=0 gap_to=1 { kb E }
    delivered gap_from=0 gap_to=1 { kb }
    delivered gap_from=0 gap_to=1 { kb L }
    delivered gap_from=0 gap_to=1 { kb }
    delivered gap_from=0 gap_to=1 { kb L }
    delivered gap_from=0 gap_to=1 { kb }
    delivered gap_from=0 gap_to=1 { kb O }
    delivered gap_from=0 gap_to=1 { kb }
}
at 20 { release K0 }
```

Follows from: Rules 4.20, 4.23, 7.23. (The ten report changes at 0 are
one burst, so the backlog holds them all, and none is lost. Each is
delivered in order, within *L_out* of the one before it.)

## Decisions and Claude's calls

Decided with the owner:

- A physical key is identified by its name only, declared once with its
  wiring; scan positions never appear in the language. Key attributes
  (hand, position) had a place here; ch. 7 replaces them with ordinary
  functions over physical keys (Rule 7.4). A layout is a grid of key names with gaps, checked row by row,
  so that keymaps keep the visual arrangement of a positional grid
  without positions that can drift. Several layouts per keyboard are
  allowed; each grid names the one it follows (settled in ch. 10).
- The scan methods are a closed catalog of three: direct pin; matrix,
  whose diode direction may be per key (the duplex matrix); and the
  round-robin matrix, which covers both the "two-squared matrix" and what
  keyboard builders call charlieplexing (the same circuit), with an
  optional interrupt pin for the low-power variant. A variant with the
  same form of wiring and the same core checks is a parameter; a
  different form is a separate method. Low power is a property of all
  methods; the interrupt pin is a fact about wiring. Matrix and
  round-robin stay separate because pin roles give a check (a key between
  two row pins is an error). Matrices without diodes are not supported.
  New methods are added by revising the specification.
- An input event's timestamp is the time the switch first moved in the
  change that debouncing confirms, not the confirmation time; deferred
  debounce delays delivery only. The runtime holds timers back by the
  delivery bound *L*, so order is exact. (The owner chose this as the
  most intuitive reading of `term: 200ms`: finger down to finger up.)
  Debounce has a keyboard-wide default with per-key overrides, for
  presses and releases separately.
- The specification fixes no numeric values for *P* and *L*; the
  compiler computes and reports them. Users may raise *L*, not lower it.
  Late events are re-stamped to the time of their arrival in semantic
  terms, never processed in the past, and dropped only when they come
  from a link that was lost (Rule 4.19).
- Same-timestamp order: host events, releases, encoder steps, presses;
  keys in declaration order within each group.
- Idle scanning happens within a run. Deep sleep ends the run and must be
  declared. Keys held at the start of any run are ignored until
  released; this replaced a first proposal that treated power-on and
  waking differently, whose only reason (a bootloader key) belongs in the
  hardware layer and is handled before the run (ch. 6). After deep sleep
  the user presses something to wake the keyboard, then types.
- Encoders: steps are dropped rather than reversed when the encoder
  turns too fast to read; beyond a reported speed steps may be lost.
  (Refined after review: rotation so fast that three phase changes are
  missed between reads cannot be told from one change backwards, so the
  direction is promised only up to that point; see Rule 4.15.)
- Split: pin references are qualified by half; no offsets (existing
  firmware places one half by offsets into a combined matrix, and a wrong
  offset silently shifts keys). The host half is fixed or detected, as
  declared. Events are timestamped on the half that sees them. Losing the
  link releases the other half's keys; on reconnection its held keys are
  ignored until released. The halves check that they run the same
  program.
- Reports are delivered in order, never merged, never early; a minimum
  interval for picky hosts delays delivery only. Nothing is delivered
  while the host is not connected or suspended, and the current state is
  delivered when it connects or resumes.
- Over capacity, the items that entered the report earliest are
  delivered; a key tapped while waiting never reaches the host. This is
  stated as an exception to delivering every change.
- An output backlog is sized by the compiler; sustained overproduction
  is reported statically; a full queue is replaced by the current state.
- Indicators are bound to a pure expression over state, not set by
  effects; every case where setting an LED directly seems handy is
  expressible with a state variable, and priority is clearer.
- Pin naming has three kinds of description — MCU, connector, board —
  and each half uses exactly one board. The board also carries clock,
  flash and power facts, which every foundation needs. Users write the
  keyboard, and their own board only when the MCU is on the keyboard's
  circuit board. Checks run on resolved MCU pins. Removing connectors
  would lose controller swaps (such as moving from USB-only to wireless);
  removing boards would lose printed names and shared board facts;
  folding the MCU into boards would duplicate chip data.
- Hardware-layer violations are errors; the only warning is a key on a
  pin wired to an on-board part.

*Claude's calls:*

- Report capacity, the output backlog and connection handling are rules
  of the contract about delivery, not of the semantics: the committed
  output, which defines meaning (Principle 1.8), does not depend on them.
  So no host event is added for connection or for the boot protocol.
- With exactly one layout, a key missing from it is an error rather than
  a warning, since every key must appear in it. Ch. 10 makes a key absent
  from all of several layouts an error as well.
- Indicator bindings are evaluated once the processing of each timestamp
  is complete (Rule 4.25), so an indicator never flickers within a
  timestamp; their changes come after the report changes of that
  timestamp.
- Host state (host LEDs and `suspended`) is a built-in read-only state,
  updated before a host event is delivered, so that indicator bindings
  can show host LEDs without a resident behavior.
- After resuming, the current reports are delivered; if the key that
  woke the host is still held at that moment, the host sees it held.
- Rule 3.15 in ch. 3 now refers to this chapter for which report changes
  reach the host, and ch. 3's open question on same-timestamp order
  points to Rule 4.14. Rule 3.8 now names indicator bindings, beside the
  keymap, as declarations of the behavior layer that are not behaviors.
- *After a fresh-reader review:*
  - Every output, not only a timeout, may wait up to *L* for earlier
    events still on their way, since events are processed in timestamp
    order (Rule 4.13). An earlier explanation to the owner said that
    event-driven outputs are not delayed; that was wrong. With eager
    debounce on a keyboard that is not split, the wait is about one scan.
  - The claim that hardware settings never change meaning holds under
    stated assumptions: switch states last longer than their debounce
    duration, and no event is late (Overview, Rules 4.12, 4.13).
  - Late events that arrive together keep their original order, so a
    key's press and release are never swapped (Rule 4.13).
  - A link counts as lost after a link timeout; events of the other half
    that arrive after the loss are discarded, so a stale release cannot
    follow the made-up one (Rule 4.19).
  - Host events are timestamped when the host half receives them
    (Rule 4.12).
  - Idle scanning without an interrupt may miss a press shorter than the
    idle scan period, and says so in the build report (Rule 4.17).
  - Physical time is ideal real time; clock error counts toward *P*.
  - Indicator bindings are evaluated once per timestamp, so they do not
    flicker across several events at one timestamp (Rule 4.25).
  - On connecting or resuming, the reports delivered are those after
    everything at that timestamp is processed, even if empty
    (Rule 4.21).
  - The keymap does not read host state (Rule 4.24).
  - Encoder resolution counts phase changes per detent (Rule 4.9).
  - Principles 1.5, 1.8 and 1.9 are revised alongside this chapter; see
    ch. 1.
- *Revised when the MVP left the specification* (see ch. 7's
  decisions): the first example and TV 4.1, formerly "the MVP
  macropad", are "a small macropad".
- *In the consistency review of the whole specification:*
  - Decided with the owner: a late event is re-stamped 1 µs after the
    latest timestamp processed, never at it, so the same-timestamp
    orders of Rules 4.14, 5.4 and 4.25 hold for it without exception
    (Rule 4.13); deep sleep is entered after a declared idle duration
    with no key pressed, and ends every claim with output first (Rule
    4.18); the pins of host-half detection and of handedness are
    unqualified and name the pin on every half, and declaring
    handedness is optional and decides whether one image may serve both
    halves (Rule 4.10); host LEDs are Rule 7.3's `HostLed`; hardware
    declarations have upper names (ch. 11), and a matrix in the
    examples is `Mx`, since `M` names a host key (Rule 7.17).
  - *Claude's calls:* timers that are not due are processed when they
    become due (Rule 4.13, after Rule 5.8); the first change after idle
    scanning is a third exception to *P* (Rule 4.12), and *P_idle* is
    in Concepts and the build report; only suspension is reported by
    host events, and a connection's moment is defined (Rule 4.21); the
    inline board shorthand is dropped (Rule 4.2); TV 4.20 uses a
    tap-hold whose outcome depends on the order of Rule 4.14; TVs 4.32
    and 4.34 use behaviors that ch. 3 and 5 define; the link vectors
    state their link timeout; the flash example handles a second press
    (Rule 5.14).
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15), the host's choice of protocol is a **protocol event**
  that delivery alone processes (Rule 4.22; TV 4.43). It replaces the
  call above that added no event for the boot protocol: Rule 4.22
  referred to the host's choice, but no vector could show it changing
  during a run, which hosts do when an operating system takes over.
  Rejected: a setting for the whole run (cannot show a switch), an
  argument of a connection event (the choice arrives apart from
  connecting) and six host keys always (drops the unlimited default).
  *Claude's call:* a change of protocol delivers the current reports
  again, since the host reads them in a new format (how, the next
  bullet says).
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15), Rule 4.23's consequences state what the backlog
  promises: one timestamp's burst (Rule 7.23) never fills it, and
  sustained input faster than *R* can (TV 4.44). *Claude's calls:* a
  change of protocol starts delivery over as an overflow does, so no
  report of the old format is delivered after it and the backlog needs
  no room beyond the largest burst; host events of separate host
  messages have separate timestamps (Rule 4.12), which bounds the
  input events of one timestamp.
- *Revised for the device work (milestone 4):* a board's facts are no
  longer listed as clock, flash memory and power: a board may name its
  bootloader (Rule 10.10, #37), and further facts get words when a board
  needs them.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-16), deferred debounce reads the switch once, a debounce
  duration after its first change, instead of waiting until the switch
  has stayed in its new state for the debounce duration. Waiting again
  after every bounce confirms a change as late as twice the debounce
  duration after its first contact, while Rule 4.12 lets contacts
  bounce for up to that duration and stamps the change at its first
  contact; such a change would arrive after the least *L* of Rule 4.13
  (one scan period plus the debounce duration, as in TV 4.18) and be
  re-stamped as late. Rejected: keeping the definition and raising the
  least *L* to twice the debounce duration, which doubles the latency
  of every keyboard using deferred debounce for little gain, since the
  contract already assumes the bouncing has stopped by then.
- *Revised in the retrospective of milestone 4 (2026-12-17):* notes
  only, decided with the owner. Rule 4.11's Consequences no longer
  offer debounce for electrical noise, which reading the switch once
  after the debounce duration filters less well than waiting for it to
  stay changed (#112); Rule 4.22's say that the boot protocol leaves the
  consumer report's capacity as declared; Rule 4.23's say that an
  overflow also loses the changes of its own timestamp committed before
  it (#111). No rule's meaning changes, and no test vector changes.
- *Revised for timelines in KDL (#77):* decided with the owner
  (2026-12-19, 2026-12-20), the dynamic vectors' tables, with their
  columns for physical times, the boundary and delivered reports,
  became timelines in ch. 2's vector notation, and the pending vectors
  were written out in it rather than left partly in words. No rule's
  meaning changes, and no vector's outcome. *Claude's calls:* TV 4.23's
  detent is written as ending at 9 and the jump of the phases at 12,
  times the table gave as ranges; TV 4.30's taps every 0.5 ms are
  written out up to 40, the last before the release at 40.2; TV 4.44's
  table said "one per millisecond", which no rule promises: its block
  has ten `delivered` nodes, each within *L_out* = 1 ms of the one
  before it (`gap_from=0 gap_to=1`), the bound of Rule 4.20. The rate
  *R* in its setup, as in TV 4.30's, is information (Rule 7.24) and
  fixes no interval.

## Open questions left

- Further scan methods: shift registers, I/O expanders, and Hall-effect
  switches, whose "pressed" is a threshold on a travel distance (possibly
  with rapid trigger) and would need the contract extended.
- The electrical assumptions about round-robin matrices (for instance,
  that diodes rule out ghosting for every combination of keys) are taken
  from published designs and need checking on real hardware; neither the
  owner nor Claude has built one.
- Choosing among several layouts, and whether a key absent from all of
  them is a warning: settled in ch. 10 (each grid names its layout; such
  a key is an error, Rule 4.8).
- Packaging boards, connectors and MCUs as libraries: settled in ch. 10
  (Rule 10.10).
- Reusing the declarations of one half for the other (for reversible
  circuit boards); left open by ch. 10 as well.
- The syntax of the grid shorthand for matrix wiring, and of a duplex
  key's diode direction (an explicit argument, `Mx(R0, C1, RowToCol)`):
  settled in ch. 11 (Rule 11.20).
- Which key attributes exist and how behaviors read them: settled in
  ch. 7 (Rule 7.4: there are no attributes; facts about keys are
  functions over `PhysicalKey`); writing them as a grid: settled in
  ch. 8 (Rule 8.3).
- The static analysis that bounds bursts of report changes and finds
  sustained overproduction, and its verdicts: settled in ch. 7 (Rule
  7.23).
- Entering the bootloader, including by holding a key at power-on, and
  for one half of a split keyboard: settled in ch. 6 (Rules 6.9–6.11).
- Wireless host connections, with their connection events and profiles
  (later revision).
- Indicators with brightness, color or animation are out of scope, like
  RGB lighting.
