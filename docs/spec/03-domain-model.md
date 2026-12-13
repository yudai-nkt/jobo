# 3. Domain model

## Overview

This chapter fixes the vocabulary of Jobo before any syntax: how time is
measured, what goes in (events from physical keys, encoders and the
host), how an input is connected to the behavior that handles it and
what state a keyboard has, and what comes out (reports to the host).
Concepts and rules follow this order, which is the path of an event
through a program. Every later chapter uses these terms.

Two choices shape the rest of the specification:

- **Inputs and outputs are different kinds of thing.** A physical key is a
  position on the keyboard; what the host receives are *output items*,
  such as a *host key* — a key of the host's keyboard as described by the
  USB HID standard. Jobo never
  confuses the two, and neither is encoded as a plain integer
  (Principle 1.3).
- **The core is small.** There is no built-in notion of "layer" or of an
  "action" separate from behaviors. Layers are declared state plus a
  keymap that reads it (ch. 8 provides the familiar shorthand), and "what
  a key does" is always a behavior (Principle 1.4).

## Concepts

The concepts follow the path of an event through a program: the setting,
time, inputs, the behaviors that react to them, and the outputs they
produce. A concept refers only to concepts above it, except where marked
"(below)". The few forward references are unavoidable: the host is
described by what it exchanges with the keyboard, behaviors and effects
are defined in terms of each other, and an effect can make a claim,
which is an output concept.

*Setting*

- **Hardware layer** and **behavior layer** — the two parts of every
  Jobo program. The hardware layer declares the keyboard's hardware as
  checked data, with no behavior of its own (ch. 4); the behavior layer
  holds everything that has program meaning: behaviors, state and the
  keymap. Meaning is observed at the boundary between the two
  (Principle 1.8).
- **Keyboard** — the device a Jobo program runs on: a microcontroller
  together with the switches, encoders and other hardware declared in the
  hardware layer (ch. 4). A split keyboard is one keyboard; the link
  between its halves belongs to the hardware layer.
- **Host** — the device the keyboard is connected to (usually a
  computer), over USB or, in a later revision, wirelessly. The host
  receives the keyboard's output (reports, below), tells the keyboard
  about its own state (host events, below), and interprets what it
  receives with its own keyboard layout and settings. The host is outside
  the program: what it does with a report, such as which character it
  types or whether it auto-repeats a host key, is not part of a
  program's meaning.
- **Run** — one execution of a program, from power-on or reset until
  power-off or the next reset. Suspend and resume happen within a run.

*Time*

- **Semantic time** — the time scale on which the specification defines
  meaning: a non-negative integer number of microseconds since the start
  of the run, which never wraps around. It is a device for stating rules
  and test vectors; programs cannot read it.
- **Duration** — a length of time, written with a unit: `500us`, `200ms`,
  `1s`. It is the only time-related type in the language; timestamps
  exist only in the specification, and there is no type for points in
  time.

*Inputs*

- **Physical key** — a switch position declared in the hardware layer
  (ch. 4), possibly through a keyset that names it (ch. 10). It identifies *where* something was pressed, not what it
  means.
- **Encoder** — a rotary encoder declared in the hardware layer. Its
  rotation arrives as *steps*: one per detent (the click felt when
  turning it), clockwise (`cw`) or counter-clockwise (`ccw`).
- **Input source** — a physical key, or one direction of an encoder
  (written `E0.cw`, `E0.ccw`): anything that can be pressed and released.
- **Input event** — something that happened, as delivered to the
  behavior layer: a press or release of a physical key, an encoder step,
  or an event from the host (host event, below). Every input event has a timestamp in semantic time;
  the specification uses it to state rules, but programs cannot read it
  (Rule 3.2).
- **Host event** — an input event that comes from the host rather than
  from the keyboard's hardware: a change of the host's keyboard LED state
  (Caps Lock, Num Lock, Scroll Lock, Compose, Kana), suspend, and resume.

*Behaviors and state*

- **Shared state** — named variables declared by the program, each with a
  type that has finitely many values (such as `Bool` or an enumeration)
  and an initial value, e.g. `state lower: Bool = false;`.
- **Behavior** — a reactive piece of code: it waits for input events and
  time and performs effects (below), possibly in a loop. Behaviors are
  small and composable — `tap_or_hold(tap: A, hold: LShift)` is a
  behavior built from two others — and are values that can be passed as
  arguments. Defined in ch. 5, including when a behavior *finishes* and
  how events are *delivered* to it.
- **Effect** — a primitive operation a behavior can perform: waiting for
  events or time, deferring events (keeping them back to interpret them
  later), reading or writing shared state,
  making or ending a claim (below). The catalog is fixed in ch. 6.
- **Keymap** — a function that chooses a behavior from an input source
  and the current shared state.
- **Activation** — a running instance of a behavior. It is started by a
  press of an input source that no running activation takes (ch. 5
  decides when one takes it), or, for a resident behavior (below), at the
  start of a run.
- **Resident behavior** — a behavior declared at the top level of a
  program that is activated at the start of a run, without any key being
  pressed, and keeps running until it finishes. Resident behaviors react
  to things no single key owns: host events, or presses of any key.

*Outputs*

- **Output item** — something that can appear in a report (below) to
  the host.
  USB HID identifies each kind of key by a number called a *usage*,
  grouped into *pages*. Jobo's output items are:
  - a **host key**: a usage on the HID keyboard page other than the eight
    modifiers, e.g. `A`, `Equal`, `Backspace`. It is a key of the host's
    keyboard, as opposed to a physical key;
  - a **modifier**: one of `LCtrl`, `LShift`, `LAlt`, `LGui`, `RCtrl`,
    `RShift`, `RAlt`, `RGui`;
  - a **consumer control**: a usage on the HID consumer page, e.g.
    `VolumeUp`, `PlayPause`.
- **Key intent** — an optional host key together with two sets of
  modifiers: those it **adds** (forces on) and those it **suppresses**
  (forces off). `LShift + Equal` adds `LShift`; "`Delete` suppressing
  both Shifts" forces `LShift` and `RShift` off. A key intent states
  what should reach the host; how it combines with other outputs is
  fixed by Rule 3.14.
- **Host-layout constants** — standard-library names for key intents that
  produce a given character on a given host keyboard layout, e.g.
  `us.Plus = LShift + Equal` for a US layout and `jis.Plus` for a
  Japanese one. They are ordinary constants, not part of the core
  (ch. 9).
- **Claim** — a record that a particular activation currently wants an
  output item or key intent to reach the host. The keyboard's output
  state is the list of current claims, in the order they began, not a
  set of output items; the reports (below) are computed from that list.
  Several activations may claim the same item, and the newest claim that
  mentions a modifier decides it:

  | claim change                                         | resulting keyboard report |
  |------------------------------------------------------|---------------------------|
  | #1: K0's activation claims `LShift`                  | `LShift`                  |
  | #2: K5's activation claims `Delete` suppressing both Shifts | `Delete`           |
  | #2 ends                                              | `LShift` (from #1)        |

  "Claim" is unrelated to the *hold* of a tap-hold behavior, which is a
  decision about how a key was pressed (ch. 9).
- **Tap** — making a claim and ending it straight away (Rule 3.15).
- **Report** — what the host receives: a **keyboard report** (a set of
  modifiers and a set of host keys) and a **consumer report** (a set of
  consumer controls), computed from the current claims. Pointer reports
  are reserved for a later revision.
- **Output event** — something the keyboard does that is observable from
  outside. In this chapter the only output events are *report changes*:
  sending a new keyboard or consumer report. Later chapters add others
  (e.g. indicator LEDs in ch. 4, entering the bootloader in ch. 6).
- **Observable output** — the timed sequence of output events. Several
  may share a timestamp; they are still in a definite order. Output
  events are the *committed* outputs of ch. 1 (once output, they cannot
  be taken back; ch. 5 defines what is pending before that). Together
  with the input events, they form the *observable behavior* of ch. 1,
  observed at the boundary between the hardware layer and the behavior
  layer.

**Three tiers of concept.** The hardware and behavior layers, the
keyboard and the host name the setting in which a program runs.
Host-layout constants are standard-library values, not core. All the
other concepts above are keyboard vocabulary built into the language
(Principle 1.3), and a program meets them in three different ways:

1. **Values, types and declarations** — a program names them, writes them
   as expressions or declarations, and passes them around: durations;
   physical keys, encoders and input sources; shared state; behaviors,
   keymaps and resident behaviors; output items and key intents.
2. **Mechanisms** — a program uses them but never holds them as values:
   input events (a behavior waits for them), effects (a behavior performs
   them), activations (the running instances of behaviors), claims (a
   behavior makes and ends them through effects, but cannot list or
   inspect them), and taps (a claim made and ended at once).
3. **Devices of the specification** — a program cannot name, observe or
   influence them except through tiers 1 and 2; they exist to define
   meaning: runs, semantic time and timestamps, reports, output events
   and the observable output.

Layers, characters, "actions", points in time, and the decision between
tap and hold are **not** core: layers are defined in ch. 8, characters by
host-layout constants, and tap-hold decisions by standard-library
behaviors (ch. 9).

## Rules

### Rule 3.1: Kinds are distinct

Physical keys, encoders, input sources, output items and key intents are
distinct kinds of value. No physical key is an output item or converts to
one, and none of them is an integer. Using one where another is expected
is a static error, with exactly two exceptions, both shorthands: a host
key or a modifier may stand for a key intent (Rule 3.12), and an output
item or key intent may stand for a behavior (Rule 3.7).

*Consequences:* writing a physical key where an output is meant, or a
number where a host key is meant, is caught at compile time. No numeric
encoding of keys is visible to programs, so no program depends on one.

### Rule 3.2: Semantic time

Timestamps in semantic time are non-negative integers counting
microseconds from the start of the run. Semantic time never wraps
around. No construct lets a program read a timestamp, including the
timestamp of an event it has received, or "the current time".

*Consequences:* a program deals with time only through durations — by
waiting for a duration and by racing events against such waits (ch. 5).
How an implementation represents time (e.g. 32-bit or 64-bit counters) is
its own choice (Principle 1.8), but it must give the meaning defined here
for every duration up to the maximum duration (Rule 7.9).

### Rule 3.3: Durations

A duration is written as a non-negative integer with one of the units
`us`, `ms` and `s`, and denotes that many microseconds exactly
(`1ms` = 1000 µs, `1s` = 1000000 µs). A bare number is not a duration.
Durations can be compared, added to and subtracted from durations, and
multiplied by an integer on either side (`2 * 200ms` = `200ms * 2`).
Adding a number to a duration, or multiplying two durations, is a static
error. The maximum duration, and the result of arithmetic that exceeds it
or goes below zero (including multiplication by a negative integer), are
fixed in ch. 7 (Rule 7.9).

*Consequences:* a timing value always carries its unit, so `after(200)`
cannot silently mean milliseconds, scan ticks or anything else, and unit
mistakes in arithmetic are caught at compile time.

### Rule 3.4: Input events and their processing

The input events are:

- `press(k)` and `release(k)` for a physical key *k*;
- `step(e, cw)` and `step(e, ccw)` for an encoder *e*;
- host events: `led(l, on)` and `led(l, off)` for each host LED *l*
  (`Caps`, `Num`, …, Rule 7.3), `suspend`, and `resume`.

Every input event has a timestamp in semantic time. The input events of
a run form one sequence, totally ordered; how events with the same
timestamp are ordered is fixed by the layer-boundary contract (ch. 4) and
ch. 5. The layer-boundary contract also guarantees that, for each
physical key, presses and releases alternate, starting with a press.

Events are processed one at a time, in this order. Processing an event
means that every activation it reaches reacts to it until each is waiting
again or has finished, including any activation the event starts; only
then is the next event processed. (Ch. 5 defines this precisely: timers
expiring are processed in the same order, at their timestamps; an
activation that is undecided may defer events and replay them, with
their original timestamps, in a later step, and timers behind it wait
for them; claim changes give rise to claim-change events, which are not
input events and are processed within the processing of the event that
caused them.)

*Consequences:* many activations can be waiting at once, and behaviors
are written in a waiting style, much like asynchronous tasks that suspend
at each wait. What is excluded is interleaving: the reactions to one
event never mix with the reactions to another, so the result of an event
cannot depend on scheduling (Principle 1.9). Implementations may scan,
queue and communicate concurrently, and may run reactions in parallel,
as long as the observable behavior is the one defined here; Principle
1.11 bounds the work per event, so processing one event at a time does
not delay the next unboundedly.

### Rule 3.5: Host events are inputs

Host events are input events like any other: they are delivered to
behaviors that wait for them, typically resident behaviors (Rule 3.10;
delivery rules in ch. 5), and they never change the reports by
themselves. Automatic key repeat performed by the host while a host key
is reported is not part of a program's meaning.

*Consequences:* the host's Caps Lock or suspend state never changes what
a key does unless a behavior is written to react to it. Repeating a host
key from the keyboard itself is an ordinary behavior that taps on a timer.

### Rule 3.6: Shared state

A program may declare shared state variables. Each has a name, a type
with finitely many values and an initial value, and holds its initial
value at the start of a run. Reading and writing shared state are effects
(ch. 6).

*Consequences:* because each type is finite, a keymap can be checked for
every combination of state values (Rule 3.8), and the memory shared
state needs is known at compile time (Principle 1.11).

### Rule 3.7: What a key does is a behavior

There is no separate notion of "action". Wherever a behavior is
expected, an output item or key intent *x* may be written instead; it is
shorthand for the behavior that claims *x* when activated, ends that
claim when the release of its press is delivered, and then finishes.

*Consequences:* anything that takes behaviors as arguments — a tap-hold
policy's tap and hold, a combo's result — accepts any behavior,
including another tap-hold or a change of shared state, with no limit on
nesting other than those of ch. 5 and Principle 1.11. Written for an
encoder direction, `VolumeUp` claims `VolumeUp` and ends that claim at
each step, since a step is a press and a release (Rule 3.9; TV 3.10).

### Rule 3.8: Keymap

A program has a keymap: a function from an input source and the values of
the shared state to a behavior. It must give a behavior for every input
source of the program's keyset (Rule 10.8) and every combination of state
values; a keymap that leaves a case uncovered is a static error. The
keymap performs no effects; it only selects. The state values are its
arguments: reading them at press time is done by the language when it
applies the keymap (Rule 3.9), not by any behavior, so it is no
behavior's effect (Principle 1.10). Layers are not part of the core;
ch. 8 defines them by translation into shared state and a keymap.

*Consequences:* no key does nothing by accident: a forgotten input source
or layer combination is a compile-time error. Selecting a behavior has no
side effects, so it can happen at any press without changing anything.
The keymap is one of the three declarations of the behavior layer that
are not themselves behaviors (the others are indicator bindings, ch. 4,
and output mappings, ch. 5);
it gets its meaning from the same semantics as behaviors, through the
activations it starts (Principle 1.5).

### Rule 3.9: Activation at press time

When a press of an input source *s* is not taken by a running activation
(ch. 5 decides when one takes it), the keymap is applied, once, to *s* and
to the shared state as it is when the press reaches the keymap (Rule
3.4; ch. 5 says when that is, Rule 5.5); the resulting behavior is
activated and receives the press.

The release that matches a press is always delivered to the activation
that received the press, whatever the shared state is by then; ch. 5 may
deliver it to other activations as well, but never instead. If that
activation has already finished, the release has no effect on it.

An encoder step `step(e, d)` is processed as two consecutive events, a
press and then a release of the input source `e.d`, both at the step's
timestamp, with no other input event or timer between them. They are handled exactly
like a physical key's press and release.

*Consequences:* a key cannot get stuck because the state changed between
press and release. A behavior that should react to state changes while
its key is held reads the state itself.

### Rule 3.10: Resident behaviors

A program may declare a fixed number of resident behaviors at the top
level of any of its modules (Rule 10.13), either with a body of its own or as a behavior value (for example,
`resident typing = track_typing(idle: 150ms);`). At the start of a run,
before any input event is processed, each is activated once, at timestamp 0: in declaration order within a module,
and across modules in module order (Rule 10.13). A resident activation is
an ordinary activation in every respect except how it starts: it can wait
for any input event, including host events and presses or releases of
any input source, read and write shared state, and claim output items,
and ch. 5 gives it no delivery rules of its own (Principle 1.6). It
receives no release of its own, and it never prevents a release from
reaching the activation that received the press (Rule 3.9). Resident
behaviors cannot be created while the program runs.

*Consequences:* behaviors that belong to no single key — reacting to
the host's Caps Lock state, watching every key press for a "typing
quickly" state, or ending Caps Word when a space is typed — are written
as resident behaviors. Their number is known at compile time
(Principle 1.11).

### Rule 3.11: Output items

Every host key, modifier and consumer control that the specification
lists (Rule 7.3) is a distinct output item. Left and right modifiers are
distinct. There is no limit on which output item may appear where an
output item is expected; in particular, no output item is excluded from
any position because of how it would be encoded.

*Consequences:* any output item — a right-hand modifier, a consumer
control, a host key with a large usage number — can be the tap or the
hold of a tap-hold behavior, the result of a combo, or a step of an
encoder.

### Rule 3.12: Key intents

A key intent is a triple (*key*, *add*, *suppress*): *key* is a host key
or nothing, and *add* and *suppress* are sets of modifiers that must be
disjoint. Key intents are formed as follows:

- A host key *x* on its own denotes the key intent (*x*, ∅, ∅), and a
  modifier *m* on its own the keyless key intent (nothing, {*m*}, ∅).
  Claiming a modifier and claiming this key intent have the same effect
  on reports (Rule 3.14).
- For key intents *x* and *y* (or host keys or modifiers standing for
  them), *x* `+` *y* combines them: its *add* is the union of their
  *add* sets, its *suppress* the union of their *suppress* sets, and
  its *key* is the key of whichever of the two has one. So *m* `+` *x*,
  for a modifier *m*, adds *m* to *x*'s *add* set, and modifiers can be
  added one after another: `LCtrl + LShift + C` is (`C`, {`LCtrl`,
  `LShift`}, ∅), whichever way the `+` are grouped. Adding a modifier
  already in *add* changes nothing.
- Any key intent, in particular one with suppressed modifiers, can be
  written with the built-in constructor `intent(k, add: a, suppress: s)`,
  where *k* is an `Option<HostKey>` and *a* and *s* are sets of
  modifiers; `add:` and `suppress:` may each be left out, meaning ∅
  (for example, `intent(Delete, suppress: #{LShift, RShift})`).

A key intent whose *add* and *suppress* sets would share a modifier,
and a `+` of two key intents that both have a key (such as `A + B`),
are static errors when they are formed in a compile-time context (Rule
7.10), however they were formed (e.g. adding `LShift` to a key intent
that suppresses it); formed at run time, the shared modifiers are
removed from *suppress*, so that the addition wins, and of two keys the
key of the right operand is kept (Rule 7.3). Consumer controls take no modifiers: combining one with a
modifier is a static error. Characters are not values of the core
language: a character on a given host layout is reached through
host-layout constants.

*Reading:* a key intent is "this host key (if any), with these modifiers
forced on and those forced off". ∅ is the empty set, so a plain host key
forces nothing. `LShift + Equal` is (`Equal`, {`LShift`}, ∅);
`LCtrl + LShift` is the keyless key intent (nothing, {`LCtrl`,
`LShift`}, ∅), which claims Ctrl and Shift together.

*Consequences:* shifted characters, custom shifted pairs and key
overrides such as Shift + Backspace → Delete without Shift are ordinary
values, not separate features. A key intent that contradicts itself is
rejected at compile time.

### Rule 3.13: Claims

An activation may claim output items (host keys, modifiers, consumer
controls) and key intents. Each claim belongs to exactly one activation.
Claims begin and end through *claim changes*: each claim change either
begins one claim or ends one or more claims of one activation. All claim
changes of a run form one sequence, totally ordered, and "more recently begun" refers to
position in that sequence, not to timestamps (which several claims may
share). Several activations may claim the same output item at the same
time, and one activation may claim the same item more than once; each
claim is separate, and ending one does not end another. Ending an item
*x* ends the most recently begun of the activation's claims of *x*, and
does nothing if it has none; tapping *x* ends the claim the tap began.
How many claims an activation can hold at once is bounded at compile
time (Rule 5.17). An activation's claims end when it ends them, and at the latest when the activation
finishes (ch. 5); ending all remaining claims of a finishing activation
is a single claim change.

*Consequences:* activations that output the same item do not interfere
with each other, and a finished activation leaves nothing claimed, so no
output stays stuck after the behavior that caused it is gone.

### Rule 3.14: Reports are derived from claims

After every claim change, the current reports are computed from the
current claims, as rewritten by the program's output mappings if it
declares any (ch. 5, Rule 5.16, which also recomputes the reports when
shared state that a mapping reads is written):

- The keyboard report's **host keys** are the host keys of all claimed
  host keys and claimed key intents.
- For each modifier *m*, consider the claims that **mention** *m*: a
  claimed modifier *m*, or a claimed key intent whose *add* or *suppress*
  contains *m*. *m* is in the keyboard report if and only if the most
  recently begun of these claims is a claimed modifier *m* or a key
  intent that adds *m*. If no claim mentions *m*, *m* is not in the
  report.
- The consumer report is the set of all claimed consumer controls.

*Reading:* a host key or consumer control is reported as long as at least
one claim claims it, so releasing one of two physical keys that both
output `A` does not remove `A`. For modifiers, the newest claim that has
an opinion about a modifier wins: if Shift is claimed and a key that
suppresses Shift is pressed later, Shift is not reported while that key's
claim lasts; when that claim ends, Shift comes back because the older
claim still mentions it.

*Consequences:* the reports are a function of the current claims and
their order alone (and, in a program with output mappings, of the shared
state those mappings read; ch. 5). A key intent's suppression lasts
exactly as long as its claim; when it is tapped, that is a single claim change (Rule 3.15),
and a behavior that needs the suppression to last longer claims the key
intent for longer.

### Rule 3.15: Report changes

Before the first output of a run, both reports count as empty. After each
claim change, and after each recomputation of Rule 5.16, each current
report that differs from the last one output is output as a report
change, with the timestamp of the claim change (or recomputation); if
both differ, the keyboard report comes first. A claim change that leaves
both reports unchanged outputs nothing, except as in Rule 3.16. Report
changes at the same timestamp keep their order; the layer-boundary
contract (ch. 4) states how they reach the host: in order and each on
its own, except in the few cases it names (a host that is not
connected or is suspended, a report over its capacity, a full output
queue).

To **tap** an output item or key intent is to claim it and, as the next
claim change at the same timestamp, end that claim. What this outputs
follows from Rules 3.14–3.16: usually a report with the item and then one
without it, but nothing if the item stays reported because another claim
claims it.

*Consequences:* programs never send reports directly; they make and end
claims, and every report change has a claim change as its cause (or, in
a program with output mappings, a write of the shared state a mapping
reads; ch. 5). Reports therefore cannot disagree with the claims, and a tap is defined by claims
alone.

### Rule 3.16: Claiming a host key or consumer control that is already reported

If a claim change begins a claim of a host key or consumer control (or
of a key intent with that host key) while it is already in the
corresponding report because of another claim, the output is first the
last report output with that item removed, and then the report computed
by Rule 3.14, both at the timestamp of the change. Modifiers are never
treated this way.

*Reading:* the host sees the item go up and down again, which it treats
as a new key press. Any modifier change made by the same claim appears
when the item is added back, not with the removal. Modifiers only change the
meaning of other keys, so claiming one a second time has no visible
effect.

*Consequences:* a second source typing a host key that is already
reported really types it again, and a volume step taken while another key
claims `VolumeUp` still raises the volume.

## Examples

The examples are fragments of programs (Rule 10.11): the hardware
declaration, `main` and the imports are left out.

**Same physical key, different outputs, chosen by state.**

```
state lower: Bool = false;

behavior hold_lower() involves await, writes {
  scoped lower := true;                 // until K1 is released
  match await { release(self) => (); };
}

keymap keys(src) = match src {
  K0     => if lower { LeftBracket; } else { A; };
  K1     => hold_lower();
  E0.cw  => VolumeUp;
  E0.ccw => VolumeDown;
  …
};
```

**Tri-layer and a game mode without special features.**

```
state lower:  Bool = false;
state raise:  Bool = false;
state gaming: Bool = false;

keymap keys(src) = if gaming {
  gaming_map(src);                      // plain keys, no tap-hold
} else if lower && raise {
  adjust_map(src);
} else if lower {
  lower_map(src);
} else if raise {
  raise_map(src);
} else {
  base_map(src);
};
```

**Characters through host-layout constants.** `us.Plus` and `jis.Plus`
are key intents defined in the standard library; switching the host
layout is a matter of which module is imported (Rule 10.14).

**Time as races, not clocks.** "Tap again within 150 ms to hold the tap
key" is written as a behavior that, after a tap, waits for whichever
comes first: another press of its key, or 150 ms passing (ch. 5).

**Behavior that belongs to no key.** A resident behavior keeps a
`typing: Bool` state: on every press of any input source it sets
`typing` to true, and when 150 ms pass without a press it sets it back
to false. A tap-hold behavior can read `typing` to avoid becoming a hold
in the middle of fast typing. (`loop` and `match await` are ch. 5
vocabulary.)

```
state typing: Bool = false;

resident track_typing {
  loop {
    match await {
      press(other _) => typing := true;
      after(150ms)   => typing := false;
    };
  };
}
```

## Negative examples

Each is a static error; see TV 3.22–3.28, TV 3.30 and TV 3.31.

- A physical key used as an output: `K0 => K1`.
- A bare number used as a duration: `const Term: Duration = 200;`.
- A key intent that adds and suppresses the same modifier, directly or
  by adding a modifier to a key intent that suppresses it.
- A keymap that does not cover a combination of state values, or an
  input source.
- A behavior that tries to read the timestamp of an event.
- Arithmetic that mixes durations and plain numbers wrongly:
  `200ms + 5`, `200ms * 200ms`.
- A consumer control with a modifier: `LShift + VolumeUp`.

## Test vectors

Vectors are read as the [Notation guide](02-notation.md#test-vectors) says; the outputs of one row are
ordered, since the observable output is a sequence even within one
timestamp (Rule 3.15). "start" in the time
column is the start of the run. Timeout boundaries are not part of this
chapter; they are covered in ch. 5.

Vocabulary used in setups (defined in later chapters):

- `tap_or_hold(tap: x, hold: y, term: d)` — the simple tap-hold of
  ch. 5's Examples (the standard library's, ch. 9, also takes a decision
  function). Here only one case is used: if its key is released before
  *d* has passed, it taps *x* at the release.
- `hold_lower()` — the behavior of the first example above: `lower` is
  true while its key is held.
- `intent(key, add: …, suppress: …)` — the key intent constructor of
  Rule 3.12.
- `after(d)` — the outcome of a wait when duration *d* has passed (ch. 5).
- "A behavior that …" / "a resident behavior that …" — a behavior
  written by hand (ch. 5, Rule 3.10) that does exactly what is
  described.

### TV 3.1 — One physical key, two outputs by state *(dynamic)*

Setup: the first example above.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{A}               |
| 50     | release K0 | kb{}                |
| 100    | press K1   | —                   |
| 150    | press K0   | kb{LeftBracket}     |
| 200    | release K0 | kb{}                |
| 250    | release K1 | —                   |

Follows from: Rules 3.1, 3.6 (initial value `false`), 3.7, 3.8, 3.9,
3.13, 3.14, 3.15.

### TV 3.2 — Any key intent can be a tap *(dynamic)*

Setup:
`K0 => tap_or_hold(tap: us.Plus, hold: LCtrl, term: 200ms)`.

| t (ms) | input      | expected output                    |
|-------:|------------|------------------------------------|
| 0      | press K0   | —                                  |
| 120    | release K0 | kb{LShift, Equal}, kb{}        |

Follows from: Rules 3.7, 3.9, 3.12, 3.13, 3.14, 3.15 (tap). (Tapping
outputs `+` on a US host; no part of the tapped key intent is lost.)

### TV 3.3 — Any state value can be used anywhere *(dynamic)*

Setup: `type Layer = L0 | L1 | … | L17;` and
`state layer: Layer = L0;`. K0 is a behavior that claims `RAlt` and sets
`layer` to `L17` when activated, and when its key is released sets it to
`L0` and finishes. K1 is `A` when
`layer` is `L0` and `B` when it is `L17`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{RAlt}            |
| 50     | press K1   | kb{RAlt, B}         |
| 100    | release K1 | kb{RAlt}            |
| 150    | release K0 | kb{}                |

Follows from: Rules 3.6, 3.7, 3.8, 3.9, 3.13, 3.14, 3.15. (`L17` stays
`L17`.)

### TV 3.4 — Two claims of one modifier *(dynamic)*

Setup: `K0 => LShift`, `K1 => LShift`, `K2 => A`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | kb{LShift}            |
| 10     | press K1   | —                     |
| 20     | release K1 | —                     |
| 30     | press K2   | kb{LShift, A}         |
| 40     | release K2 | kb{LShift}            |
| 50     | release K0 | kb{}                  |

Follows from: Rules 3.7, 3.9, 3.13, 3.14, 3.15, 3.16 (modifiers are not
reported again).

### TV 3.5 — Claiming a host key that is already reported *(dynamic)*

Setup: `K0 => A`, `K1 => A`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | kb{A}                 |
| 50     | press K1   | kb{}, kb{A}       |
| 80     | release K1 | —                     |
| 120    | release K0 | kb{}                  |

Follows from: Rules 3.7, 3.9, 3.12 (a host key alone is a key intent),
3.13, 3.14, 3.15, 3.16.

### TV 3.6 — Key intents add modifiers *(dynamic)*

Setup: `K0 => LCtrl`, `K1 => LShift + Equal`.

| t (ms) | input      | expected output               |
|-------:|------------|-------------------------------|
| 0      | press K0   | kb{LCtrl}                     |
| 50     | press K1   | kb{LCtrl, LShift, Equal}      |
| 100    | release K1 | kb{LCtrl}                     |
| 150    | release K0 | kb{}                          |

Follows from: Rules 3.7, 3.9, 3.12, 3.13, 3.14, 3.15.

### TV 3.7 — Key intents suppress modifiers *(dynamic)*

Setup: `K0 => LShift`,
`K1 => intent(Delete, suppress: #{LShift, RShift})`.

| t (ms) | input      | expected output        |
|-------:|------------|------------------------|
| 0      | press K0   | kb{LShift}             |
| 50     | press K1   | kb{Delete}             |
| 100    | release K1 | kb{LShift}             |
| 150    | release K0 | kb{}                   |

Follows from: Rules 3.7, 3.9, 3.12, 3.13, 3.14, 3.15. (The host sees
`Delete` without Shift.)

### TV 3.8 — The newest claim decides a modifier *(dynamic)*

Setup: `K0 => LShift + Equal`,
`K1 => intent(Semicolon, suppress: #{LShift, RShift})`.

| t (ms) | input      | expected output                    |
|-------:|------------|------------------------------------|
| 0      | press K0   | kb{LShift, Equal}                  |
| 30     | press K1   | kb{Equal, Semicolon}               |
| 60     | release K0 | kb{Semicolon}                      |
| 90     | release K1 | kb{}                               |

Follows from: Rules 3.7, 3.9, 3.12, 3.13, 3.14, 3.15. (At 30 ms the two
key intents need opposite Shift states and a keyboard report can carry
only one. The newer key intent wins because the key just pressed is the
one being typed. The already-reported `Equal` loses its Shift, but on a
US host the host typed `+` when it was pressed at 0 ms and types nothing
new for it.)

### TV 3.9 — Release reaches the activation of the press *(dynamic)*

Setup: the first example above (K1 is
`hold_lower()`).

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K1   | —                   |
| 50     | press K0   | kb{LeftBracket}     |
| 60     | release K1 | —                   |
| 70     | release K0 | kb{}                |

Follows from: Rules 3.6, 3.7, 3.8, 3.9, 3.13, 3.14, 3.15. (`LeftBracket`
is removed although `lower` is already false at 70 ms; nothing is left
claimed.)

### TV 3.10 — Encoder steps to a consumer control *(dynamic)*

Setup: `E0.cw => VolumeUp`, `E0.ccw => VolumeDown`.

| t (ms) | input           | expected output                 |
|-------:|-----------------|---------------------------------|
| 0      | step(E0, cw)    | cc{VolumeUp}, cc{}          |
| 30     | step(E0, cw)    | cc{VolumeUp}, cc{}          |
| 60     | step(E0, ccw)   | cc{VolumeDown}, cc{}        |

Follows from: Rules 3.4, 3.7, 3.8, 3.9 (a step is a press and a
release), 3.11, 3.13, 3.14, 3.15.

### TV 3.11 — Claiming a consumer control that is already reported *(dynamic)*

Setup: `K0 => VolumeUp`, `E0.cw => VolumeUp`.

| t (ms) | input           | expected output             |
|-------:|-----------------|-----------------------------|
| 0      | press K0        | cc{VolumeUp}                |
| 50     | step(E0, cw)    | cc{}, cc{VolumeUp}      |
| 100    | release K0      | cc{}                        |

Follows from: Rules 3.4, 3.7, 3.9, 3.13, 3.14, 3.15, 3.16. (At 50 ms the
step's own claim ends straight away, but `K0` still claims `VolumeUp`,
so that ending outputs nothing.)

### TV 3.12 — Host events produce no output by themselves *(dynamic)*

Setup: `K0 => A`; no behavior waits for host
events, and no indicator is bound.

| t (ms) | input                  | expected output |
|-------:|------------------------|-----------------|
| 0      | led(Caps, on)          | —               |
| 50     | press K0               | kb{A}           |
| 100    | release K0             | kb{}            |

Follows from: Rules 3.4, 3.5, 3.7, 3.9, 3.13, 3.14, 3.15. (Whether the
host types `A` or `a` is up to the host.)

### TV 3.13 — Tap at a single timestamp *(dynamic)*

Setup: K0 is a behavior that taps `A` when
activated and then finishes.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{A}, kb{}     |
| 50     | release K0 | —                   |

Follows from: Rules 3.9 (the release reaches a finished activation),
3.13, 3.14, 3.15 (tap).

### TV 3.14 — No input *(dynamic)*

Setup: any program without resident behaviors or indicators.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| —      | —     | —               |

Follows from: Rules 3.9, 3.10, 3.15. (No activation starts, so there are
no claim changes and no output.)

### TV 3.15 — Two claims begun at one timestamp *(dynamic)*

Setup: K0 is a behavior that, when activated,
first claims `LShift` and then, at the same timestamp, claims
`intent(Equal, suppress: #{LShift})`; it finishes when its key is
released.

| t (ms) | input      | expected output            |
|-------:|------------|----------------------------|
| 0      | press K0   | kb{LShift}, kb{Equal}  |
| 50     | release K0 | kb{}                       |

Follows from: Rules 3.9, 3.12, 3.13 (order, not timestamp; finishing
ends both claims in one change), 3.14, 3.15.

### TV 3.16 — A finishing activation ends several claims at once *(dynamic)*

Setup: K0 is a behavior that claims `A` and then
`VolumeUp` when activated, and finishes when its key is released.

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | kb{A}, cc{VolumeUp}  |
| 50     | release K0 | kb{}, cc{}           |

Follows from: Rules 3.9, 3.13, 3.14, 3.15 (keyboard report first).

### TV 3.17 — Reported again together with a modifier change *(dynamic)*

Setup: `K0 => A`, `K1 => LShift + A`.

| t (ms) | input      | expected output               |
|-------:|------------|-------------------------------|
| 0      | press K0   | kb{A}                         |
| 50     | press K1   | kb{}, kb{LShift, A}       |
| 100    | release K1 | kb{A}                         |
| 150    | release K0 | kb{}                          |

Follows from: Rules 3.7, 3.9, 3.12, 3.13, 3.14, 3.15, 3.16.

### TV 3.18 — A keyless key intent *(dynamic)*

Setup: `K0 => LCtrl + LShift`, `K1 => Escape`.

| t (ms) | input      | expected output                  |
|-------:|------------|----------------------------------|
| 0      | press K0   | kb{LCtrl, LShift}                |
| 50     | press K1   | kb{LCtrl, LShift, Escape}        |
| 100    | release K1 | kb{LCtrl, LShift}                |
| 150    | release K0 | kb{}                             |

Follows from: Rules 3.7, 3.9, 3.12, 3.13, 3.14, 3.15.

### TV 3.19 — A resident behavior reacts to a host event *(dynamic)*

Setup: `K0 => A`; a resident behavior that taps
`CapsLock` whenever `led(Caps, on)` arrives (so Caps Lock can never
stay on).

| t (ms) | input                  | expected output          |
|-------:|------------------------|--------------------------|
| 0      | led(Caps, on)          | kb{CapsLock}, kb{}   |
| 10     | led(Caps, off)         | —                        |
| 50     | press K0               | kb{A}                    |
| 100    | release K0             | kb{}                     |

Follows from: Rules 3.4, 3.5, 3.7, 3.9, 3.10, 3.13, 3.14, 3.15 (tap).

### TV 3.20 — A resident behavior outputs without input *(dynamic)*

Setup: a resident behavior that taps `F13` when
activated and then finishes.

| t (ms) | input | expected output        |
|-------:|-------|------------------------|
| start  | —     | kb{F13}, kb{}      |

Follows from: Rules 3.10 (activated at timestamp 0 before any input),
3.13, 3.14, 3.15 (tap).

### TV 3.21 — Two resident behaviors start in order *(dynamic)*

Setup: in one module, resident behavior R1 claims
`LShift`; R2, declared after it, claims
`intent(Equal, suppress: #{LShift})`. Neither finishes.

| t (ms) | input | expected output             |
|-------:|-------|-----------------------------|
| start  | —     | kb{LShift}, kb{Equal}   |

Follows from: Rules 3.10 (declaration order), 3.12, 3.13, 3.14, 3.15.

### TV 3.22 — Physical key used as output *(static)*

```
keymap keys { K0 => K1; … }
```

Expected: **error** — `K1` is a physical key; a behavior or output item
is expected. Follows from: Rule 3.1.

### TV 3.23 — Bare number as duration *(static)*

```
const Term: Duration = 200;
```

Expected: **error** — `200` has no unit. Follows from: Rule 3.3.

### TV 3.24 — Key intent that adds and suppresses one modifier *(static)*

```
const Bad = intent(Equal, add: #{LShift}, suppress: #{LShift});
```

Expected: **error** — `LShift` is both added and suppressed. Follows
from: Rule 3.12.

### TV 3.25 — Adding a suppressed modifier *(static)*

```
const Bad = LShift + intent(Delete, suppress: #{LShift, RShift});
```

Expected: **error** — `+` adds `LShift` to a key intent that suppresses
it, so the result would both add and suppress `LShift`. Follows from:
Rule 3.12.

### TV 3.26 — Keymap missing a state combination *(static)*

```
keymap keys(src) = match lower {
  true  => match raise { false => lower_map(src); };
  false => match raise { true => raise_map(src); false => base_map(src); };
};
```

Expected: **error** — no behavior when `lower` and `raise` are both
true. Follows from: Rule
3.8.

### TV 3.27 — Keymap missing an input source *(static)*

Hardware layer declares physical key K0 and encoder E0.

```
keymap keys {
  K0    => A;
  E0.cw => VolumeUp;
}
```

Expected: **error** — no behavior for `E0.ccw`. Follows from: Rule 3.8.

### TV 3.28 — Reading the timestamp of an event *(static)*

```
behavior b() {
  let s = match await { press(other k) => k; };
  let t = s.time;
}
```

Expected: **error** — a wait gives a behavior no event value to read a
timestamp from: an outcome can bind only the input source, and an input
source carries no time (`s.time` is not a field). No other form gets
closer: there is no expression for the time of an event or for the
current time (Rule 6.8). Follows from: Rule 3.2.

### TV 3.29 — Duration arithmetic *(static)*

```
const D1 = 200ms * 2;
const D2 = 2 * 200ms;
const D3 = 1s + 500ms;
const D4 = 1s - 200ms;
```

Expected: **accepted**. Follows from: Rule 3.3.

### TV 3.30 — Wrong duration arithmetic *(static)*

```
const D5 = 200ms + 5;
const D6 = 200ms * 200ms;
```

Expected: **error** (each line) — a number added to a duration; two
durations multiplied. Follows from: Rule 3.3.

### TV 3.31 — Consumer control with a modifier *(static)*

```
K0 => LShift + VolumeUp;
```

Expected: **error** — consumer controls take no modifiers. Follows from:
Rule 3.12.

### TV 3.32 — Any output item is accepted anywhere *(static)*

```
K0 => tap_or_hold(tap: us.Plus, hold: RCtrl, term: 200ms);
K1 => tap_or_hold(tap: VolumeUp, hold: hold_lower(), term: 200ms);
```

Expected: **accepted**. Follows from: Rules 3.1, 3.7, 3.11, 3.12.

### TV 3.33 — Several modifiers added in a row *(static)*

```
const CtrlShiftT = LCtrl + LShift + T;
const SameChord = LShift + (LCtrl + T);
const CtrlAlt = LCtrl + LAlt;
```

Expected: **accepted** — `CtrlShiftT` and `SameChord` are both (`T`,
{`LCtrl`, `LShift`}, ∅), and `CtrlAlt` is the keyless key intent
(nothing, {`LCtrl`, `LAlt`}, ∅). Follows from: Rule 3.12.

### TV 3.34 — Two keys in one key intent *(static)*

```
const Both = LShift + A + B;
```

Expected: **error** — `LShift + A` has the key `A` and `B` has the key
`B`; a key intent has at most one key. Follows from: Rule 3.12.

## Decisions and Claude's calls

Decided with the owner:

- Output values are host keys, modifiers and consumer controls only; a
  character such as `+` is a key intent reached through standard-library
  host-layout constants. No character literals in the core, and no
  string macros (ch. 9).
- `+` combines two key intents (their modifiers joined, the one key
  kept), so chords of several modifiers are written as they read:
  `LCtrl + LShift + T`. Two keys in one `+` are an error in a
  compile-time context; at run time the right operand's key is kept, so
  forming a key intent never fails (issue #27).
- A key intent can add and suppress modifiers; adding is the default.
  This covers custom shifted pairs, keycap legends that differ from the
  host layout, and key overrides such as Shift + Backspace → Delete
  without a separate mechanism.
- Claims are recorded per activation, and reports are derived from them,
  so ending one of two claims of a host key does not remove it. A host
  key newly claimed while already reported is reported again (removed,
  then added back).
- Host key repeat is outside a program's meaning; repeating in the
  keyboard is an ordinary behavior that taps on a timer.
- Layers are not core: the core has declared shared state with finite
  types, and keymaps choose behaviors from an input source and the
  state.
- The keymap is applied at press time, and the release goes to the same
  activation.
- There is no core notion of "action"; what a key does is a behavior.
- Semantic time is a non-wrapping integer count of microseconds, hidden
  from programs. Programs see only durations, with units, and deal with
  time by waiting and racing. There is no type for points in time.
  Implementations may represent time with any width.
- Programs may declare resident behaviors, activated at the start of a
  run, for behavior that belongs to no single key (host events, watching
  all key presses).
- Academic papers may be cited in the specification where useful.

*Decided with the owner in the review of the pull request:*

- Names: *key intent* (not "stroke", which suggests typing, and not
  "modded key", since a key intent may also suppress modifiers);
  *claim* (not "hold", which would clash with the hold of tap-hold;
  "press" stays reserved for input events); *host key* for the output
  item on the HID keyboard page (a bare "key" was ambiguous with physical
  keys). *Activation* is kept.
- The specification uses American spelling ("behavior").
- Every rule has a *Consequences* paragraph; a *Reading* is added where
  the target reader needs one.

*Claude's calls (first review):*

- When claims disagree about a modifier, the most recently begun claim
  that mentions it decides (Rule 3.14). This is what makes key overrides
  and custom shifted pairs work while a modifier is claimed, and it gives
  a definite answer when two key intents need opposite modifier states
  at once (TV 3.8).
- Claims are ordered by the sequence of claim changes, not by timestamp,
  so ties cannot occur (Rule 3.13). A finishing activation ends its
  remaining claims in one change; when one change alters both reports,
  the keyboard report is output first (Rule 3.15).
- Claiming a host key that is already reported outputs the previous
  report without it, then the new report, so modifier changes travel
  with the item added back (Rule 3.16).
- Left and right modifiers are distinct output items; the eight modifier
  usages are modifiers, not host keys. A key intent may have no host
  key. A key intent whose sets overlap is an error. Consumer controls are
  reported separately and take no modifiers.
- Encoder directions are input sources in the keymap (Rule 3.8).
- The list of host events (LED changes, suspend, resume) follows design
  doc §4.3; wireless connection events are added when wireless is
  specified. Oversized reports are left to the layer-boundary contract
  (ch. 4).
- The keymap must be total over input sources and state combinations
  and performs no effects (Rule 3.8).
- Test-vector notation `kb{…}` / `cc{…}` for report changes.

*Claude's calls (second review):*

- A run lasts from power-on or reset to power-off or reset; suspend and
  resume are events within it.
- Observable output is a sequence of output events, of which report
  changes are the only kind so far; LEDs and the bootloader are added in
  ch. 4 and ch. 6.
- Events are processed one at a time, each to completion, before the
  next (Rule 3.4). This is the usual assumption of synchronous reactive
  languages ("synchronous" in their sense: a reaction takes no logical
  time, not blocking I/O); ch. 5 states it precisely.
- A release always reaches the activation that received its press; ch. 5
  may deliver it to others as well, never instead (Rule 3.9). A release
  whose activation has finished has no effect on it.
- An encoder step is a press and a release of `e.d`, consecutive and at
  one timestamp, handled like a key's (Rule 3.9).
- Consumer controls are reported again like host keys, so encoder steps
  are not lost while another key claims the same control (Rule 3.16).
- Resident behaviors are ordinary activations except for how they
  start; their start order is declaration order within a module and
  module order across modules (Rules 3.10, 10.13).
- The `+` notation for key intents and its corner cases (keyless key
  intents, adding an already-added modifier, adding a suppressed one) are
  defined in Rule 3.12. Duration subtraction and multiplication from
  either side are allowed (Rule 3.3).
- Before the first output, both reports count as empty (Rule 3.15).

*Claude's calls (pull-request review):*

- The concepts are sorted into three tiers: values, types and
  declarations; mechanisms; devices of the specification. Claims are a
  mechanism: a behavior makes and ends them but cannot inspect them.
- The constructor for key intents is `intent(…)`.
- Concepts and rules are ordered along the path of an event through a
  program — setting, time, inputs, behaviors and state, outputs — so
  that each refers only to earlier ones. The remaining forward
  references are marked: host to reports and host events, behaviors and
  effects to each other, and effects to claims. Claims come with the
  outputs, after activations, because a claim belongs to an activation
  and reports are computed from claims. Rule numbers used before this
  reordering map to the current ones as follows:

  | Earlier | 3.1 | 3.2 | 3.3 | 3.4 | 3.5 | 3.6 | 3.7 | 3.8 | 3.9 | 3.10 | 3.11 | 3.12 | 3.13 | 3.14 | 3.15 | 3.16 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | Current | 3.1 | 3.4 | 3.2 | 3.3 | 3.11 | 3.12 | 3.13 | 3.14 | 3.15 | 3.16 | 3.5 | 3.6 | 3.8 | 3.9 | 3.7 | 3.10 |

- After a fresh-reader review of the restructured chapter: host events
  join the input rules (Rule 3.5); a modifier alone stands for a keyless
  key intent (Rules 3.1, 3.12); the keymap's reading of shared state is
  part of applying it, not an effect of any behavior (Rule 3.8); a tap is
  always a single pair of claim changes, and longer suppression is a
  longer claim (Rules 3.14, 3.15); a claim change begins one claim or
  ends claims of one activation (Rule 3.13); the hardware and behavior
  layers are defined; output-side wording avoids "press".
- *Keyboard* and *host* are defined (owner's request); the host's
  interpretation of reports (layout, repeat) is outside a program's
  meaning, in line with Rule 3.5.
- *Revised with the memory bound (Rule 7.27):* Rule 3.13 says which
  claim ending an item ends (the activation's most recently begun claim
  of it, or none) and that the number of claims an activation holds is
  bounded by Rule 5.17 (see ch. 5's decisions).
- *In the consistency review of the whole specification (Claude's
  calls):* Rule 3.9 applies the keymap to the state as it is when the
  press reaches it, since a deferred press reaches it only when it is let
  through (Rules 5.5, 8.9); an encoder step's press and release have no
  input event or timer between them, while claim-change events may come
  between (Rule 5.15); host LEDs are named by Rule 7.3's `HostLed`
  (owner); TVs 3.12 and 3.14 exclude indicators, which output at
  timestamp 0 (Rule 4.25); `tap_or_hold` in the vectors is ch. 5's simple
  tap-hold, since the library's takes a decision function.

## Open questions left

- Ordering of input events with the same timestamp, including a step and
  a key press, is settled in ch. 4 (Rule 4.14); ordering of events and
  timers with the same timestamp is settled in ch. 5 (Rule 5.4).
- When a press is delivered to a running activation instead of starting
  a new one, e.g. the second tap of a tap dance, is settled in ch. 5
  (Rule 5.5).
- Which events reach resident behaviors, and whether an event a
  resident behavior receives also reaches key activations, is settled in
  ch. 5 (Rules 5.2, 5.5).
- How many activations can be running at once is bounded in ch. 5
  (Rule 5.14).
- Whether a behavior should keep a tapped key intent claimed for longer
  than a tap, e.g. until the next key press, so that its suppressed
  modifiers come back later: settled in ch. 9: it does not; Rule 3.15
  is unchanged, and a behavior that wants it claims the key intent for
  longer.
- What tapping a behavior means is settled in ch. 5 (`become tap`,
  Rule 5.10).
- Whether a behavior can obtain an elapsed duration as a value, e.g.
  how long a key was held: settled in ch. 6 (Rule 6.8): it cannot;
  durations are compared by racing events against timeouts.
- The maximum duration, the integer types, and the result of duration
  arithmetic that exceeds the maximum or goes below zero: settled in
  ch. 7 (Rules 7.8, 7.9).
- The exact list of host keys, modifiers and consumer controls: settled
  in ch. 7 (Rule 7.3).
- The order in which resident behaviors of different modules start:
  settled in ch. 10 (Rule 10.13): module order, in which a module comes
  after the modules it imports.
- Sending text as a sequence of key intents: not provided (ch. 9).
- Pointer reports and motion events (later revision).
