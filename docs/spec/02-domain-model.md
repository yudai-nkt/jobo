# 2. Domain model

> Status: draft. Syntax in this chapter is illustrative until ch. 10 is
> approved.

## Overview

This chapter fixes the vocabulary of Jobo before any syntax: what goes in
(events from physical keys, encoders and the host), what comes out
(reports to the host), how time is measured, what state a keyboard has,
and how an input is connected to the behaviour that handles it. Every
later chapter uses these terms.

Two choices shape the rest of the specification:

- **Inputs and outputs are different kinds of thing.** A physical key is a
  position on the keyboard; what the host receives is a key of the
  *host's* keyboard, described by the USB HID standard. Jobo never
  confuses the two, and neither is encoded as a plain integer
  (Principle 1.3).
- **The core is small.** There is no built-in notion of "layer" or of an
  "action" separate from behaviours. Layers are declared state plus a
  keymap that reads it (ch. 7 provides the familiar shorthand), and "what
  a key does" is always a behaviour (Principle 1.4).

## Concepts

- **Run** — one execution of a program, from power-on or reset until
  power-off or the next reset. Suspend and resume happen within a run.
- **Physical key** — a switch position declared in the hardware layer
  (ch. 3). It identifies *where* something was pressed, not what it
  means.
- **Encoder** — a rotary encoder declared in the hardware layer. Its
  rotation arrives as *steps*: one per detent (the click felt when
  turning it), clockwise (`cw`) or counter-clockwise (`ccw`).
- **Input source** — a physical key, or one direction of an encoder
  (written `E0.cw`, `E0.ccw`). Input sources are what a keymap maps.
- **Input event** — something that happened, as delivered to the
  behaviour layer: a press or release of a physical key, an encoder step,
  or a host event. Every input event has a timestamp.
- **Host event** — an input event that comes from the host rather than
  from the keyboard's hardware: a change of the host's keyboard LED state
  (Caps Lock, Num Lock, Scroll Lock, Compose, Kana), suspend, and resume.
- **Semantic time** — the time scale on which the specification defines
  meaning: a non-negative integer number of microseconds since the start
  of the run, which never wraps around. It is a device for stating rules
  and test vectors; programs cannot read it.
- **Duration** — a length of time, the only time-related type programs
  see. Written with a unit: `500us`, `200ms`, `1s`.
- **Output item** — something the keyboard can report to the host as
  held. USB HID identifies each kind of key by a number called a *usage*,
  grouped into *pages*. Jobo's output items are:
  - a **key**: a usage on the HID keyboard page other than the eight
    modifiers, e.g. `A`, `Equal`, `Backspace`;
  - a **modifier**: one of `LCtrl`, `LShift`, `LAlt`, `LGui`, `RCtrl`,
    `RShift`, `RAlt`, `RGui`;
  - a **consumer control**: a usage on the HID consumer page, e.g.
    `VolumeUp`, `PlayPause`.
- **Stroke** — an optional key together with two sets of modifiers:
  those it **adds** and those it **suppresses** while it is held.
  `LShift + Equal` adds `LShift`; "`Delete` suppressing both Shifts"
  removes `LShift` and `RShift` while it is held.
- **Host-layout constants** — standard-library names for strokes that
  produce a given character on a given host keyboard layout, e.g.
  `us.Plus = LShift + Equal` for a US layout and `jis.Plus` for a
  Japanese one. They are ordinary constants, not part of the core
  (ch. 8).
- **Hold** — the fact that a particular activation (below) is currently
  holding an output item or a stroke. Holds, not output items, are what
  the keyboard's output state consists of.
- **Report** — what the host receives: a **keyboard report** (a set of
  modifiers and a set of keys) and a **consumer report** (a set of
  consumer controls). The current reports are derived from the current
  holds. Pointer reports are reserved for a later revision.
- **Output event** — something the keyboard does that is observable from
  outside. In this chapter the only output events are *report changes*:
  sending a new keyboard or consumer report. Later chapters add others
  (e.g. indicator LEDs in ch. 3, entering the bootloader in ch. 5).
- **Observable output** — the timed sequence of output events. Several
  may share a timestamp; they are still in a definite order. Output
  events are the *committed* outputs of ch. 1 (once output, they cannot
  be taken back; ch. 4 defines what is pending before that). Together
  with the input events, they form the *observable behaviour* of ch. 1,
  observed at the boundary between the hardware layer and the behaviour
  layer.
- **Tap** — beginning a hold and ending it straight away (Rule 2.9).
- **Shared state** — named variables declared by the program, each with a
  type that has finitely many values (such as `bool` or an enumeration)
  and an initial value, e.g. `state lower: bool = false`.
- **Keymap** — a function that chooses a behaviour from an input source
  and the current shared state.
- **Behaviour** — a program that reacts to input events and time by
  performing effects; a value that can be passed as an argument. Defined
  in ch. 4, including when a behaviour *finishes* and how events are
  *delivered* to it.
- **Effect** — a primitive operation a behaviour can perform: beginning
  or ending a hold, waiting for events or time, holding back events,
  reading or writing shared state. The catalogue is fixed in ch. 5.
- **Activation** — a running instance of a behaviour. It is started by a
  press of an input source that no running activation takes, or, for a
  resident behaviour, at the start of a run.
- **Resident behaviour** — a behaviour declared at the top level of a
  program that is activated at the start of a run, without any key being
  pressed, and keeps running until it finishes. Resident behaviours react
  to things no single key owns: host events, or presses of any key.

**Core concepts.** The concepts above that are built into the language
(Principle 1.3) are: physical keys, encoders and input sources; input and
host events; durations; output items and strokes; shared state; keymaps;
behaviours, effects, activations and resident behaviours. Semantic time,
holds, reports and output events are part of the meaning but are not
values a program handles directly. Layers, characters, "actions", points
in time, and the decision between tap and hold are **not** core: layers
are defined in ch. 7, characters by host-layout constants, and tap-hold
decisions by standard-library behaviours (ch. 8).

## Rules

### Rule 2.1: Kinds are distinct `[MVP core]`

Physical keys, encoders, input sources, output items and strokes are
distinct kinds of value. No physical key is an output item or converts to
one, and none of them is an integer. Using one where another is expected
is a static error, with exactly two exceptions, both shorthands: a key
may stand for a stroke (Rule 2.6), and an output item or stroke may stand
for a behaviour (Rule 2.15).

### Rule 2.2: Input events and their processing `[MVP core]`

The input events are:

- `press(k)` and `release(k)` for a physical key *k*;
- `step(e, cw)` and `step(e, ccw)` for an encoder *e*;
- host events: `led(l, on)` and `led(l, off)` for each host LED *l*,
  `suspend`, and `resume`.

Every input event has a timestamp in semantic time. The input events of
a run form one sequence, totally ordered; how events with the same
timestamp are ordered is fixed by the layer-boundary contract (ch. 3) and
ch. 4. The layer-boundary contract also guarantees that, for each
physical key, presses and releases alternate, starting with a press.

Events are processed one at a time, in this order. Processing an event
means that every activation it reaches reacts to it until each is waiting
again or has finished, including any activation the event starts; only
then is the next event processed. (Ch. 4 defines this precisely; timers
expiring are processed in the same order, at their timestamps.)

### Rule 2.3: Semantic time `[MVP core]`

Timestamps in semantic time are non-negative integers counting
microseconds from the start of the run. Semantic time never wraps
around. No construct lets a program read a timestamp, including the
timestamp of an event it has received, or "the current time".

*Consequences:* a program deals with time only through durations — by
waiting for a duration and by racing events against such waits (ch. 4).
How an implementation represents time (e.g. 32-bit or 64-bit counters) is
its own choice (Principle 1.8), but it must give the meaning defined here
for every duration up to the maximum duration (ch. 6).

### Rule 2.4: Durations `[MVP core]`

A duration is written as a non-negative integer with one of the units
`us`, `ms` and `s`, and denotes that many microseconds exactly
(`1ms` = 1000 µs, `1s` = 1000000 µs). A bare number is not a duration.
Durations can be compared, added to and subtracted from durations, and
multiplied by an integer on either side (`2 * 200ms` = `200ms * 2`).
Adding a number to a duration, or multiplying two durations, is a static
error. The maximum duration, and the result of arithmetic that exceeds it
or goes below zero (including multiplication by a negative integer), are
fixed in ch. 6.

### Rule 2.5: Output items `[MVP core]`

Every key, modifier and consumer control that the specification lists
(ch. 6) is a distinct output item. Left and right modifiers are
distinct. There is no limit on which output item may appear where an
output item is expected; in particular, no output item is excluded from
any position because of how it would be encoded.

### Rule 2.6: Strokes `[MVP core]`

A stroke is a triple (*key*, *add*, *suppress*): *key* is a key or
nothing, and *add* and *suppress* are sets of modifiers that must be
disjoint. Strokes are formed as follows:

- A key *x* on its own denotes the stroke (*x*, ∅, ∅).
- For a modifier *m* and *x* a modifier, key or stroke, *m* `+` *x*
  denotes the stroke obtained from *x* by adding *m* to its *add* set; a
  modifier *x* here counts as the keyless stroke (nothing, {*x*}, ∅).
  Adding a modifier already in *add* changes nothing.
- A stroke with suppressed modifiers is written with a constructor
  (illustrative: `stroke(Delete, suppress: {LShift, RShift})`).

A stroke whose *add* and *suppress* sets share a modifier is a static
error, however it was formed (e.g. adding `LShift` to a stroke that
suppresses it). Consumer controls take no modifiers: combining one with a
modifier is a static error. Characters are not values of the core
language: a character on a given host layout is reached through
host-layout constants.

*Reading:* a stroke is "this key (if any), with these modifiers forced on
and those forced off". ∅ is the empty set, so a plain key forces nothing.
`LShift + Equal` is (`Equal`, {`LShift`}, ∅); `LCtrl + LShift` is the
keyless stroke (nothing, {`LCtrl`, `LShift`}, ∅), which holds Ctrl and
Shift together.

### Rule 2.7: Holds `[MVP core]`

An activation may hold output items (keys, modifiers, consumer controls)
and strokes. Each hold belongs to exactly one activation. Holds begin and
end through *hold changes*; all hold changes of a run form one sequence,
totally ordered, and "more recently begun" refers to position in that
sequence, not to timestamps (which several holds may share). Several
activations may hold the same output item at the same time, and one
activation may hold the same item more than once; each hold is separate,
and ending one does not end another. An activation's holds end when it
ends them, and at the latest when the activation finishes (ch. 4);
ending all remaining holds of a finishing activation is a single hold
change.

### Rule 2.8: Reports are derived from holds `[MVP core]`

After every hold change, the current reports are computed from the
current holds:

- The keyboard report's **keys** are the keys of all held keys and held
  strokes.
- For each modifier *m*, consider the holds that **mention** *m*: a held
  modifier *m*, or a held stroke whose *add* or *suppress* contains *m*.
  *m* is in the keyboard report if and only if the most recently begun
  of these holds is a held modifier *m* or a stroke that adds *m*. If no
  hold mentions *m*, *m* is not in the report.
- The consumer report is the set of all held consumer controls.

*Reading:* a key or consumer control is reported as long as at least one
hold holds it, so releasing one of two keys that both hold `A` does not
release `A`. For modifiers, the newest hold that has an opinion about a
modifier wins: if Shift is held and a key that suppresses Shift is
pressed later, Shift is not reported while that key is held; when that
key is released, Shift comes back because the older hold still mentions
it. A stroke's suppression therefore lasts exactly as long as its hold;
how long a tap's hold lasts is decided in ch. 4.

### Rule 2.9: Report changes `[MVP core]`

Before the first output of a run, both reports count as empty. After each
hold change, each current report that differs from the last one output
is output as a report change, with the timestamp of the hold change; if
both differ, the keyboard report comes first. A hold change that leaves
both reports unchanged outputs nothing, except as in Rule 2.10. Report
changes at the same timestamp keep their order; the layer-boundary
contract (ch. 3) ensures that each of them reaches the host.

To **tap** an output item or stroke is to begin holding it and, as the
next hold change at the same timestamp, end that hold. What this outputs
follows from Rules 2.8–2.10: usually a report with the item and then one
without it, but nothing if the item stays reported because another hold
holds it.

### Rule 2.10: Re-pressing a held key or consumer control `[MVP core]`

If a hold change begins a hold of a key or consumer control (or of a
stroke with that key) while it is already in the corresponding report
because of another hold, the output is first the last report output with
that item removed, and then the report computed by Rule 2.8, both at the
timestamp of the change. Modifiers are never re-pressed.

*Reading:* the host sees a new press, so a second source typing a key
that is already held really types it again, and a volume step taken
while another key holds `VolumeUp` still raises the volume. Any modifier
change made by the same hold appears with the new press, not with the
removal. Modifiers only change the meaning of other keys, so beginning a
second hold of one has no visible effect.

### Rule 2.11: Host events are inputs `[MVP core]`

Host events are input events like any other: they are delivered to
behaviours that wait for them, typically resident behaviours (Rule 2.16;
delivery rules in ch. 4), and they never change the reports by
themselves. Automatic key repeat performed by the host while a key is
reported is not part of a program's meaning.

### Rule 2.12: Shared state `[MVP stretch]`

A program may declare shared state variables. Each has a name, a type
with finitely many values and an initial value, and holds its initial
value at the start of a run. Reading and writing shared state are effects
(ch. 5).

### Rule 2.13: Keymap `[MVP core]`

A program has a keymap: a function from an input source and the values of
the shared state to a behaviour. It must give a behaviour for every input
source declared in the hardware layer and every combination of state
values; a keymap that leaves a case uncovered is a static error. The
keymap performs no effects; it only selects. Layers are not part of the
core; ch. 7 defines them by translation into shared state and a keymap.

### Rule 2.14: Activation at press time `[MVP core]`

When a press of an input source *s* is not taken by a running activation
(ch. 4 decides when one takes it), the keymap is applied, once, to *s* and
to the shared state as left by all earlier events (Rule 2.2); the
resulting behaviour is activated and receives the press.

The release that matches a press is always delivered to the activation
that received the press, whatever the shared state is by then; ch. 4 may
deliver it to other activations as well, but never instead. If that
activation has already finished, the release has no effect on it.

An encoder step `step(e, d)` is processed as two consecutive events, a
press and then a release of the input source `e.d`, both at the step's
timestamp, with no other event between them. They are handled exactly
like a physical key's press and release.

*Consequences:* a key cannot get stuck because the state changed between
press and release. A behaviour that should react to state changes while
its key is held reads the state itself.

### Rule 2.15: What a key does is a behaviour `[MVP core]`

There is no separate notion of "action". Wherever a behaviour is
expected, an output item or stroke *x* may be written instead; it is
shorthand for the behaviour that begins holding *x* when activated, ends
that hold when the release of its press is delivered, and then finishes.

*Consequences:* anything that takes behaviours as arguments — a tap-hold
policy's tap and hold, a combo's result — accepts any behaviour,
including another tap-hold or a change of shared state, with no limit on
nesting other than those of ch. 4 and Principle 1.11. Written for an
encoder direction, `VolumeUp` taps `VolumeUp` once per step.

### Rule 2.16: Resident behaviours

A program may declare a fixed number of resident behaviours at its top
level. At the start of a run, before any input event is processed, each
is activated once, at timestamp 0: in declaration order within a module,
and across modules in an order fixed by ch. 9. A resident activation is
an ordinary activation in every respect except how it starts: it can wait
for any input event, including host events and presses or releases of
any input source, read and write shared state, and hold output items, and
ch. 4 gives it no delivery rules of its own (Principle 1.6). It receives
no release of its own, and it never prevents a release from reaching the
activation that received the press (Rule 2.14). Resident behaviours
cannot be created while the program runs.

*Consequences:* behaviours that belong to no single key — reacting to
the host's Caps Lock state, watching every key press for a "typing
quickly" state, or ending Caps Word when a space is typed — are written
as resident behaviours. Their number is known at compile time
(Principle 1.11).

## Examples

The examples use illustrative syntax. `tap_or_hold` and `momentary` are
explained in the test-vector vocabulary below.

**Same physical key, different outputs, chosen by state.**
`[MVP stretch]`

```
state lower: bool = false

keymap(src) = match (src, lower) {
  (K0, false) => A
  (K0, true)  => LeftBracket
  (K1, _)     => momentary(lower)
  (E0.cw, _)  => VolumeUp
  (E0.ccw, _) => VolumeDown
  ...
}
```

**Tri-layer and a game mode without special features.** `[MVP stretch]`

```
state lower:  bool = false
state raise:  bool = false
state gaming: bool = false

keymap(src) = match (gaming, lower, raise) {
  (true,  _,     _    ) => gaming_map(src)   // plain keys, no tap-hold
  (false, true,  true ) => adjust_map(src)
  (false, true,  false) => lower_map(src)
  (false, false, true ) => raise_map(src)
  (false, false, false) => base_map(src)
}
```

**Characters through host-layout constants.** `us.Plus` and `jis.Plus`
are strokes defined in the standard library; switching the host layout
is a matter of which module is imported (ch. 9).

**Time as races, not clocks.** "Tap again within 150 ms to hold the tap
key" is written as a behaviour that, after a tap, waits for whichever
comes first: another press of its key, or 150 ms passing (ch. 4).

**Behaviour that belongs to no key.** A resident behaviour keeps a
`typing: bool` state: on every press of any input source it sets
`typing = true`, and when 150 ms pass without a press it sets it back to
`false`. A tap-hold behaviour can read `typing` to avoid becoming a hold
in the middle of fast typing. (`loop`, `await`, `first_of` and
`any_press` are ch. 4 vocabulary.)

```
state typing: bool = false

resident behavior track_typing() {
  loop {
    match await first_of(any_press(), after(150ms)) {
      any_press => typing = true
      timeout   => typing = false
    }
  }
}
```

## Negative examples

Each is a static error; see TV 2.22–2.28, TV 2.30 and TV 2.31.

- A physical key used as an output: `K0 => K1`.
- A bare number used as a duration: `after(200)`.
- A stroke that adds and suppresses the same modifier, directly or by
  adding a modifier to a stroke that suppresses it.
- A keymap that does not cover a combination of state values, or an
  input source.
- A behaviour that tries to read the timestamp of an event.
- Arithmetic that mixes durations and plain numbers wrongly:
  `200ms + 5`, `200ms * 200ms`.
- A consumer control with a modifier: `LShift + VolumeUp`.

## Test vectors

Notation for outputs: `kb{…}` is a keyboard report change (the new
report's modifiers and keys), `cc{…}` a consumer report change; `kb{}` is
an empty keyboard report. Several outputs in one row happen at the same
timestamp, in the order listed. `—` means no output. Times are in
milliseconds (1 ms = 1000 µs of semantic time); "start" is the start of
the run. Timeout boundaries are not part of this chapter; they are
covered in ch. 4.

Vocabulary used in setups (illustrative; defined in later chapters):

- `tap_or_hold(tap: x, hold: y, term: d)` — a standard-library tap-hold
  behaviour (ch. 8). Here only one case is used: if its key is released
  before *d* has passed, it taps *x* at the release.
- `momentary(s)` — sets the `bool` state *s* to true when activated and
  back to false when its key is released, then finishes.
- `stroke(key, add: …, suppress: …)` — the stroke constructor of
  Rule 2.6.
- `after(d)` — waits for duration *d* (ch. 4).
- "A behaviour that …" / "a resident behaviour that …" — a behaviour
  written by hand (ch. 4, Rule 2.16) that does exactly what is
  described.

### TV 2.1 — One physical key, two outputs by state *(dynamic)* `[MVP stretch]`

Setup (illustrative syntax): the first example above.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{A}               |
| 50     | release K0 | kb{}                |
| 100    | press K1   | —                   |
| 150    | press K0   | kb{LeftBracket}     |
| 200    | release K0 | kb{}                |
| 250    | release K1 | —                   |

Follows from: Rules 2.1, 2.7, 2.8, 2.9, 2.12 (initial value `false`),
2.13, 2.14, 2.15.

### TV 2.2 — Any stroke can be a tap *(dynamic)* `[MVP stretch]`

Setup (illustrative syntax):
`K0 => tap_or_hold(tap: us.Plus, hold: LCtrl, term: 200ms)`.

| t (ms) | input      | expected output                    |
|-------:|------------|------------------------------------|
| 0      | press K0   | —                                  |
| 120    | release K0 | kb{LShift, Equal} then kb{}        |

Follows from: Rules 2.6, 2.7, 2.8, 2.9 (tap), 2.14, 2.15. (Tapping
outputs `+` on a US host; no part of the tap stroke is lost.)

### TV 2.3 — Any state value can be used anywhere *(dynamic)* `[MVP stretch]`

Setup (illustrative syntax): `state layer: L0 | L1 | … | L17 = L0`. K0 is
a behaviour that holds `RAlt` and sets `layer = L17` when activated, and
when its key is released sets `layer = L0` and finishes. K1 is `A` when
`layer` is `L0` and `B` when it is `L17`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{RAlt}            |
| 50     | press K1   | kb{RAlt, B}         |
| 100    | release K1 | kb{RAlt}            |
| 150    | release K0 | kb{}                |

Follows from: Rules 2.7, 2.8, 2.9, 2.12, 2.13, 2.14, 2.15. (`L17` stays
`L17`.)

### TV 2.4 — Two holds of one modifier *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => LShift`, `K1 => LShift`, `K2 => A`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | kb{LShift}            |
| 10     | press K1   | —                     |
| 20     | release K1 | —                     |
| 30     | press K2   | kb{LShift, A}         |
| 40     | release K2 | kb{LShift}            |
| 50     | release K0 | kb{}                  |

Follows from: Rules 2.7, 2.8, 2.9, 2.10 (modifiers are not re-pressed),
2.14, 2.15.

### TV 2.5 — Re-pressing a held key *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => A`, `K1 => A`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | kb{A}                 |
| 50     | press K1   | kb{} then kb{A}       |
| 80     | release K1 | —                     |
| 120    | release K0 | kb{}                  |

Follows from: Rules 2.6 (a key alone is a stroke), 2.7, 2.8, 2.9, 2.10,
2.14, 2.15.

### TV 2.6 — Strokes add modifiers *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => LCtrl`, `K1 => LShift + Equal`.

| t (ms) | input      | expected output               |
|-------:|------------|-------------------------------|
| 0      | press K0   | kb{LCtrl}                     |
| 50     | press K1   | kb{LCtrl, LShift, Equal}      |
| 100    | release K1 | kb{LCtrl}                     |
| 150    | release K0 | kb{}                          |

Follows from: Rules 2.6, 2.7, 2.8, 2.9, 2.14, 2.15.

### TV 2.7 — Strokes suppress modifiers *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => LShift`,
`K1 => stroke(Delete, suppress: {LShift, RShift})`.

| t (ms) | input      | expected output        |
|-------:|------------|------------------------|
| 0      | press K0   | kb{LShift}             |
| 50     | press K1   | kb{Delete}             |
| 100    | release K1 | kb{LShift}             |
| 150    | release K0 | kb{}                   |

Follows from: Rules 2.6, 2.7, 2.8, 2.9, 2.14, 2.15. (The host sees
`Delete` without Shift.)

### TV 2.8 — The newest hold decides a modifier *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => LShift + Equal`,
`K1 => stroke(Semicolon, suppress: {LShift, RShift})`.

| t (ms) | input      | expected output                    |
|-------:|------------|------------------------------------|
| 0      | press K0   | kb{LShift, Equal}                  |
| 30     | press K1   | kb{Equal, Semicolon}               |
| 60     | release K0 | kb{Semicolon}                      |
| 90     | release K1 | kb{}                               |

Follows from: Rules 2.6, 2.7, 2.8, 2.9, 2.14, 2.15. (At 30 ms the two
strokes need opposite Shift states and a keyboard report can carry only
one. The newer stroke wins because the key just pressed is the one being
typed. The already-held `Equal` loses its Shift, but on a US host the
host typed `+` when it was pressed at 0 ms and types nothing new for
it.)

### TV 2.9 — Release reaches the activation of the press *(dynamic)* `[MVP stretch]`

Setup (illustrative syntax): the first example above (K1 is
`momentary(lower)`).

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K1   | —                   |
| 50     | press K0   | kb{LeftBracket}     |
| 60     | release K1 | —                   |
| 70     | release K0 | kb{}                |

Follows from: Rules 2.7, 2.8, 2.9, 2.12, 2.13, 2.14, 2.15.
(`LeftBracket` is released although `lower` is already false at 70 ms;
nothing is left held.)

### TV 2.10 — Encoder steps to a consumer control *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `E0.cw => VolumeUp`, `E0.ccw => VolumeDown`.

| t (ms) | input           | expected output                 |
|-------:|-----------------|---------------------------------|
| 0      | step(E0, cw)    | cc{VolumeUp} then cc{}          |
| 30     | step(E0, cw)    | cc{VolumeUp} then cc{}          |
| 60     | step(E0, ccw)   | cc{VolumeDown} then cc{}        |

Follows from: Rules 2.2, 2.5, 2.7, 2.8, 2.9, 2.13, 2.14 (a step is a
press and a release), 2.15.

### TV 2.11 — Re-pressing a held consumer control *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => VolumeUp`, `E0.cw => VolumeUp`.

| t (ms) | input           | expected output             |
|-------:|-----------------|-----------------------------|
| 0      | press K0        | cc{VolumeUp}                |
| 50     | step(E0, cw)    | cc{} then cc{VolumeUp}      |
| 100    | release K0      | cc{}                        |

Follows from: Rules 2.7, 2.8, 2.9, 2.10, 2.14, 2.15. (At 50 ms the
step's own hold ends straight away, but `K0` still holds `VolumeUp`, so
that ending outputs nothing.)

### TV 2.12 — Host events produce no output by themselves *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => A`; no behaviour waits for host
events.

| t (ms) | input                  | expected output |
|-------:|------------------------|-----------------|
| 0      | led(CapsLock, on)      | —               |
| 50     | press K0               | kb{A}           |
| 100    | release K0             | kb{}            |

Follows from: Rules 2.2, 2.7, 2.8, 2.9, 2.11, 2.14, 2.15. (Whether the
host types `A` or `a` is up to the host.)

### TV 2.13 — Tap at a single timestamp *(dynamic)* `[MVP core]`

Setup (illustrative syntax): K0 is a behaviour that taps `A` when
activated and then finishes.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{A} then kb{}     |
| 50     | release K0 | —                   |

Follows from: Rules 2.7, 2.8, 2.9 (tap), 2.14 (the release reaches a
finished activation).

### TV 2.14 — No input *(dynamic)* `[MVP core]`

Setup (illustrative syntax): any program without resident behaviours.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| —      | —     | —               |

Follows from: Rules 2.9, 2.14. (No activation starts, so there are no
hold changes and no output.)

### TV 2.15 — Two holds begun at one timestamp *(dynamic)* `[MVP core]`

Setup (illustrative syntax): K0 is a behaviour that, when activated,
first holds `LShift` and then, at the same timestamp, holds
`stroke(Equal, suppress: {LShift})`; it finishes when its key is
released.

| t (ms) | input      | expected output            |
|-------:|------------|----------------------------|
| 0      | press K0   | kb{LShift} then kb{Equal}  |
| 50     | release K0 | kb{}                       |

Follows from: Rules 2.6, 2.7 (order, not timestamp; finishing ends both
holds in one change), 2.8, 2.9, 2.14.

### TV 2.16 — A finishing activation ends several holds at once *(dynamic)* `[MVP core]`

Setup (illustrative syntax): K0 is a behaviour that holds `A` and then
`VolumeUp` when activated, and finishes when its key is released.

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | kb{A} then cc{VolumeUp}  |
| 50     | release K0 | kb{} then cc{}           |

Follows from: Rules 2.7, 2.8, 2.9 (keyboard report first), 2.14.

### TV 2.17 — Re-press together with a modifier change *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => A`, `K1 => LShift + A`.

| t (ms) | input      | expected output               |
|-------:|------------|-------------------------------|
| 0      | press K0   | kb{A}                         |
| 50     | press K1   | kb{} then kb{LShift, A}       |
| 100    | release K1 | kb{A}                         |
| 150    | release K0 | kb{}                          |

Follows from: Rules 2.6, 2.7, 2.8, 2.9, 2.10, 2.14, 2.15.

### TV 2.18 — A keyless stroke *(dynamic)* `[MVP core]`

Setup (illustrative syntax): `K0 => LCtrl + LShift`, `K1 => Escape`.

| t (ms) | input      | expected output                  |
|-------:|------------|----------------------------------|
| 0      | press K0   | kb{LCtrl, LShift}                |
| 50     | press K1   | kb{LCtrl, LShift, Escape}        |
| 100    | release K1 | kb{LCtrl, LShift}                |
| 150    | release K0 | kb{}                             |

Follows from: Rules 2.6, 2.7, 2.8, 2.9, 2.14, 2.15.

### TV 2.19 — A resident behaviour reacts to a host event *(dynamic)*

Setup (illustrative syntax): `K0 => A`; a resident behaviour that taps
`CapsLock` whenever `led(CapsLock, on)` arrives (so Caps Lock can never
stay on).

| t (ms) | input                  | expected output          |
|-------:|------------------------|--------------------------|
| 0      | led(CapsLock, on)      | kb{CapsLock} then kb{}   |
| 10     | led(CapsLock, off)     | —                        |
| 50     | press K0               | kb{A}                    |
| 100    | release K0             | kb{}                     |

Follows from: Rules 2.7, 2.8, 2.9 (tap), 2.11, 2.14, 2.15, 2.16.

### TV 2.20 — A resident behaviour outputs without input *(dynamic)*

Setup (illustrative syntax): a resident behaviour that taps `F13` when
activated and then finishes.

| t (ms) | input | expected output        |
|-------:|-------|------------------------|
| start  | —     | kb{F13} then kb{}      |

Follows from: Rules 2.7, 2.8, 2.9 (tap), 2.16 (activated at timestamp 0
before any input).

### TV 2.21 — Two resident behaviours start in order *(dynamic)*

Setup (illustrative syntax): in one module, resident behaviour R1 holds
`LShift`; R2, declared after it, holds
`stroke(Equal, suppress: {LShift})`. Neither finishes.

| t (ms) | input | expected output             |
|-------:|-------|-----------------------------|
| start  | —     | kb{LShift} then kb{Equal}   |

Follows from: Rules 2.6, 2.7, 2.8, 2.9, 2.16 (declaration order).

### TV 2.22 — Physical key used as output *(static)* `[MVP core]`

```
keymap(src) = match src { K0 => K1, ... }
```

Expected: **error** — `K1` is a physical key; a behaviour or output item
is expected. Follows from: Rule 2.1.

### TV 2.23 — Bare number as duration *(static)* `[MVP core]`

```
after(200)
```

Expected: **error** — `200` has no unit. Follows from: Rule 2.4.

### TV 2.24 — Stroke that adds and suppresses one modifier *(static)* `[MVP core]`

```
stroke(Equal, add: {LShift}, suppress: {LShift})
```

Expected: **error** — `LShift` is both added and suppressed. Follows
from: Rule 2.6.

### TV 2.25 — Adding a suppressed modifier *(static)* `[MVP core]`

```
LShift + stroke(Delete, suppress: {LShift, RShift})
```

Expected: **error** — the result would both add and suppress `LShift`.
Follows from: Rule 2.6.

### TV 2.26 — Keymap missing a state combination *(static)* `[MVP stretch]`

```
keymap(src) = match (lower, raise) {
  (true,  false) => lower_map(src)
  (false, true)  => raise_map(src)
  (false, false) => base_map(src)
}
```

Expected: **error** — no behaviour for `(true, true)`. Follows from:
Rule 2.13.

### TV 2.27 — Keymap missing an input source *(static)* `[MVP core]`

Hardware layer declares physical key K0 and encoder E0.

```
keymap(src) = match src {
  K0    => A
  E0.cw => VolumeUp
}
```

Expected: **error** — no behaviour for `E0.ccw`. Follows from:
Rule 2.13.

### TV 2.28 — Reading the timestamp of an event *(static)* `[MVP core]`

```
behavior b() {
  let e = await any_press()
  let t = e.time
}
```

Expected: **error** — input events received by a behaviour have no
readable timestamp. Follows from: Rule 2.3.

### TV 2.29 — Duration arithmetic *(static)* `[MVP core]`

```
after(200ms * 2)
after(2 * 200ms)
after(1s + 500ms)
after(1s - 200ms)
```

Expected: **accepted**. Follows from: Rule 2.4.

### TV 2.30 — Wrong duration arithmetic *(static)* `[MVP core]`

```
after(200ms + 5)
after(200ms * 200ms)
```

Expected: **error** (each line) — a number added to a duration; two
durations multiplied. Follows from: Rule 2.4.

### TV 2.31 — Consumer control with a modifier *(static)* `[MVP core]`

```
K0 => LShift + VolumeUp
```

Expected: **error** — consumer controls take no modifiers. Follows from:
Rule 2.6.

### TV 2.32 — Any output item is accepted anywhere *(static)* `[MVP stretch]`

```
K0 => tap_or_hold(tap: us.Plus, hold: RCtrl, term: 200ms)
K1 => tap_or_hold(tap: VolumeUp, hold: momentary(gaming), term: 200ms)
```

Expected: **accepted**. Follows from: Rules 2.1, 2.5, 2.6, 2.15.

## MVP

Core: physical keys, encoders and input sources, input and host events,
semantic time, durations, output items, strokes, holds, reports,
re-pressing, keymaps, activation, behaviours in place of actions
(Rules 2.1–2.11, 2.13–2.15). Stretch: shared state (Rule 2.12), which the
MVP needs only for layers. Resident behaviours (Rule 2.16) are not part
of the MVP.

## Decisions and Claude's calls

Decided with the owner:

- Output values are HID keys, modifiers and consumer controls only; a
  character such as `+` is a stroke reached through standard-library
  host-layout constants. No character literals in the core (string
  macros may be revisited in ch. 8 or ch. 10).
- A stroke can add and suppress modifiers; adding is the default. This
  covers custom shifted pairs, keycap legends that differ from the host
  layout, and key overrides such as Shift + Backspace → Delete without
  a separate mechanism.
- Holds are recorded per activation, and reports are derived from them,
  so releasing one of two holders of a key does not release it. A key
  newly held while already reported is re-pressed.
- Host key repeat is outside a program's meaning; repeating in the
  keyboard is an ordinary behaviour that taps on a timer.
- Layers are not core: the core has declared shared state with finite
  types, and keymaps choose behaviours from an input source and the
  state.
- The keymap is applied at press time, and the release goes to the same
  activation.
- There is no core notion of "action"; what a key does is a behaviour.
- Semantic time is a non-wrapping integer count of microseconds, hidden
  from programs. Programs see only durations, with units, and deal with
  time by waiting and racing. There is no type for points in time.
  Implementations may represent time with any width.
- Programs may declare resident behaviours, activated at the start of a
  run, for behaviour that belongs to no single key (host events, watching
  all key presses).
- Academic papers may be cited in the specification where useful.

*Claude's calls (first review):*

- When holds disagree about a modifier, the most recently begun hold
  that mentions it decides (Rule 2.8). This is what makes key overrides
  and custom shifted pairs work while a modifier is held, and it gives a
  definite answer when two strokes need opposite modifier states at
  once (TV 2.8).
- Holds are ordered by the sequence of hold changes, not by timestamp,
  so ties cannot occur (Rule 2.7). A finishing activation ends its
  remaining holds in one change; when one change alters both reports,
  the keyboard report is output first (Rule 2.9).
- A re-press outputs the previous report without the item, then the new
  report, so modifier changes travel with the new press (Rule 2.10).
- Left and right modifiers are distinct output items; the eight modifier
  usages are modifiers, not keys. A stroke may have no key. A stroke
  whose sets overlap is an error. Consumer controls are reported
  separately and take no modifiers.
- Encoder directions are input sources in the keymap (Rule 2.13).
- The list of host events (LED changes, suspend, resume) follows design
  doc §4.3; wireless connection events are added when wireless is
  specified. Oversized reports are left to the layer-boundary contract
  (ch. 3).
- The keymap must be total over input sources and state combinations
  and performs no effects (Rule 2.13).
- Test-vector notation `kb{…}` / `cc{…}` for report changes.

*Claude's calls (second review):*

- A run lasts from power-on or reset to power-off or reset; suspend and
  resume are events within it.
- Observable output is a sequence of output events, of which report
  changes are the only kind so far; LEDs and the bootloader are added in
  ch. 3 and ch. 5.
- Events are processed one at a time, each to completion, before the
  next (Rule 2.2). This is the usual assumption of synchronous reactive
  languages; ch. 4 states it precisely.
- A release always reaches the activation that received its press; ch. 4
  may deliver it to others as well, never instead (Rule 2.14). A release
  whose activation has finished has no effect on it.
- An encoder step is a press and a release of `e.d`, consecutive and at
  one timestamp, handled like a key's (Rule 2.14).
- Consumer controls are re-pressed like keys, so encoder steps are not
  lost while another key holds the same control (Rule 2.10).
- Resident behaviours are ordinary activations except for how they
  start; their start order is declaration order within a module and is
  fixed across modules by ch. 9 (Rule 2.16).
- The `+` notation for strokes and its corner cases (keyless strokes,
  adding an already-added modifier, adding a suppressed one) are defined
  in Rule 2.6. Duration subtraction and multiplication from either side
  are allowed (Rule 2.4).
- Before the first output, both reports count as empty (Rule 2.9).

## Open questions left

- Ordering of input events with the same timestamp, including a step and
  a key press (ch. 3, ch. 4).
- When a press is delivered to a running activation instead of starting
  a new one, e.g. the second tap of a tap dance (ch. 4).
- Which events reach resident behaviours, and whether an event a
  resident behaviour receives also reaches key activations (ch. 4).
- Activations can outlive their key's release; ch. 4 must bound how many
  can be running at once (Principle 1.11).
- How long a tap's hold lasts, and so when a tapped stroke's suppressed
  modifiers come back, when that is not immediately (ch. 4).
- What tapping a behaviour means in detail, e.g. a tap-hold given as the
  tap of another tap-hold (ch. 4).
- Whether a behaviour can obtain an elapsed duration as a value, e.g.
  how long a key was held (ch. 4, ch. 5).
- The maximum duration, the integer types, and the result of duration
  arithmetic that exceeds the maximum or goes below zero (ch. 6).
- The exact list of keys, modifiers and consumer controls (ch. 6).
- The order in which resident behaviours of different modules start
  (ch. 9).
- Sending text as a sequence of strokes (ch. 8, ch. 10).
- Pointer reports and motion events (later revision).
