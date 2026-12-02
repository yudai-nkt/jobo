# 3. Hardware layer

> Status: draft. Syntax in this chapter is illustrative until ch. 10 is
> approved.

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
ch. 2.

*Parts*

- **Microcontroller** (MCU) — the chip that runs the firmware. Its
  description lists its **pins** (the electrical contacts the firmware can
  read or drive), the pins reserved for fixed purposes (such as USB), and
  what each pin can do (e.g. wake the chip by interrupt). MCU descriptions
  are provided by the language or its libraries, not written by users.
- **Connector** — a standard arrangement of named positions, such as the
  pin footprint shared by several interchangeable controller boards. It
  lists its positions and what each is for (power, ground, general
  purpose); it does not mention any MCU. It plays the role of an
  interface.
- **Board** — the circuit board that carries the MCU. Its description
  names the MCU; maps the pin names printed on the board, and the
  positions of each connector the board implements, to MCU pins; lists
  pins the board itself reserves (e.g. for its flash memory) and the
  on-board parts wired to pins (e.g. an LED); and gives the facts the
  firmware needs to run on it (clock, flash memory, power). A board plays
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
  grid of the same shape (Rule 7.3).
- **Encoder phases** — the two signals (*A* and *B*) of a rotary encoder,
  whose sequence of changes tells which way it turned. The encoder's
  **resolution** is the number of phase changes per detent.
- **Indicator** — a single-color LED on the keyboard that the program
  turns on and off. It is distinct from the host's LEDs (Caps Lock and
  so on), which are state on the host reported by host events (ch. 2).

*Timing at the boundary*

- **Physical time** — real time since the start of the run, in the same
  unit as semantic time (ch. 2). Semantic time is defined by the
  specification; physical time is what an ideal clock would read. The
  clocks on a keyboard (one per half) approximate it, and their error
  counts toward the timestamp precision below. The contract bounds how
  far semantic and physical time may be apart.
- **Scan** — one reading of the switches of a scan method. The time
  between scans is the **scan period**.
- **Debounce** — filtering out the brief flickering of a switch's
  contacts as it closes or opens. **Eager** debounce accepts a change at
  once and then ignores the switch for the debounce duration; **deferred**
  debounce accepts a change only after the switch has stayed in its new
  state for the debounce duration.
- **Timestamp precision** (*P*) — the largest difference the contract
  allows between an input event's timestamp, which is a semantic time,
  and the physical time of the movement it reports.
- **Delivery bound** (*L*) — the largest delay the contract allows
  between an input event's timestamp and the physical time it is
  delivered to the behavior layer. An event delivered later than that is
  a **late event**.
- **Idle scanning** — scanning paused or slowed down while no switch is
  active, to save power, within a run.
- **Deep sleep** — a power state in which the keyboard keeps no program
  state. It ends the run; waking up starts a new run.

*Outputs at the boundary*

- **Host connection** — the declared connection to the host (USB in this
  revision): which half provides it, how many host keys and consumer
  controls a report it sends can carry (its **report capacity**), and
  options for compatibility with hosts, such as **remote wakeup** (asking
  a suspended host to resume).
- **Delivered report** — a report as received by the host, as opposed to
  a report change committed at the boundary (ch. 2).
- **Output delivery bound** (*L_out*) and **delivery rate** (*R*) — the
  largest delay between a report change's timestamp and its delivery,
  not counting waits for earlier deliveries, and the number of report
  changes per second the host connection can deliver.
- **Host state** — built-in, read-only state that mirrors the host
  events of ch. 2: whether each host LED is on, and whether the host is
  suspended.
- **Indicator binding** — a declaration in the behavior layer that gives
  an indicator's level as a pure function of shared state and host state.

**Layer-boundary contract.** Rules 3.12–3.23 together form the
layer-boundary contract referred to by ch. 1 and ch. 2. Rules 3.1–3.11 are
the declarations and their checks; Rules 3.24–3.25 add indicators to the
observable output.

**Build report.** Several rules require the compiler to compute a bound
from the declarations and the implementation's capabilities and to show
it to the user when it builds the firmware: *P* (Rule 3.12), *L*
(Rule 3.13), the fastest encoder rotation read without loss (Rule 3.15),
*L_out* and *R* (Rules 3.20, 3.23). The specification fixes what each
bound means, not its value, which depends on the hardware.

## Rules

### Rule 3.1: Hardware declarations are checked data `[MVP core]`

The hardware layer consists of declarations only: it has no behavior
over time and no effects (durations appear in it only as data, such as
debounce durations). A hardware layer that violates a rule of
this chapter is a static **error**, except for the one case that
Rule 3.3 (below) makes a **warning**: a hardware layer is rejected when it
describes hardware that cannot work as declared, and warned about only
when it may be right but looks like a mistake.

*Consequences:* mistakes in wiring descriptions are found at compile time,
not as keys that do nothing or keys that seem stuck. Since the hardware
layer has no behavior, Principle 1.5's translation into behaviors does not
apply to it; its meaning is the hardware it describes.

### Rule 3.2: Boards, connectors and pin references `[MVP core]`

Each half uses exactly one board. A pin reference in a half is resolved
through that half's board:

- an MCU pin name denotes that pin of the board's MCU;
- a printed name denotes the MCU pin the board maps it to;
- a connector position denotes the MCU pin the board maps it to, and is an
  error if the board does not implement that connector or the position is
  not a general-purpose position.

A pin reference that does not resolve is an error. The checks of
Rules 3.3–3.11 apply to the resolved MCU pins.

*Reading:* a keyboard written against a connector works with any board
that implements the connector, the way code written against an interface
works with any implementation of it. Different names for the same MCU pin
are the same pin.

*Consequences:* swapping one controller board for another with the same
footprint (for instance, from a USB-only controller to a wireless one)
changes only which board is chosen; the keyboard's declarations stay as
they are. A keyboard with the MCU on its own circuit board declares that
board (possibly inline, as a shorthand) and uses MCU pin names directly.
Because checks run on resolved pins, using one MCU pin under two names is
caught by Rule 3.3. How boards, connectors and MCUs are packaged as
libraries and chosen at build time is fixed in ch. 9.

### Rule 3.3: Pin use `[MVP core]`

Within one half, every resolved pin

- exists on the MCU;
- is not reserved by the MCU or the board; and
- has at most one use, where the uses are: the pin of a direct-pin key;
  a row or column pin of one matrix; a pin of one round-robin matrix; its
  interrupt pin (Rule 3.7, below); an encoder phase; an indicator; the
  link; and the detection of the host half or of handedness (Rule 3.10,
  below).

Using, for a physical key, a pin that the board wires to an on-board
part is a **warning**.

*Consequences:* the same pin cannot silently serve two purposes, and
pins that the firmware needs for itself (USB, flash memory) cannot be
taken. A pin used by many keys of one matrix counts as one use: the
matrix. The warning covers boards whose on-board LED shares a pin
that a keyboard may deliberately reuse.

### Rule 3.4: Physical keys and their wiring `[MVP core]`

A physical key is declared once, by a name and a wiring under one scan
method. Physical keys, encoders and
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

### Rule 3.5: Direct-pin keys `[MVP core]`

A direct-pin key is wired to one pin and declares whether the pin reads
low or high while the switch is closed.

*Consequences:* one pin per key; nothing limits how many keys are pressed
at once. A wrong active level makes a key read as always pressed, which
no static check can catch; such a key produces no input events at all
(Rule 3.16, below).

### Rule 3.6: Matrices `[MVP core]`

A matrix declares its row pins, its column pins and the direction of its
diodes: row to column, column to row, or **per key**, which makes it a
duplex matrix. A matrix key is wired to one row pin and one column pin of
its matrix; in a duplex matrix it also states its direction. A pin is a
row pin or a column pin of one matrix, not both. A duplex matrix has at
most one key per row pin, column pin and direction. The contract assumes
that every switch of a matrix has a diode in series, facing as declared;
the compiler cannot check this.

*Reading:* rows and columns are two sets of pins; each key sits where a
row crosses a column. A duplex matrix places up to two keys at each
crossing, with diodes facing opposite ways, so *r* row pins and *c*
column pins carry up to 2·*r*·*c* keys.

*Consequences:* wiring a key between two row pins, or two column pins, is
an error. Matrices without diodes are not supported: without diodes some
combinations of pressed keys make other keys appear pressed
("ghosting"), which would break Rule 3.12 (below).

### Rule 3.7: Round-robin matrices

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
scanning is a power setting common to all methods (Rule 3.17, below).
Direct-pin keys and matrices can wake the MCU without an extra pin; a
round-robin matrix needs one because each of its pins also serves as a
column.

### Rule 3.8: Layouts `[MVP core]`

A keyboard may declare layouts. A layout is a sequence of rows; each row
is a sequence of cells, and rows may have different numbers of cells;
each cell is a physical key name or a gap. A cell naming something that
is not a physical key is an error, and so is a key that appears twice in
one layout; the error names the row. If the keyboard declares exactly
one layout, every physical key appears in it; the error for a missing
key names the key.

A layout has a name, by which grids refer to it (Rule 7.3). The name may
be left out only if the keyboard declares exactly one layout. Two layouts
of one keyboard with the same name are an error, and so is a layout
without a name next to another layout.

*Consequences:* a keymap can be written as a grid with the same shape as
a layout (Rule 7.3), which keeps the visual arrangement of the keys in the
source, without positions that can drift: each cell names its key.
Mistakes are reported where they are, not as a total count that is off
by one. A keyboard with one layout needs no name for it, and a grid of
that keyboard needs none either. How a keyboard with several layouts (for example, alternative
bottom rows on one circuit board) chooses among them is fixed in ch. 9.

### Rule 3.9: Encoders `[MVP core]`

An encoder declares the pins of its two phases, its resolution, which is
1, 2 or 4, and optionally that its directions are reversed. It has no
debounce setting. A push switch on an encoder is declared as a separate
physical key.

*Consequences:* an encoder contributes the input sources `e.cw` and
`e.ccw` (ch. 2); its push switch is an ordinary key in the keymap, with
no special mechanism. The phases need no debounce because their sequence
of changes is decoded as a whole (Rule 3.15, below). Reversal fixes an
encoder mounted or wired the other way round without touching the
keymap.

### Rule 3.10: Split halves

In a split keyboard, every pin reference is qualified by its half
(illustrative: `left.D3`, `right.D3`), and Rules 3.2–3.9 apply per half.
The hardware layer declares the link and which half is the host half:
either one fixed half, or detected when the keyboard is powered, in which
case it declares how (for example, by sensing USB power on a pin). If the
same firmware can run on either half, the hardware layer declares how a
half tells which one it is. When the halves connect, they check that they
run the same program; if they do not, they treat each other as not
connected (Rule 3.19, below).

*Consequences:* a split keyboard is one keyboard to the behavior layer:
keys of both halves are declared by name in one program and used in one
keymap. There are no offsets placing one half's keys in a combined
matrix, so no offset can be wrong. Whether the implementation builds one
firmware image for both halves or one per half is its own choice
(Principle 1.8). Flashing only one half with a newer program leaves the
other half's keys unresponsive instead of misbehaving.

### Rule 3.11: Debounce settings `[MVP core]`

The hardware layer gives a debounce setting for presses and one for
releases, each a mode (eager or deferred) and a duration, as a default for
the whole keyboard; any physical key may override either. Debounce
settings apply to physical keys, not to encoders.

*Consequences:* a noisy key, such as one at the end of a long cable, can
get deferred debounce without slowing down the others. By Rule 3.12
(below), these settings change how late events arrive, never their
timestamps, so changing them never changes what a program means.

### Rule 3.12: Input event timestamps `[MVP core]`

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
receives it, within *P*.

Two kinds of input event are exceptions to these bounds, and their
timestamps are given by the rules that create them: late events
(Rule 3.13, below) and releases made up when a link is lost (Rule 3.19,
below).

*Reading:* the timestamp says when the finger moved, not when the
firmware became sure of it. With deferred debounce, a press is confirmed
some milliseconds after the contacts first touch, but its timestamp is
the moment they touched (up to one scan).

*Consequences:* durations measured between input events do not depend on
debounce settings. A program whose `tap_or_hold` uses `term: 200ms`
treats a key held for 198 ms as tapped whether presses are debounced
eagerly or deferred (TV 3.18). The cost of deferred debounce is that
events arrive later; Rule 3.13 (below) makes that harmless to the order
of events and timeouts.

### Rule 3.13: Delivery bound and processing order `[MVP core]`

Every input event arrives at the behavior layer no later than physical
time *t* + *L*, where *t* is its timestamp, unless it is late (below);
an event that arrives at exactly *t* + *L* is not late. Input events and
timers are processed in timestamp order (Rule 2.4): one with timestamp
*t* is processed only once every input event with a timestamp up to *t*
that is not late has arrived, and by physical time *t* + *L* at the
latest. The compiler computes the least *L* that the declarations allow
and shows it in the build report; the hardware layer may declare a
larger *L*, and declaring a smaller one is an error.

A late event — one that arrives after *t* + *L* — is given a new
timestamp when it arrives at physical time *a*: the later of *a* − *L*
and the latest timestamp already processed. It is placed after every
event already processed at that timestamp. Late events that arrive
together keep the order of their original timestamps, and those with
equal original timestamps are ordered by Rule 3.14 (below).

*Reading:* the behavior layer runs at most *L* behind the switches. It
handles an event or a timeout once nothing that happened earlier can
still be on its way: a timeout due at 200 ms waits until any release
that happened before 200 ms, but is still being debounced or is still on
the link, has arrived. An event that is later still is treated as if it
had happened when it arrived.

*Consequences:* as long as no event is late, the order of events and
timeouts is exact: a release that happened before a timeout is processed
before it, even when debouncing or a link delayed its arrival. The price
is latency of up to *L* between a timestamp and the outputs it causes.
An implementation waits only while something earlier may still be on its
way (for instance, while another key's change is still being debounced),
so with eager debounce on a keyboard that is not split, *L* is about one
scan period and the wait is negligible. A late event is never dropped (a
dropped release would leave a key stuck) and never processed with a
timestamp the behavior layer has already moved past (which would break
Rule 2.4). Its order relative to other keys' events may differ from the
physical order, but a key's own press and release are never swapped,
and the meaning stays a function of the events as delivered (Principle
1.9). The input events of a run therefore always form one sequence
ordered by timestamp. Declaring a larger *L* (for a wireless link, say)
trades latency for fewer late events.

### Rule 3.14: Order of input events with the same timestamp `[MVP core]`

Input events with the same timestamp are delivered in this order:

1. host events, in the order the host sent them;
2. releases of physical keys, in the order the keys are declared;
3. encoder steps, encoders in the order they are declared and the steps
   of one encoder in the order it turned;
4. presses of physical keys, in the order the keys are declared.

Each encoder step is processed as a press and a release of `e.d`
(Rule 2.9), so its two halves stay together.

*Reading:* events share a timestamp when one scan sees several changes;
which of them physically came first is then unknown. Releases go first,
so a release and a press seen in the same scan never count as two keys
held at once.

*Consequences:* together with Rule 2.4, the input events of a run form
one totally ordered sequence, and the order never depends on wiring. A
fast roll whose release and press land in one scan reads as two separate
keys, not an overlap, which avoids unintended holds of tap-hold keys
(TV 3.20). Two presses seen in one scan (a chord) are both presses, so
releases-first does not affect them. One key cannot have both a press and
a release in one scan, since a scan sees only the current state. A host
event comes first because the host state it reports already holds at
that time. Events and timers at the same timestamp are ordered by ch. 4.

### Rule 3.15: Encoder steps `[MVP core]`

A step of an encoder is delivered when its phases complete one detent's
worth of valid changes in one direction; its timestamp follows Rule 3.12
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

### Rule 3.16: Keys held at the start of a run `[MVP core]`

At the start of every run, a physical key whose switch is closed
produces no input event until it has been seen open; from then on it
behaves normally.

*Reading:* keys resting under fingers when the keyboard is plugged in
type nothing, and neither does the key pressed to wake the keyboard
from deep sleep (Rule 3.18, below).

*Consequences:* the first input event of every physical key in a run is
a press, as Rule 2.4 requires, with no special case at the start of a
run. A key wired with the wrong active level (Rule 3.5) reads as closed
from the start and so produces no input events at all. Entering the
bootloader by holding a key at power-on is declared in the hardware
layer and happens before the run starts (ch. 5).

### Rule 3.17: Idle scanning

The hardware layer may declare a power setting under which the runtime
pauses or slows down scanning while no switch is active. Idle scanning
happens within a run: shared state and activations are kept. A half
whose wiring can wake the MCU by interrupt (direct-pin keys, matrices,
and round-robin matrices with an interrupt pin) keeps the precision of
Rule 3.12 while idle. Otherwise the scan period while idle, *P_idle*,
bounds the precision of the first change detected after idling, and a
press shorter than *P_idle* may be missed; the compiler shows *P_idle*
in the build report next to *P*.

*Consequences:* on wiring that can raise an interrupt, saving power
never loses an input and never changes what a program means. On wiring
that cannot, it widens the timestamp precision of the first event after
a pause and may miss a very short first tap; the build report makes the
trade-off visible.

### Rule 3.18: Deep sleep

Deep sleep happens only if the hardware layer declares it, in its power
setting. Entering deep sleep ends the run; waking up starts a new one, in
which shared state holds its initial values (Rule 2.6) and Rule 3.16
applies.

*Reading:* after deep sleep the user presses any key to wake the
keyboard, and then types.

*Consequences:* a program never loses its state to power saving unless
deep sleep is declared, and idle scanning (Rule 3.17) never needs a
waking press. A tap made while the keyboard is waking up may be lost;
since a held waking key is ignored as well (Rule 3.16), the outcome does
not depend on how long the waking key was held, which the user could not
see.

### Rule 3.19: The link between halves

Input events of every half are timestamped on the half that detects
them, so Rule 3.12 holds for every half; how the halves agree on time is
up to the implementation. Delay on the link counts toward *L*, and an
event delayed beyond it is late (Rule 3.13).

The host half considers the link **lost** when nothing has arrived from
the other half for the link timeout, which the compiler computes from
the link and which the hardware layer may raise. Then every physical key
of the other half that has a press without a matching release is
released: the releases are delivered with the timestamp at which the
loss is detected, in the order of Rule 3.14. Events of the other half
that were detected before the loss but arrive after it are discarded.
When the link is restored, the other half's keys whose switches are
closed produce no input event until they have been seen open, as at the
start of a run (Rule 3.16).

*Consequences:* a roll across the two halves is ordered as precisely as
a roll on one half. A short stall makes events late; only a stall longer
than the link timeout counts as a loss. A broken link never leaves a
key stuck, and presses and releases still alternate for every key (Rule
2.4): a release that was on its way when the link was lost is discarded,
since its key has already been released. Keys of the host half and the
shared state are not affected by the loss.

### Rule 3.20: Delivery of report changes `[MVP core]`

While the host is connected and not suspended, the report changes
committed at the boundary (Rule 2.15) are delivered to the host in the
order they were committed, each as a separate delivered report: none is
merged with another and none is dropped, except as Rules 3.22 and 3.23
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

### Rule 3.21: Host connection and suspend `[MVP core]`

"Connected" and "suspended" here describe the actual state of the host
connection, which host events report to the behavior layer (Rule 3.24,
below). Report changes committed while the host is not connected, or
while it is suspended, are not delivered, and are not delivered later
either. When the host connects or resumes, the current keyboard report
and then the current consumer report are delivered, once each, even if
they are empty, and limited by Rule 3.22 (below); "current" means after
every input event and timer with the timestamp of the `resume` event
(or of the connection) has been processed. If the host connection
declares remote wakeup, a report change committed while the host is
suspended asks the host to resume, and is itself not delivered.

*Consequences:* what is typed while the keyboard is unplugged is lost,
as with any keyboard, and is not typed all at once when it is plugged
in. After connecting or resuming, the host's idea of which keys are held
matches the keyboard's, including any change that behaviors made in
reaction to `resume`.

### Rule 3.22: Report capacity `[MVP core]`

The host connection's report capacity limits how many host keys a
delivered keyboard report contains, and how many consumer controls a
delivered consumer report contains; modifiers are not limited. The
capacity is declared with the host connection; by default it is
unlimited (*N-key rollover*), and it becomes six host keys while the host
has chosen the HID boot protocol, which some computers use before an
operating system starts. When a committed report has more items than the
capacity, the delivered report contains those that entered the report
earliest, up to the capacity; an item that was removed and added back
(Rule 2.16) entered when it was added back. A delivered report that
would not differ from the previous one is not delivered.

*Reading:* items over the limit wait; as earlier ones leave, waiting
items join in the order they entered.

*Consequences:* with six host keys and a seventh held, the seventh is
typed as soon as one of the first six is released. A host key claimed
and released while it is waiting never reaches the host; this, Rule 3.21
and Rule 3.23 are the only cases in which a committed report change has
no counterpart at the host. Held keys are never reported as released by
the limit, which would happen if the newest items were kept instead.
The committed output, and so the meaning of the program, does not depend
on the capacity.

### Rule 3.23: Output backlog

Report changes waiting to be delivered are held in a queue whose
capacity the compiler derives from the largest number of report changes
the program can commit in a burst (Rule 6.23). The compiler shows the
delivery rate *R* in the build report (Rule 6.24), and reports programs
that can commit report changes faster than *R* for a sustained time
(Rule 6.23 defines this and its verdict). If the queue is full when a report
change is committed, the queued report changes are discarded, and the
current keyboard report and then the current consumer report are
delivered as if the host had just connected (Rule 3.21).

*Consequences:* a program accepted without such a finding never fills
the queue. If one does, intermediate taps may be lost, but the host
always ends up with the correct set of held keys: no key is left stuck,
which would happen if the newest changes were dropped (a dropped release
leaves its key held at the host), and the keyboard never stops
responding.

### Rule 3.24: Host state `[MVP core]`

Host state consists of one `bool` for each host LED (`host.caps_lock`,
`host.num_lock`, `host.scroll_lock`, `host.compose`, `host.kana`) and
`host.suspended`. All are false at the start of a run. Processing a host
event (Rule 2.4) first updates host state — `led(l, on)` and `led(l, off)`
set *l*'s value, `suspend` and `resume` set `host.suspended` — and then
delivers the event to behaviors (ch. 4). No program can write host state.
Behaviors read it like shared state, as an effect (ch. 5). The keymap
does not read host state (Rule 2.8 takes shared state only).

*Consequences:* a behavior that needs to know whether Caps Lock is on
can ask, instead of tracking host events itself, and indicator bindings
(Rule 3.25, below) can show host state directly. Host events still
produce no output by themselves (Rule 2.5).

### Rule 3.25: Indicators and their bindings `[MVP core]`

An indicator is declared in the hardware layer by a name, a pin and
whether it is lit when the pin is driven low or high. In the behavior
layer, each indicator has exactly one binding: an expression of type
`bool` over shared state and host state that calls no behavior and
performs no effect. Bindings are evaluated each time processing finishes
a timestamp: when every input event and timer with that timestamp has
been processed (at timestamp 0, also the activation of resident
behaviors, Rule 2.10). Each indicator whose value differs from the last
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
(Rule 2.8), a binding is a declaration of the behavior layer that is not
a behavior: it derives an output from state, the way reports are derived
from claims (Rule 2.14), so it needs no semantics of its own; reading
state in a binding is not an effect, because no behavior performs it.
Indicator changes are output events, part of the observable output
(ch. 2), and test vectors check them; they are not ordered against
delivered reports.

## Examples

The examples use illustrative syntax. Board, connector and MCU names are
placeholders, not products.

**The MVP macropad.** Four direct-pin keys on a controller board, an
encoder with a push switch, and one indicator. `[MVP core]`

```
hardware {
  board: SomeBoard                    // from a board library (ch. 9)

  keys {
    K0 = direct(D2, active: low)
    K1 = direct(D3, active: low)
    K2 = direct(D4, active: low)
    K3 = direct(D5, active: low)
    KE = direct(D8, active: low)      // the encoder's push switch
  }
  encoder E0 = encoder(a: D6, b: D7, resolution: 4)
  indicator CapsInd = led(D9, lit: high)

  layout {
    K0 K1 KE
    K2 K3 _
  }

  debounce { press: eager(5ms), release: eager(5ms) }
  host: usb()
}

bind CapsInd = host.caps_lock          // behavior layer (Rule 3.25)
```

**A keyboard written against a connector.** The same declarations work
with any board that implements `FootprintX`; swapping a USB-only
controller for a wireless one changes only the `board:` line.

```
hardware {
  board: AnyBoardWith(FootprintX)
  keys {
    K0 = direct(FootprintX.p3, active: low)
    ...
  }
}
```

**A matrix with a grid shorthand, and an extra direct-pin key.** The grid
assigns key names to row and column crossings; it means exactly the same
as writing `K00 = M(R0, C0)`, `K01 = M(R0, C1)`, … for each key.

```
// R0, R1, C0, C1, C2 stand for pin references
matrix M = matrix(rows: [R0, R1], cols: [C0, C1, C2], diodes: col_to_row)
keys {
  M {
    K00 K01 K02
    K10 K11 K12
  }
  Kx = direct(D9, active: low)
}
```

**A split keyboard.** Pin names repeat across halves without conflict;
there are no offsets.

```
halves {
  left:  board SomeBoard
  right: board SomeBoard
  link: serial(left.D1, right.D1)
  host_half: detected(by: usb_power(D0))
}
keys {
  LA = direct(left.D2,  active: low)
  RA = direct(right.D2, active: low)
}
```

**A layer light with priority.** One LED shows Caps Lock when it is on,
and otherwise whether the `lower` layer is active (`lower` is shared
state, ch. 2).

```
bind StatusInd = host.caps_lock || lower
```

**A flash on an event.** A behavior sets `flash` for 100 ms when a combo
fires; the indicator follows `flash`. (`after` is ch. 4 vocabulary; the
standard library may provide this as a ready-made behavior, ch. 8.)

```
state flash: bool = false
behavior signal() { flash = true; await after(100ms); flash = false }
bind ComboInd = flash
```

## Negative examples

Each is rejected (or, for the on-board part, warned about); see TV
3.2–3.16, TV 3.35, TV 3.36 and TV 3.42.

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

**Static vectors** give a hardware layer (illustrative syntax) and a
verdict. Unless stated, the board is `SomeBoard`, whose MCU has pins
`P0`–`P29`, reserves `P24` and `P25` for USB, and whose printed names
`D0`–`D20` map to `P0`–`P20`; the board wires an on-board LED to `P21`.

**Dynamic vectors** use the notation of ch. 2 (`kb{…}`, `cc{…}`, times in
ms, `—` for no output). Indicator changes are written `ind(I, on)` and
`ind(I, off)`. Vectors about the contract add columns:

- *physical* — what happened at the switch, at physical time;
- *boundary* — the input event delivered to the behavior layer, with its
  timestamp in parentheses when it differs from the physical time, and
  `(at a)` for the physical time *a* of delivery when it matters;
- *delivered* — the report received by the host and the physical time of
  delivery.

Unless stated, the vectors assume a scan period of 1 ms, eager debounce of
5 ms, clocks with no error (so a timestamp equals the physical time of
the scan that saw the change) and *L* = 1 ms.

### TV 3.1 — The MVP macropad *(static)* `[MVP core]`

The first example above.

Expected: **accepted**. Follows from: Rules 3.2, 3.3, 3.4, 3.5, 3.8,
3.9, 3.11, 3.25.

### TV 3.2 — One pin, two uses *(static)* `[MVP core]`

```
keys { K0 = direct(D2, active: low) }
indicator I0 = led(D2, lit: high)
```

Expected: **error** — pin `P2` is used by key `K0` and by indicator `I0`.
Follows from: Rule 3.3.

### TV 3.3 — A pin the MCU does not have, and a reserved pin *(static)* `[MVP core]`

```
keys {
  K0 = direct(P31, active: low)
  K1 = direct(P24, active: low)
}
```

Expected: **error** (each key) — the MCU has no pin `P31`; `P24` is
reserved for USB. Follows from: Rule 3.3.

### TV 3.4 — Two names for one pin *(static)* `[MVP core]`

`SomeBoard` prints the name `D3` on its MCU pin `P3`, and implements
`FootprintX`, whose position `p3` it also maps to `P3`. A board's printed
name and a connector position are both pin references (Rule 3.2).

```
keys {
  K0 = direct(D3, active: low)
  K1 = direct(FootprintX.p3, active: low)
}
```

Expected: **error** — `D3` and `FootprintX.p3` both resolve to `P3`.
Follows from: Rules 3.2, 3.3.

### TV 3.5 — A connector the board does not implement *(static)* `[MVP core]`

```
keys { K0 = direct(FootprintY.p3, active: low) }
```

Expected: **error** — `SomeBoard` does not implement `FootprintY`.
Follows from: Rule 3.2.

### TV 3.6 — A key on a pin wired to an on-board part *(static)* `[MVP core]`

```
keys { K0 = direct(P21, active: low) }
```

Expected: **warning** — `P21` drives the board's on-board LED. Follows
from: Rules 3.1, 3.3. (Using `P21` for an indicator is accepted without a
warning.)

### TV 3.7 — Duplicate names and duplicate wiring *(static)* `[MVP core]`

```
matrix M = matrix(rows: [D0, D1], cols: [D2, D3], diodes: col_to_row)
keys {
  K0 = M(D0, D2)
  K0 = M(D1, D3)
  K1 = M(D0, D2)
}
```

Expected: **error** — `K0` is declared twice; the first `K0` and `K1`
have the same wiring. Follows from: Rule 3.4.

### TV 3.8 — A matrix key between two row pins *(static)* `[MVP core]`

```
matrix M = matrix(rows: [D0, D1], cols: [D2, D3], diodes: col_to_row)
keys { K0 = M(D0, D1) }
```

Expected: **error** — `D0` and `D1` are both row pins. Follows from:
Rule 3.6.

### TV 3.9 — Duplex matrix *(static)* `[MVP core]`

```
matrix M = matrix(rows: [D0], cols: [D2], diodes: per_key)
keys {
  K0 = M(D0, D2, row_to_col)
  K1 = M(D0, D2, col_to_row)
}
```

Expected: **accepted** (two keys at one crossing, facing opposite ways).
Changing `K1` to `row_to_col` gives an **error**: two keys at one
crossing facing the same way. Follows from: Rules 3.4, 3.6.

### TV 3.10 — Round-robin wiring *(static)*

```
round_robin RR = round_robin(pins: [D0, D1, D2], interrupt: D3)
keys {
  K0 = RR(D0 -> D1)
  K1 = RR(D1 -> D0)
  K2 = RR(D2 -> D2)
  K3 = RR(D0 -> D3)
}
```

Expected: `K0` and `K1` are **accepted** (opposite pairs are different
wiring); `K2` is an **error** (a pin paired with itself); `K3` is an
**error** (`D3` is the interrupt pin and is not a pin of the matrix).
Follows from: Rules 3.3, 3.4, 3.7.

### TV 3.11 — The only layout misses a key *(static)* `[MVP core]`

```
keys { K0 = … ; K1 = … ; K2 = … }
layout {
  K0 K1 _
  K1 K9
}
```

Expected: **error** — row 2 lists `K1` a second time and names `K9`,
which is not a physical key; `K2` appears nowhere in the keyboard's only
layout. (Rows of different lengths are allowed.) Follows from: Rule 3.8.

### TV 3.12 — Encoder resolution *(static)* `[MVP core]`

```
encoder E0 = encoder(a: D6, b: D7, resolution: 3)
```

Expected: **error** — the resolution must be 1, 2 or 4. Follows from:
Rule 3.9.

### TV 3.13 — Delivery bound below the computed one *(static)* `[MVP core]`

The compiler computes *L* = 6 ms for the declarations.

```
latency: 2ms
```

Expected: **error** — the declared *L* is smaller than 6 ms. Declaring
`latency: 20ms` is accepted. Follows from: Rule 3.13.

### TV 3.14 — Split keyboard *(static)*

```
halves {
  left: board SomeBoard;  right: board SomeBoard
  link: serial(left.D1, right.D1)
  host_half: detected
}
keys {
  LA = direct(left.D2,  active: low)
  RA = direct(right.D2, active: low)
}
```

Expected: **error** — the host half is detected but no method is
declared. With `host_half: detected(by: usb_power(D0))`, **accepted**:
`left.D2` and `right.D2` are different pins. Follows from: Rules 3.3,
3.10.

### TV 3.15 — Indicator binding reads undeclared state *(static)* `[MVP core]`

```
bind I0 = raise
```

with no shared state `raise` declared.

Expected: **error** — `raise` is not declared. Follows from: Rule 3.25.

### TV 3.16 — Indicator binding calls a behavior *(static)* `[MVP core]`

```
bind I0 = signal()
```

Expected: **error** — a binding calls no behavior and performs no
effect. Follows from: Rule 3.25.

### TV 3.17 — An extra direct-pin key next to a matrix *(static)* `[MVP core]`

The third example above (matrix `M` with grid shorthand, and `Kx`).

Expected: **accepted**. Follows from: Rules 3.3, 3.4, 3.5, 3.6.

### TV 3.18 — Deferred debounce does not shift timestamps *(dynamic)* `[MVP stretch]`

Setup: presses debounced deferred, 5 ms; releases eager. *L* = 6 ms.
`K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms)` (ch. 2 test-vector
vocabulary: released before *term*, it taps).

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: K0 closes | press K0 (0) (at 5) | — |
| 198: K0 opens | release K0 (198) | kb{A} then kb{} at 198 |

Follows from: Rules 3.11, 3.12, 3.13. (The release arrived at 198, before
the timer due at 200 could be processed; by the semantics the key was
held for 198 ms.)

### TV 3.19 — A timeout waits for the delivery bound *(dynamic)* `[MVP stretch]`

Setup: as TV 3.18, but the key is held. In addition to the case used in
ch. 2, `tap_or_hold` here claims its *hold* once *term* has passed with
the key still held, until the key is released.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: K0 closes | press K0 (0) (at 5) | — |
| 200–206 | timer due at 200 | kb{LShift} at 200 |
| 300: K0 opens | release K0 (300) | kb{} at 300 |

Follows from: Rules 3.12, 3.13. (The timer is processed once no earlier
release can still arrive, and by physical 206 at the latest; the hold is
committed with timestamp 200.)

### TV 3.20 — A roll within one scan reads as release first *(dynamic)* `[MVP stretch]`

Setup: `K1` is declared before `K0`.
`K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms)`, `K1 => B`.
Physically, K1 closes 0.3 ms before K0 opens, within one scan period.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: K0 closes | press K0 (0) | — |
| 120.3 K1 closes, 120.6 K0 opens | release K0 (121), then press K1 (121) | kb{A} then kb{} then kb{B} |
| 180: K1 opens | release K1 (180) | kb{} |

Follows from: Rules 3.12, 3.14 (releases first, regardless of declaration
order). (Physically K1 closed first, but both changes were seen by the
scan at 121; at the boundary K0's release comes first, so K0 is a tap.)

This vector pins down why releases come before presses at one timestamp:
a fast roll from one key to the next often falls within one scan, and the
typist means "tap, then the next key". Were the press first, K1 would be
pressed while K0 is held, and the tap-or-hold behavior could choose hold,
giving Shift+B. The setup declares K1 first to show that declaration order
does not override this.

### TV 3.21 — Same-timestamp order *(dynamic)* `[MVP core]`

Setup: keys declared in the order `K0`, `K1`; `K0 => A`, `K1 => B`,
`E0.cw => VolumeUp`. All of the following are seen by one scan at 10 ms,
after `K0` was pressed at 0; the host sends `led(CapsLock, on)` at 10 ms.

| t (ms) | input (in delivered order) | expected output |
|-------:|----------------------------|-----------------|
| 0      | press K0                   | kb{A}           |
| 10     | led(CapsLock, on)          | —               |
| 10     | release K0                 | kb{}            |
| 10     | step(E0, cw)               | cc{VolumeUp} then cc{} |
| 10     | press K1                   | kb{B}           |

Follows from: Rules 2.9, 3.14. (Host event, releases, steps, presses.)

### TV 3.22 — Two steps in one scan *(dynamic)* `[MVP core]`

Setup: `E0.cw => VolumeUp`. The encoder turns two detents clockwise
between two scans.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| 20     | step(E0, cw) | cc{VolumeUp} then cc{} |
| 20     | step(E0, cw) | cc{VolumeUp} then cc{} |

Follows from: Rules 3.14, 3.15.

### TV 3.23 — Missed encoder changes never reverse *(dynamic)* `[MVP core]`

Setup: `E0.cw => VolumeUp`, `E0.ccw => VolumeDown`. The encoder is turned
clockwise faster than it is read; between two scans the phases change by
two positions, so the direction cannot be told.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0–9: one detent clockwise, fully read | step(E0, cw) (at the detent) | cc{VolumeUp} then cc{} |
| 10–12: phases jump two positions | — | — |

Follows from: Rule 3.15. (A step may be lost; no `VolumeDown` appears.)

### TV 3.24 — A late event is re-stamped *(dynamic)*

Setup: split keyboard, *L* = 10 ms. `RA` is on the other half; `K0` is
on the host half. `RA => A`, `K0 => B`. The link stalls for 30 ms.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: RA closes | press RA (0) (at 4) | kb{A} |
| 50: RA opens; link stalls | — | — |
| 60: K0 closes | press K0 (60) | kb{A, B} |
| 80: link recovers | release RA (70) (at 80) | kb{B} |
| 100: K0 opens | release K0 (100) | kb{} |

Follows from: Rules 3.13, 3.19. (When the release arrives at 80, the
behavior layer has processed up to 80 − *L* = 70, so it is stamped 70,
after the press of K0: later than its physical order, but never stuck.)

### TV 3.25 — A key held at the start of a run *(dynamic)*

Setup: `K0 => A`, `K1 => B`. The keyboard wakes from deep sleep because
K0 is pressed; the run starts with K0 closed.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| start: K0 closed | — | — |
| 30: K1 closes | press K1 (30) | kb{B} |
| 40: K1 opens | release K1 (40) | kb{} |
| 60: K0 opens | — | — |
| 100: K0 closes | press K0 (100) | kb{A} |
| 150: K0 opens | release K0 (150) | kb{} |

Follows from: Rules 3.16, 3.18.

### TV 3.26 — Losing the link releases the other half's keys *(dynamic)*

Setup: `RA => LShift` on the other half; `K0 => A` on the host half.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: RA closes | press RA (0) | kb{LShift} |
| 50: link lost (detected) | release RA (50) | kb{} |
| 60: K0 closes | press K0 (60) | kb{A} |
| 70: K0 opens | release K0 (70) | kb{} |
| 100: link restored, RA still closed | — | — |
| 130: RA opens | — | — |
| 200: RA closes | press RA (200) | kb{LShift} |

Follows from: Rules 3.16, 3.19.

### TV 3.27 — A tap with a minimum interval *(dynamic)* `[MVP core]`

Setup: `E0.cw => VolumeUp`; the host connection declares a minimum
interval of 10 ms between delivered reports. Assume *L_out* = 1 ms.

| t (ms) | input | committed output | delivered |
|-------:|-------|------------------|-----------|
| 0      | step(E0, cw) | cc{VolumeUp} then cc{} | cc{VolumeUp} at *d* (0 ≤ *d* ≤ 1), then cc{} between *d* + 10 and *d* + 11 |

Follows from: Rule 3.20. (Two reports, in order; only delivery is
delayed.)

### TV 3.28 — Unplugged, then plugged in *(dynamic)* `[MVP core]`

Setup: `K0 => A`, `K1 => LShift`. The host is not connected until 100 ms.

| t (ms) | input | committed output | delivered |
|-------:|-------|------------------|-----------|
| 0      | press K0   | kb{A}          | —                |
| 50     | release K0 | kb{}           | —                |
| 60     | press K1   | kb{LShift}     | —                |
| 100    | (host connects) | —         | kb{LShift}, then cc{} |
| 150    | release K1 | kb{}           | kb{}             |

Follows from: Rule 3.21. (`A` is never typed; the host learns that Shift
is held.)

### TV 3.29 — Report capacity *(dynamic)* `[MVP core]`

Setup: the host has chosen the boot protocol (capacity six host keys).
Keys `KA`…`KG` output `A`…`G`.

| t (ms) | input | committed output | delivered |
|-------:|-------|------------------|-----------|
| 0–50   | press KA … KF (10 ms apart) | kb{A} … kb{A..F} | the same |
| 60     | press KG   | kb{A..G}       | —                |
| 70     | release KG | kb{A..F}       | —                |
| 80     | press KG   | kb{A..G}       | —                |
| 90     | release KC | kb{A, B, D..G} | kb{A, B, D, E, F, G} |

Follows from: Rules 2.15, 3.22. (The tap of `G` at 60–70 never reaches
the host; the `G` held from 80 joins at 90.)

### TV 3.30 — Output backlog overflow *(dynamic)*

Setup: a program the compiler warned about (Rule 3.23): K0 is a behavior
that taps `A` every 0.5 ms while its key is held, and ends its claims when
it is released. The host connection delivers 1000 reports per second; the
queue is smaller than the number of report changes committed while K0 is
held.

| t (ms) | input | committed output |
|-------:|-------|------------------|
| 0      | press K0   | kb{A} then kb{}, and the same every 0.5 ms |
| 40.2   | release K0 | — (the last committed report is kb{}) |

Expected (properties of the delivered reports, since how often the queue
overflows depends on delivery timing): they are delivered in order;
whenever the queue overflows, its contents are replaced by the current
keyboard report and the current consumer report; and the last delivered
keyboard report is `kb{}`, so the host does not see `A` held after K0 is
released. Follows from: Rules 3.20, 3.23.

### TV 3.31 — Indicator follows host state *(dynamic)* `[MVP core]`

Setup: `bind CapsInd = host.caps_lock`; `K0 => CapsLock`.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| 0      | press K0             | kb{CapsLock}        |
| 10     | release K0           | kb{}                |
| 12     | led(CapsLock, on)    | ind(CapsInd, on)    |
| 100    | press K0             | kb{CapsLock}        |
| 110    | release K0           | kb{}                |
| 112    | led(CapsLock, off)   | ind(CapsInd, off)   |

Follows from: Rules 2.5, 3.24, 3.25. (The indicator follows the host's
report of its state, not the key.)

### TV 3.32 — Indicator for a layer, with no flicker *(dynamic)* `[MVP stretch]`

Setup: `state lower: bool = false`; `bind LowerInd = lower`;
`K1 => momentary(lower)`; K2 is a behavior that, when activated, sets
`lower = false` and then `lower = true` at once, then finishes.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| 0      | press K1   | ind(LowerInd, on)  |
| 50     | press K2   | —                  |
| 60     | release K2 | —                  |
| 100    | release K1 | ind(LowerInd, off) |

Follows from: Rule 3.25. (At 50, `lower` changes twice while one event is
processed and ends where it started, so no indicator change is output.)

### TV 3.33 — No input *(dynamic)* `[MVP core]`

Setup: the MVP macropad, `bind CapsInd = host.caps_lock`, no
resident behaviors.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| —      | —     | —               |

Follows from: Rules 3.24 (host state starts false), 3.25 (indicators
count as off), 2.15. (An indicator bound to `!host.caps_lock` would
output `ind(CapsInd, on)` at the start of the run, after the start-up
processing at timestamp 0.)

### TV 3.34 — No flicker across events at one timestamp *(dynamic)* `[MVP stretch]`

Setup: `state lower: bool = false`; `bind LowerInd = lower`;
`K1 => momentary(lower)` and `K3 => momentary(lower)`. At 100 ms one scan
sees K1 released and K3 pressed.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| 0      | press K1   | ind(LowerInd, on)  |
| 100    | release K1 | —                  |
| 100    | press K3   | —                  |
| 150    | release K3 | ind(LowerInd, off) |

Follows from: Rules 3.14, 3.25. (`lower` is false after the release and
true again after the press; bindings are evaluated once timestamp 100 is
finished, when `lower` is true as before.)

### TV 3.35 — Indicator without a binding, or with two *(static)* `[MVP core]`

The hardware layer declares indicators `I0` and `I1`; the behavior layer
has `bind I1 = lower` twice and no binding for `I0`.

Expected: **error** — `I0` has no binding; `I1` has two. Follows from:
Rule 3.25.

### TV 3.36 — A connector position that is not general-purpose *(static)* `[MVP core]`

`FootprintX` declares position `vcc` as power.

```
keys { K0 = direct(FootprintX.vcc, active: low) }
```

Expected: **error** — `vcc` is not a general-purpose position. Follows
from: Rule 3.2.

### TV 3.37 — Arriving exactly at the delivery bound, and just after *(dynamic)*

Setup: split keyboard, *L* = 10 ms. `RA` is on the other half;
`RA => A`. Nothing else happens.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: RA closes | press RA (0) (at 10) | kb{A} |
| 50: RA opens | release RA (50.5) (at 60.5) | kb{} at 50.5 |

Follows from: Rules 3.13, 3.19. (The press arrives at exactly 0 + *L*, so
it is not late and keeps its timestamp. The release arrives 0.5 ms after
50 + *L*, so it is late and is re-stamped 60.5 − *L* = 50.5.)

### TV 3.38 — A late event after an event processed early *(dynamic)*

Setup: split keyboard, *L* = 10 ms. `RA => A` on the other half,
`K0 => B` on the host half. RA's press is delayed on the link.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: RA closes; link delays it | — | — |
| 25: K0 closes | press K0 (25) | kb{B} |
| 30: RA's press arrives | press RA (re-stamped) | kb{A, B} or kb{B, A}, see below |

Expected: the press of RA is late (it arrives after 0 + *L*) and is
re-stamped to the later of 30 − *L* = 20 and the latest timestamp already
processed. If the runtime has already processed K0's press (it may, once
it knows that nothing earlier is still on its way), RA's press gets
timestamp 25 and comes after it; otherwise it gets 20 and comes before
it. Both outcomes keep the boundary sequence in timestamp order; which
one occurs depends on timing that the contract does not fix, because the
event was late. Follows from: Rule 3.13.

### TV 3.39 — Idle scanning without an interrupt *(dynamic)*

Setup: a round-robin matrix without an interrupt pin; the power setting
starts idle scanning after 1 s without activity, scanning every 20 ms
(at multiples of 20 ms) while idle, so *P_idle* = 20 ms. `K0 => A`.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0–2005: no switch active (idle from 1000) | — | — |
| 2005: K0 closes | press K0 (2020) | kb{A} |
| 2100: K0 opens | release K0 (2100) | kb{} |
| 3105: K0 closes, 3112: K0 opens (idle again) | — | — |

Follows from: Rule 3.17. (The first press after idling is seen by the
idle scan at 2020, within *P_idle*; afterwards scanning is active again.
The tap from 3105 to 3112 falls between two idle scans and is missed.)

### TV 3.40 — A stall becomes a loss; the stale release is discarded *(dynamic)*

Setup: split keyboard, *L* = 10 ms, link timeout 100 ms. `RA => LShift`
on the other half.

| physical | boundary | expected output |
|---------:|----------|-----------------|
| 0: RA closes | press RA (0) | kb{LShift} |
| 50: last message from the other half; then RA opens and the link stalls | — | — |
| 150: link lost | release RA (150) | kb{} |
| 170: link back; RA's release from 50 arrives | — (discarded) | — |

Follows from: Rule 3.19. (The made-up release at 150 already released
RA; the stale one would be a second release in a row.)

### TV 3.41 — Resuming delivers the current reports *(dynamic)* `[MVP core]`

Setup: `K0 => LShift`; no remote wakeup.

| t (ms) | input | committed output | delivered |
|-------:|-------|------------------|-----------|
| 0      | press K0   | kb{LShift} | kb{LShift} |
| 10     | suspend    | —          | —          |
| 20     | release K0 | kb{}       | —          |
| 50     | resume     | —          | kb{}, then cc{} |

Follows from: Rules 3.21, 3.24. (The release committed while the host was
suspended is not delivered, but the reports delivered on resume tell the
host that Shift is no longer held.)

### TV 3.42 — Layout names *(static)* `[MVP core]`

```
keys { K0 = … ; K1 = … }
layout { K0 K1 }
layout split { K0 _ K1 }
```

Expected: **error** — the first layout has no name, but the keyboard
declares two layouts. With the first written `layout wide { K0 K1 }`,
the keyboard is accepted; with it written `layout split { K0 K1 }`, it
is an error, since two layouts are named `split`. With the second
layout removed, the unnamed first one is accepted. Follows from: Rule
3.8.

## MVP

Core: hardware declarations and their checks for boards, pins,
direct-pin keys, matrices, layouts, encoders and debounce (Rules
3.1–3.6, 3.8, 3.9, 3.11); the input side of the layer-boundary contract
for a keyboard that is neither split nor power-saving, including keys
held at the start of a run (Rules 3.12–3.16); the delivery of reports
over USB, including the report capacity a host may choose
(Rules 3.20–3.22); host state and indicators (Rules 3.24, 3.25).
Matrices are core because they cost little once direct pins work, and
most keyboards beyond a macropad need them; the MVP hardware profile
itself uses direct pins only.

Not in the MVP: round-robin matrices (Rule 3.7), split keyboards
(Rules 3.10, 3.19), idle scanning and deep sleep (Rules 3.17, 3.18), and
the output backlog (Rule 3.23).

## Decisions and Claude's calls

Decided with the owner:

- A physical key is identified by its name only, declared once with its
  wiring; scan positions never appear in the language. Key attributes
  (hand, position) had a place here; ch. 6 replaces them with ordinary
  functions over physical keys (Rule 6.4). A layout is a grid of key names with gaps, checked row by row,
  so that keymaps keep the visual arrangement of a positional grid
  without positions that can drift. Several layouts per keyboard are
  allowed; choosing among them is ch. 9.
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
  terms, never dropped and never processed in the past.
- Same-timestamp order: host events, releases, encoder steps, presses;
  keys in declaration order within each group.
- Idle scanning happens within a run. Deep sleep ends the run and must be
  declared. Keys held at the start of any run are ignored until
  released; this replaced a first proposal that treated power-on and
  waking differently, whose only reason (a bootloader key) belongs in the
  hardware layer and is handled before the run (ch. 5). After deep sleep
  the user presses something to wake the keyboard, then types.
- Encoders: steps are dropped rather than reversed when the encoder
  turns too fast to read; beyond a reported speed steps may be lost.
  (Refined after review: rotation so fast that three phase changes are
  missed between reads cannot be told from one change backwards, so the
  direction is promised only up to that point; see Rule 3.15.)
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
  a warning, since every key must appear in it. Whether a key absent from
  all of several layouts is a warning is left to ch. 9.
- Indicator bindings are evaluated once the processing of each event or
  timer is complete, so an indicator never flickers within a timestamp;
  their changes come after the report changes of the same processing.
- Host state (host LEDs and `suspended`) is a built-in read-only state,
  updated before a host event is delivered, so that indicator bindings
  can show host LEDs without a resident behavior (which the MVP lacks).
- After resuming, the current reports are delivered; if the key that
  woke the host is still held at that moment, the host sees it held.
- Matrices are in the MVP core although the MVP hardware profile uses
  direct pins only (see MVP). The report capacity of the boot protocol is
  in the MVP core too, since any host may choose that protocol.
- Rule 2.15 in ch. 2 now refers to this chapter for which report changes
  reach the host, and ch. 2's open question on same-timestamp order
  points to Rule 3.14. Rule 2.8 now names indicator bindings, beside the
  keymap, as declarations of the behavior layer that are not behaviors.
- *After a fresh-reader review:*
  - Every output, not only a timeout, may wait up to *L* for earlier
    events still on their way, since events are processed in timestamp
    order (Rule 3.13). An earlier explanation to the owner said that
    event-driven outputs are not delayed; that was wrong. With eager
    debounce on a keyboard that is not split, the wait is about one scan.
  - The claim that hardware settings never change meaning holds under
    stated assumptions: switch states last longer than their debounce
    duration, and no event is late (Overview, Rules 3.12, 3.13).
  - Late events that arrive together keep their original order, so a
    key's press and release are never swapped (Rule 3.13).
  - A link counts as lost after a link timeout; events of the other half
    that arrive after the loss are discarded, so a stale release cannot
    follow the made-up one (Rule 3.19).
  - Host events are timestamped when the host half receives them
    (Rule 3.12).
  - Idle scanning without an interrupt may miss a press shorter than the
    idle scan period, and says so in the build report (Rule 3.17).
  - Physical time is ideal real time; clock error counts toward *P*.
  - Indicator bindings are evaluated once per timestamp, so they do not
    flicker across several events at one timestamp (Rule 3.25).
  - On connecting or resuming, the reports delivered are those after
    everything at that timestamp is processed, even if empty
    (Rule 3.21).
  - The keymap does not read host state (Rule 3.24).
  - Encoder resolution counts phase changes per detent (Rule 3.9).
  - Principles 1.5, 1.8 and 1.9 are revised alongside this chapter; see
    ch. 1.

## Open questions left

- Further scan methods: shift registers, I/O expanders, and Hall-effect
  switches, whose "pressed" is a threshold on a travel distance (possibly
  with rapid trigger) and would need the contract extended.
- The electrical assumptions about round-robin matrices (for instance,
  that diodes rule out ghosting for every combination of keys) are taken
  from published designs and need checking on real hardware; neither the
  owner nor Claude has built one.
- Choosing among several layouts, and whether a key absent from all of
  them is a warning (ch. 9).
- Reusing the declarations of one half for the other (for reversible
  circuit boards), and packaging boards, connectors and MCUs as libraries
  (ch. 9).
- The grid shorthand for matrix wiring and inline board declarations are
  illustrative; their syntax is ch. 10.
- How a duplex key states its diode direction (ch. 10). The direction
  could be an explicit argument, as in the examples, or follow from the
  order of the two pins, since membership already tells rows from
  columns. Claude prefers the explicit argument: a pin order written the
  wrong way round would be accepted silently as a key facing the other
  way.
- Which key attributes exist and how behaviors read them: settled in
  ch. 6 (Rule 6.4: there are no attributes; facts about keys are
  functions over `PhysicalKey`); writing them as a grid: settled in
  ch. 7 (Rule 7.3).
- The static analysis that bounds bursts of report changes and finds
  sustained overproduction, and its verdicts: settled in ch. 6 (Rule
  6.23).
- Entering the bootloader, including by holding a key at power-on, and
  for one half of a split keyboard: settled in ch. 5 (Rules 5.9–5.11).
- Wireless host connections, with their connection events and profiles
  (later revision).
- Indicators with brightness, color or animation are out of scope, like
  RGB lighting.
