# 8. Standard library

> Status: draft. Syntax in this chapter is illustrative until ch. 10 is
> approved.

## Overview

Chapters 2–7 deliberately left tap-hold, tap dance, key overrides and
the like out of the language: they were to be behaviors written in Jobo
on top of the rules of ch. 4 (Principles 1.5, 1.6). This chapter writes
the ones the standard library provides, and is the test that the
earlier chapters suffice (Principle 1.1). Every library declaration is
ordinary Jobo code that a user could have written; the library has no
privileges.

The design in a few sentences:

- **Policies are functions, not flags (Principle 1.7).** A tap-hold key
  is one behavior, `tap_or_hold`, that takes a **decision function**.
  `tap_or_hold` does the waiting, deferring, timing and handling of `full`;
  the decision function looks at one thing that happened while the key
  was undecided — another key pressed, a key released, the term ended,
  the key itself released — and says *tapped*, *held* or *undecided*.
  The library provides the usual decision functions (decide by the term
  alone, hold on another key's press, permissive, same-hand chords), and
  combining them is a few lines of ordinary code in which the order of
  the cases is the order of priority.
- **What happens before or after the decision is outside
  `tap_or_hold`.** Flow tap (a key pressed while typing quickly is
  always a tap) chooses before `tap_or_hold` starts; `linger`, given as
  its tap, decides what a second press soon
  after a tap means, which covers quick tap (re-press to repeat) and tap
  dance (count taps) with one behavior.
- **Timing is explicit.** Every duration is an argument. The library
  has no default terms; a program names its own constants, and can give
  each key its own value with a grid (Rule 7.3).
- **Small fixed things.** `noop`, the behavior that does nothing;
  constants for characters on US and Japanese host layouts; the default
  deferral capacity; and `override`, which writes the common key
  override as an output mapping.

Features the owner does not use — combos, Caps Word, Repeat Key,
one-shot keys, leader sequences, auto shift, speculative hold — are not
library declarations in this revision. The Examples write each of them
in Jobo, which is the check of expressiveness Principle 1.1 asks for;
a user can copy them.

```
                     ┌──────────────── tap_or_hold ────────────────┐
 press ─▶ flow_tap? ─┤ waits deferring; each observation ─▶ decide │─▶ tapped: tap t ─▶ (t may be linger)
          (before)   │ (other press / release / term / own release)│─▶ held:   become h
                     └─────────────────────────────────────────────┘
```

## Concepts

Terms from earlier chapters (behavior, activation, deferring wait,
`full`, become, tap, output mapping, coercion, layer block, …) are used
as defined there.

- **Standard library** — the declarations of this chapter, written in
  Jobo (Rule 8.1).
- **Observation** — a value of the library type `Observation`
  describing one thing that happened while a tap-hold key was
  undecided: another input source pressed, an input source whose press
  the key deferred released, the term ended, or the key itself released
  (Rule 8.5). It describes an event; it is not an event (there is no
  event type, Rule 6.19).
- **Verdict** — `tapped`, `held` or `undecided`: what a decision
  function answers (Rule 8.5).
- **Decision function** — a function from the tap-hold key's own input
  source and an observation to a verdict, which may read shared state
  and does nothing else (Rule 8.5).
- **Term** — the duration after which a tap-hold key that is still
  undecided is asked once more, with the observation `term_ended`
  (Rule 8.6).
- **Lingering** — staying after one's key is released, to decide what
  the key's next press means (Rule 4.14's reading); `linger` is the
  library behavior that does so (Rule 8.7).
- **Window** — the duration a lingering behavior waits for its key's
  next press (Rule 8.7).
- **Host-layout constant** — a key intent that produces a given
  character on a given host keyboard layout (ch. 2; Rule 8.3).
- **Hand** — `left` or `right`: the library type that a program's
  function over keys returns to say which hand presses each key
  (Rule 8.5).

## Rules

### Rule 8.1: The standard library `[MVP core]`

The standard library is a set of declarations written in Jobo. The
library source this chapter gives is normative for its meaning: an
implementation may realize a library declaration differently, for
example natively, provided every program observes the same behavior as
with the source given here (Principle 1.8). Library declarations use
only constructs of chapters 2–7 and have no privileges: any program may
declare behaviors, functions, types and constants the same way. Every
declaration the library offers to programs is exported, with its
signature and effect list written (Rule 6.14); helpers such as
`tap_some` and the state `typing_recent` are not exported. How a program refers to the library, and which of
its names are in scope without an import, is ch. 9's.

Findings that arise from the arguments a use passes to a library
declaration are reported at that use (Rule 6.20); the library itself
draws no warnings.

*Consequences:* whatever the library does, a user can do differently
with the same constructs, so a missing policy is never a reason to
leave the language (Principle 1.7). An implementation that speeds up
`tap_or_hold` natively must keep its observable behavior identical to
the source in Rule 8.6, including the order of report changes.

### Rule 8.2: Doing nothing `[MVP core]`

```
export behavior noop() { }
```

`noop` is the behavior whose code is empty: its activation finishes in
the reaction to the press that started it (Rule 4.12), claims nothing
and defers nothing. Its key's release then reaches no activation and
has no effect (Rule 2.9).

*Reading:* a key bound to `noop` does nothing when pressed. In a layer
block it is not transparent: `none` lets the lookup go on down the chain
(Rule 7.7), `noop` stops it there and does nothing.

*Consequences:* a layer can block a key of the layers below it by
giving it `noop` (TV 8.2). Writing `noop` or `noop()` is ch. 10's
choice; this chapter writes `noop`.

### Rule 8.3: Host-layout constants `[MVP stretch]`

The library has two modules of host-layout constants, `us` for the US
host layout and `jis` for the Japanese (JIS) host layout. Each module has
one constant of type `KeyIntent` for each printable ASCII character
other than letters, digits and space; `jis` also has one for `¥`. A
constant is

- `LShift + k`, if the layout types the character with Shift and the
  host key *k*;
- `intent(k, suppress: {LShift, RShift})`, if the layout types it with
  the host key *k* alone.

The host keys are those of the tables below, which use illustrative
host key names (the names are ch. 10's; Rule 6.3).

US host layout:

| character | host key | Shift | | character | host key | Shift |
|:-:|---|:-:|-|:-:|---|:-:|
| `!` | `N1` | yes | | `-` | `Minus` | no |
| `@` | `N2` | yes | | `_` | `Minus` | yes |
| `#` | `N3` | yes | | `=` | `Equal` | no |
| `$` | `N4` | yes | | `+` | `Equal` | yes |
| `%` | `N5` | yes | | `[` | `LeftBracket` | no |
| `^` | `N6` | yes | | `{` | `LeftBracket` | yes |
| `&` | `N7` | yes | | `]` | `RightBracket` | no |
| `*` | `N8` | yes | | `}` | `RightBracket` | yes |
| `(` | `N9` | yes | | `\` | `Backslash` | no |
| `)` | `N0` | yes | | `\|` | `Backslash` | yes |
| `;` | `Semicolon` | no | | `` ` `` | `Grave` | no |
| `:` | `Semicolon` | yes | | `~` | `Grave` | yes |
| `'` | `Quote` | no | | `,` | `Comma` | no |
| `"` | `Quote` | yes | | `<` | `Comma` | yes |
| `.` | `Period` | no | | `/` | `Slash` | no |
| `>` | `Period` | yes | | `?` | `Slash` | yes |

JIS host layout (`International1` is usage 0x87, `International3` 0x89,
`NonUsHash` 0x32):

| character | host key | Shift | | character | host key | Shift |
|:-:|---|:-:|-|:-:|---|:-:|
| `!` | `N1` | yes | | `-` | `Minus` | no |
| `"` | `N2` | yes | | `=` | `Minus` | yes |
| `#` | `N3` | yes | | `^` | `Equal` | no |
| `$` | `N4` | yes | | `~` | `Equal` | yes |
| `%` | `N5` | yes | | `@` | `LeftBracket` | no |
| `&` | `N6` | yes | | `` ` `` | `LeftBracket` | yes |
| `'` | `N7` | yes | | `[` | `RightBracket` | no |
| `(` | `N8` | yes | | `{` | `RightBracket` | yes |
| `)` | `N9` | yes | | `]` | `NonUsHash` | no |
| `;` | `Semicolon` | no | | `}` | `NonUsHash` | yes |
| `+` | `Semicolon` | yes | | `\` | `International1` | no |
| `:` | `Quote` | no | | `_` | `International1` | yes |
| `*` | `Quote` | yes | | `¥` | `International3` | no |
| `,` | `Comma` | no | | `\|` | `International3` | yes |
| `<` | `Comma` | yes | | `.` | `Period` | no |
| `>` | `Period` | yes | | `/` | `Slash` | no |
| `?` | `Slash` | yes | | | | |

The names of the constants are ch. 10's, and must not reuse the names
of built-in constants (Rule 6.17); this chapter writes them as `us.Plus`,
`jis.Colon`, `jis.At` and so on.

*Reading:* `us.Plus` is "whatever makes a US-layout host type `+`",
and `jis.Colon` the same for a JIS host. A character typed without Shift
forces Shift off, so it comes out right even while a Shift key is held.

*Consequences:* a keymap for a JIS host types `:` with `jis.Colon`
whatever the keycap says (TV 8.4). Adding Shift to an unshifted
character, `LShift + jis.Colon`, is a static error, since the key intent
would add and suppress `LShift` (Rule 2.12; TV 8.5). Letters and
digits are the same on both layouts and are written as host keys.
Constants for further host layouts can be added without changing
existing programs.

### Rule 8.4: Default deferral capacity `[MVP stretch]`

A program that does not declare its deferral capacity (Rule 4.13) has a
deferral capacity of 16 events. Where a program declares it is ch. 9's.

*Reading:* up to 16 events can wait behind undecided keys at once.
That is eight keys pressed and released while a tap-hold key is held,
which fast rolling over home-row keys does not reach in practice.

*Consequences:* a tap-hold key that would defer a seventeenth event
receives `full` and decides (TV 8.6). Whether `full` can happen at all
for a program is in its build report (Rule 6.24).

### Rule 8.5: Decisions between tap and hold `[MVP stretch]`

The library declares:

```
export type Observation =
    other_pressed(InputSource)    // another input source was pressed
  | other_released(InputSource)   // an input source whose press the key deferred was released
  | term_ended                    // the term ran out
  | self_released                 // the key itself was released

export type Verdict = tapped | held | undecided

export type Hand = left | right
```

A **decision function** is a function of type
`(InputSource, Observation) -> Verdict`. Its first argument is the
tap-hold key's own input source. A decision function must perform no
effect other than `reads`: `tap_or_hold` (Rule 8.6) calls it in the
guards of its wait, and a guard may only read (Rule 4.3), so a use whose
decision function does more is a static error, reported at that use
(Rule 6.20). The
library provides these decision functions and helpers:

```
// Decide by the term alone: a tap if released before it, otherwise a hold.
export fn by_term(me: InputSource, o: Observation) -> Verdict =
  match o { self_released => tapped, term_ended => held, _ => undecided }

// A hold as soon as another input source is pressed.
export fn hold_on_other_press(me: InputSource, o: Observation) -> Verdict =
  match o {
    other_pressed(_) | term_ended => held
    self_released                 => tapped
    _                             => undecided
  }

// A hold when another key is pressed and released while the key is down.
export fn permissive(me: InputSource, o: Observation) -> Verdict =
  match o {
    other_released(_) | term_ended => held
    self_released                  => tapped
    _                              => undecided
  }

// A tap when another key of the same hand is pressed; otherwise undecided.
export fn chordal(hand: (PhysicalKey) -> Hand, me: InputSource,
                  o: Observation) -> Verdict ! hand =
  match o {
    other_pressed(key(k)) => match me {
      key(j) if hand(j) == hand(k) => tapped
      _                            => undecided
    }
    _ => undecided
  }

// The first verdict unless it is undecided.
export fn first_decided(a: Verdict, b: Verdict) -> Verdict =
  if a == undecided then b else a
```

*Reading:* a decision function is a small table from "what just
happened" to "tap, hold, or keep waiting". `chordal` takes the
program's own function saying which hand presses each key, since that
is a fact about the keyboard (Rule 6.4), and decides only the same-hand
case; `first_decided` puts one partial decision in front of another.

*Consequences:* combining policies is a short function in which the
order of the cases is their priority (Principle 1.7; Examples):

```
fn home_row(me: InputSource, o: Observation) -> Verdict =
  first_decided(chordal(hand, me, o), permissive(me, o))
```

A decision function sees one observation at a time; it does not see
what came before. A policy that depends on history, such as "a hold once
two other keys have been pressed", is written as a behavior of its own
(ch. 4). Encoder steps are input sources too, so `hold_on_other_press`
holds when an encoder is turned; `chordal` leaves them undecided, since
they are not keys.

### Rule 8.6: Tap or hold `[MVP stretch]`

```
export behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration,
    decide f: (InputSource, Observation) -> Verdict) ! await, t, h, f {
  match await deferring {
    release(self)                                         => if f(self, self_released) == held
                                                             then become h else tap t
    press(other s)      if f(self, other_pressed(s)) == tapped  => tap t
    press(other s)      if f(self, other_pressed(s)) == held    => become h
    release(deferred s) if f(self, other_released(s)) == tapped => tap t
    release(deferred s) if f(self, other_released(s)) == held   => become h
    after(d)                                              => if f(self, term_ended) == tapped
                                                             then tap t else become h
    full                                                  => become h
  }
}
```

`self` is the activation's own input source (Rule 6.19). While the key
is undecided, every input event that reaches it is either decided on or
deferred (claim-change events pass, Rule 4.15):

- A press of another input source, or the release of an input source
  whose press the key deferred, is offered to *f*. If *f* answers
  `undecided`, every guard of that outcome is false, so the event is
  one the activation is not waiting for: it is deferred and the wait,
  with its timer, goes on (Rules 4.3, 4.5).
- The key's own release is always decided: `held` becomes the hold,
  and `tapped` or `undecided` taps.
- At the end of the term, `tapped` taps, and `held` or `undecided`
  becomes the hold.
- `full` becomes the hold, without asking *f* (Rule 4.13).

A release of an input source whose press the key did not defer (it was
pressed before the key) is not offered to *f*; it is deferred like any
other event the key is not waiting for.

*Reading:* `tap_or_hold` keeps everything back until the decision
function says what the key is, and asks it about each thing that
happens. Answering "undecided" costs nothing: the term keeps running
from the press.

*Consequences:* the term counts from the press however many times *f*
answers `undecided` (TV 8.13). `t` and `h` can be any behaviors
(Principle 1.2): a consumer control as the tap and a key intent with two
modifiers as the hold (TV 8.18), a layer behavior as the hold (ch. 7),
or `linger` as the tap (Rule 8.7). A hold decided at the key's own
release receives the press and then everything deferred, so it applies
to the keys pressed meanwhile (TV 8.16). Since *f* only reads, asking it
twice about one event gives one answer. Waiting without a term, as in
"a tap unless another key is pressed, however long the key is held",
is not provided: written as a behavior of its own it draws the warning
`defer_without_timeout` (Rule 6.20), as it should.

### Rule 8.7: Lingering after a tap `[MVP stretch]`

```
export behavior linger(now x: Option<Output>, retap r: Behavior,
                       otherwise o: Behavior, window w: Duration) ! await, claim, r, o {
  match await {
    release(self)  => ()
    press(other _) => { tap_some(x); tap o }        // interrupted while still held
  }
  tap_some(x)
  match await {
    press(self)               => { take; become r }
    press(other _) | after(w) => tap o
  }
}

fn tap_some(x: Option<Output>) ! claim = match x { some(y) => tap y, none => () }
```

When its key is released (at once, if `linger` is tapped, Rule 4.11),
`linger` taps *x* if there is one, and then waits, without deferring,
for at most *w*:

- if its key is pressed again, it takes the press and becomes *r*,
  which starts as of that press (Rule 4.10);
- if the window ends, or another input source is pressed, it taps *o*;
  a press of another input source then continues behind it (Rule 4.11),
  after *o*'s outputs.

If another input source is pressed while its key is still down, it taps
*x* if there is one and then *o* at once.

*Reading:* "after a tap, what does pressing the key again soon mean?"
*now* is output straight away, *retap* is what a second press becomes,
and *otherwise* is output if no second press comes.

*Consequences:* one behavior writes quick tap, tap dance and a tap dance
that outputs its first tap at once (Examples):

```
linger(now: Backspace, retap: Backspace, otherwise: noop, window: 150ms) // quick tap
linger(now: none, retap: CapsLock, otherwise: Esc, window: 200ms)        // tap dance
```

As the tap of `tap_or_hold`, a step of a tap dance has a hold; on its own
it has none and defers nothing, so no other key waits for it (TV 8.24).
A second press at exactly the end of the window is a retap (Rule 4.4;
TV 8.25). `linger` satisfies Rule 4.14: after its key's release, its
wait includes the key's next press, and it takes that press. Since
*x* is tapped and the behavior stays, *x* must be an output item or key
intent, not a behavior (Rule 4.11; TV 8.27).

### Rule 8.8: Flow tap

```
state typing_recent: bool = false

export behavior track_typing(idle d: Duration) ! await, writes {
  let hot = false
  loop {
    if hot {
      match await {
        press(other _) => typing_recent := true
        after(d)       => hot := false
      }
    } else {
      match await { press(other _) => { typing_recent := false; hot := true } }
    }
  }
}

export behavior flow_tap(tap t: Behavior, otherwise o: Behavior) ! reads, t, o {
  if typing_recent then become t else become o
}
```

`track_typing` is meant to be started as a resident behavior by the
program (Rule 2.10; illustrative: `resident typing = track_typing(idle:
150ms)`). As a resident it is at the front of the queue, so it sees each
press when it arrives, before the activation that the press starts; it
then sets `typing_recent` to whether the previous press came at most *d*
earlier. `flow_tap` reads `typing_recent` when it starts and becomes *t*
if it is true, *o* otherwise. Only `track_typing` writes
`typing_recent`.

*Reading:* a key pressed while you are typing quickly is its tap, at
once; a key pressed after a pause is whatever *otherwise* says,
typically a tap-hold.

*Consequences:* home-row keys do not turn into modifiers in the middle of
words (TV 8.28), and keep their hold after a pause (TV 8.29). "At most
*d* earlier" is inclusive (Rule 4.4; TV 8.30). A press that was deferred
starts its activation when it is replayed (Rule 4.7), so `flow_tap`
then reads `typing_recent` as left by the presses that arrived up to
the replay, not up to its own press. A program that uses `flow_tap`
without starting `track_typing` never sees `typing_recent` true; how a
library could start its own resident is ch. 9's (Open questions).

### Rule 8.9: Key overrides

```
export type Mod = ctrl | shift | alt | gui

export fn sides(m: Mod) -> Set<Modifier> =
  match m {
    ctrl => {LCtrl, RCtrl}, shift => {LShift, RShift},
    alt  => {LAlt, RAlt},   gui   => {LGui, RGui}
  }

export fn override(c: Output, mods: Set<Modifier>, key k: HostKey,
                   when w: Set<Mod>, to x: KeyIntent) -> Option<Output> {
  if c != kb(k) { return c }
  let off: Set<Modifier> = {}
  for m in w {
    if sides(m) ∩ mods == {} { return c }
    off := off ∪ sides(m)
  }
  kb(intent(x.key, add: x.add, suppress: x.suppress ∪ (off ∖ x.add)))
}
```

`override` is meant to be called from an output mapping (Rule 4.16):
`mapping shift_bspc(c, mods) = override(c, mods, key: Backspace, when:
{shift}, to: Delete)`. It replaces a claim of the host key *k* by *x*
when, for every element of *w*, a modifier of that kind (left or right)
is in *mods*; the replacement suppresses both sides of every kind in *w*,
except the modifiers *x* adds. Any other claim is left as it is.

*Reading:* "Shift + Backspace gives Delete, without the Shift." Either
Shift counts; Ctrl and Shift together are `when: {ctrl, shift}`.

*Consequences:* the override applies whenever the modifiers and the key
are reported together, in either order and however many modifier keys
are held, and stops when either is released (Rule 4.16; TVs 8.31–8.33,
8.37). Keeping the modifier, telling left
from right, or limiting the override to a layer (`nav in layers`) is a
mapping written by hand with one `if`. A claim of *k* with modifiers of
its own (such as `LCtrl + Backspace`) is not a claim of `kb(k)` and is
left alone.

## Examples

All syntax is illustrative. The keyboard has keys `K0`, `K1`, … and,
where a grid is used, the layout `ansi` of ch. 7.

### Using the library

**A home-row modifier with chords and flow tap.** `hand` is the
program's own function over keys, written as a grid (Rule 7.3).

```
fn hand(k: PhysicalKey) -> Hand = grid ansi {
  left  left  left  right right right
  left  left  left  right right right
  _     _     left  right _     _
}

fn home_row(me: InputSource, o: Observation) -> Verdict =
  first_decided(chordal(hand, me, o), permissive(me, o))

const home_term = 200ms

fn hrm(t: HostKey, h: Modifier) -> Behavior =
  flow_tap(tap: t, otherwise: tap_or_hold(tap: t, hold: h, term: home_term,
                                          decide: home_row))

resident typing = track_typing(idle: 150ms)

base main {
  K10 => hrm(A, LGui)
  K11 => hrm(S, LAlt)
  …
}
```

Each policy is one case: the same-hand rule first, then the permissive
rule, then the term. Dropping the same-hand rule is deleting
`chordal(…)`; making one key slower is giving it another term.

**A term per key.** `[MVP stretch]` The little fingers get a longer term.

```
fn term_of(k: PhysicalKey) -> Duration = grid ansi {
  250ms 200ms 200ms 200ms 200ms 250ms
  250ms 200ms 200ms 200ms 200ms 250ms
  _     _     200ms 200ms _     _
}
```

`K10 => tap_or_hold(tap: A, hold: LGui, term: term_of(K10), decide:
home_row)`.

**The owner's Backspace.** `[MVP stretch]` Tap for Backspace, hold for
Ctrl, and press again soon after a tap to keep Backspace down:

```
K0 => tap_or_hold(tap: linger(now: Backspace, retap: Backspace,
                              otherwise: noop, window: 150ms),
                  hold: LCtrl, term: 200ms, decide: by_term)
```

It differs from ch. 4's `bspc_ctrl` in one case: a press of another key
during the window ends the window, so "Backspace, B, Backspace" types
three keys rather than repeating the second Backspace (TV 8.38;
ch. 4's TV 4.14 lets the other key pass and keeps the window).

**A tap dance.** `[MVP stretch]` One tap for `Esc`, two for `CapsLock`, three for a
layer toggle; holding on the first tap gives `LCtrl`, and holding on the
second gives `LGui`:

```
K0 => tap_or_hold(
        tap: linger(now: none, otherwise: Esc, window: 200ms,
                    retap: tap_or_hold(
                      tap: linger(now: none, otherwise: CapsLock, window: 200ms,
                                  retap: toggle(nav)),
                      hold: LGui, term: 200ms, decide: by_term)),
        hold: LCtrl, term: 200ms, decide: by_term)
```

Each step's hold is decided by the same decision functions as any
tap-hold key, and a step without a hold is a bare `linger`, which keeps
no other key waiting.

**A tap dance that outputs at once.** `[MVP stretch]` `Backspace` at the first tap,
without waiting for the window; a second tap deletes the word before it
as well (`LCtrl + Backspace` on most hosts):

```
K0 => linger(now: Backspace, retap: LCtrl + Backspace, otherwise: noop,
             window: 200ms)
```

**A key override.** `mapping shift_bspc(c, mods) = override(c, mods,
key: Backspace, when: {shift}, to: Delete)`, and, by hand, one that
keeps the Shift and applies only on the `nav` layer:
`mapping nav_ins(c, mods) = if nav in layers and c == kb(Backspace) and
LShift in mods then kb(Insert) else c`.

**Characters on a JIS host.** `K0 => jis.Colon`, `K1 => jis.At`,
`K2 => tap_or_hold(tap: jis.Plus, hold: LCtrl, term: 200ms, decide:
by_term)`.

### Checks of expressiveness

These are not library declarations. Each is Jobo that a program can
copy; together they check that the earlier chapters suffice.

**A combo of any number of keys.** Started by the first member pressed.
While undecided it defers everything; a member's press removes the
member from those still missing, and any other event, or the window
running out, gives up in favor of the key's own behavior *o*. When all
members are down, it becomes `absorb`, which takes the deferred member
presses so that they start nothing, claims the result, and ends it
when any member is released (the owner's choice).

```
behavior combo(keys ks: Set<PhysicalKey>, result x: Output, window w: Duration,
               otherwise o: Behavior) ! await, claim, o {
  let rest = match self { key(k) => ks ∖ {k}, _ => ks }
  loop {
    match await deferring {
      press(other key(k)) if k in rest => {
        rest := rest ∖ {k}
        if rest == {} { become absorb(ks, x) }
      }
      press(other _) | release(self) | release(deferred _) | after(w) | full => become o
    }
  }
}

behavior absorb(keys ks: Set<PhysicalKey>, result x: Output) ! await, claim {
  let rest = match self { key(k) => ks ∖ {k}, _ => ks }
  while rest != {} {
    match await { press(other key(k)) if k in rest => { take; rest := rest ∖ {k} } }
  }
  claim x
  match await {
    release(self)                          => ()
    release(other key(k)) if k in ks       => ()
  }
}
```

`absorb` receives the deferred presses one at a time (Rule 4.10), takes
each, and the releases of those presses come to it (Rule 4.5). A key
that is in two combos nests them through *o*, the larger first:
`combo({A, S, D}, Tab, 30ms, otherwise: combo({A, S}, Esc, 30ms,
otherwise: a_own))`. A combo only on some layers is one written only in
those layers' blocks.

*Limitation.* Each member's press re-enters the wait, and a wait's
timeout counts from the reaction that reached it (Rule 4.3), so for
three or more keys the window applies between one member's press and
the next, not from the first press to the last. Two-key combos are
exact. A timeout measured from the key's own press would remove the
difference (Open questions).

**Caps Word.** As in ch. 4, plus the key that turns it on:

```
state caps_word: bool = false
mapping caps(c, mods) = if caps_word then shift_letter(c) else c
resident end_caps_word {
  loop { match await { began(x) if caps_word and not word_key(x) => caps_word := false } }
}
behavior caps_word_on() ! writes { caps_word := true }
```

**Repeat Key.** A resident records the last output that began; the key
claims it again while held.

```
state last: Option<Output> = none
resident record_last {
  loop { match await { began(x) if not is_modifier(x) => last := some(x) } }
}
behavior repeat() ! await, claim, reads {
  match last {
    some(x) => { claim x; match await { release(self) => () } }
    none    => ()
  }
}
```

**One-shot modifier.** TV 4.26 of ch. 4.

**One-shot layer.** The layer stays on after the key is released until
the next key is released; the next key's press passes this activation
and is looked up with the layer on (Rule 7.9).

```
behavior one_shot_layer(l: Layer) ! await, writes {
  scoped layers += {l}
  match await { release(self) => () }
  match await {
    press(self)    => take                      // pressed again: cancel
    press(other s) => match await {
      release(s)  => ()
      press(self) => take
    }
  }
}
```

**Leader sequences.** After the leader key, the next keys are taken and
matched against sequences; a pause of one second, or pressing the
leader again, cancels.

```
behavior leader() ! await, claim {
  match await { release(self) => () }
  match await {
    press(self)          => take
    press(other key(K3)) => { take; tap LGui + F }
    press(other key(K4)) => {
      take
      match await {
        press(self)          => take
        press(other key(K4)) => { take; tap LCtrl + LShift + D }
        press(other _) | after(1s) => ()
      }
    }
    press(other _) | after(1s) => ()
  }
}
```

**Auto shift.** Held past the term, a key gives its shifted form:
`fn auto_shift(x: HostKey) -> Behavior = tap_or_hold(tap: x, hold:
LShift + x, term: 180ms, decide: by_term)`.

**Speculative hold.** The modifier is sent at the press, so that a
modifier with a mouse click needs no wait; if the key turns out to be a
tap, the modifier is withdrawn just before the tap.

```
behavior speculative(tap t: Behavior, hold m: Modifier, term d: Duration) ! await, claim, t {
  claim m
  match await deferring {
    release(self)   => { end m; tap t }
    after(d) | full => match await { release(self) => () }   // keep m; deferred events go on
  }
}
```

It does not `become m` on a hold: `become` ends the behavior's claims
before the new behavior claims (Rule 4.10), which would send the
modifier's release and press again. Keeping the claim and waiting for
the release avoids that. The host still sees the modifier pressed and
released alone before a tap, which some hosts react to.

**The reference Backspace (design doc §4.4).** ch. 4's `bspc_shift` is
not a tap-hold in the library's sense — after its term it starts
outputting Backspace and can still switch to Shift — so it is a behavior
of its own, as written there.

## Negative examples

Each is rejected statically; the test vectors give the verdicts.

- Adding Shift to a host-layout constant typed without Shift (TV 8.5).
- A decision function that writes shared state (TV 8.19).
- A decision function of the wrong type (TV 8.20).
- A behavior as the `now` of `linger` (TV 8.27).

## Test vectors

Notation as in ch. 4: `kb{…}` and `cc{…}` are report changes, `—` means
no output, several outputs in a row are output in the order listed,
times are in milliseconds. Unless a setup says otherwise, every key not
mentioned is bound to a plain host key (`K1 => B`, `K2 => C`, …), keys
are declared in the order `K0`, `K1`, …, `hand` gives `left` for `K0`
and `K1` and `right` for every other key, and the deferral capacity is
large enough not to be reached. `th(f)` stands for `tap_or_hold(tap: A,
hold: LShift, term: 200ms, decide: f)`.

### TV 8.1 — A key that does nothing *(dynamic)* `[MVP core]`

Setup: `K0 => noop`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 100    | release K0 | —               |

Follows from: Rules 8.2, 4.12, 2.9.

### TV 8.2 — `noop` blocks, `none` is transparent *(dynamic)* `[MVP stretch]`

Setup: the layers of ch. 7 (`type Layer = nav`, `state layers:
Set<Layer> = {}`, `momentary`); the keymap is `chain layers { nav =>
nav_map } over base_map`; `base_map` gives `K0 => momentary(nav)`,
`K1 => B` and `K2 => C`; `nav_map` gives `K0 => none`, `K1 => noop`
and `K2 => none`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K1   | —               |
| 20     | release K1 | —               |
| 30     | press K2   | kb{C}           |
| 40     | release K2 | kb{}            |
| 50     | release K0 | —               |

Follows from: Rules 8.2, 7.7.

### TV 8.3 — A US character with Shift *(dynamic)* `[MVP stretch]`

Setup: `K0 => us.Plus`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{LShift, Equal}   |
| 50     | release K0 | kb{}                |

Follows from: Rules 8.3, 2.12, 2.14.

### TV 8.4 — JIS characters, with and without Shift held *(dynamic)*

Setup: `K0 => jis.Colon`, `K1 => jis.Plus`, `K2 => LShift`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | kb{Quote}             |
| 10     | release K0 | kb{}                  |
| 20     | press K1   | kb{LShift, Semicolon} |
| 30     | release K1 | kb{}                  |
| 40     | press K2   | kb{LShift}            |
| 50     | press K0   | kb{Quote}             |
| 60     | release K0 | kb{LShift}            |
| 70     | release K2 | kb{}                  |

At 50 `jis.Colon` suppresses both Shifts and is the newest claim that
mentions `LShift`, so Shift is not reported while it lasts. Follows
from: Rules 8.3, 2.14.

### TV 8.5 — Shift added to an unshifted character *(static)*

```
base main { K0 => LShift + jis.Colon  … }
```

Expected: **error** — the key intent would add and suppress `LShift`,
formed in a compile-time context. Follows from: Rules 8.3, 2.12.

### TV 8.6 — The default deferral capacity *(dynamic)* `[MVP stretch]`

Setup: no deferral capacity declared; `K0 => tap_or_hold(tap: A, hold:
LShift, term: 1s, decide: by_term)`; `K1` … `K9` are each bound to `X`.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| 0      | press K0 | — |
| 10–160 | K1, K2, …, K8 each pressed and released in turn, one event every 10 ms | — |
| 170    | press K9 | kb{LShift}, then for each of K1 … K8 in turn kb{LShift, X} and kb{LShift}, then kb{LShift, X} |
| 200    | release K9 | kb{LShift} |
| 300    | release K0 | kb{} |

By 160 K0 defers 16 events; K9's press would be the seventeenth, so K0
receives `full` and becomes `LShift`, and the deferred events are let
through before K9's press passes. Follows from: Rules 8.4, 8.6, 4.13.

### TV 8.7 — Decided by the term: a tap *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(by_term)`.

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 100    | release K0 | kb{A} then kb{}   |

Follows from: Rules 8.5, 8.6, 4.11.

### TV 8.8 — Decided by the term: a roll stays a tap *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(by_term)`.

| t (ms) | input      | expected output              |
|-------:|------------|------------------------------|
| 0      | press K0   | —                            |
| 50     | press K1   | —                            |
| 80     | release K1 | —                            |
| 120    | release K0 | kb{A}, kb{}, kb{B}, kb{}     |

`by_term` answers `undecided` to K1's press and release, so both are
deferred and replayed after the tap. Follows from: Rules 8.5, 8.6, 4.7.

### TV 8.9 — Decided by the term: a hold with another key *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(by_term)`.

| t (ms) | input      | expected output            |
|-------:|------------|----------------------------|
| 0      | press K0   | —                          |
| 50     | press K1   | —                          |
| 200    | (timer)    | kb{LShift}, kb{LShift, B}  |
| 250    | release K1 | kb{LShift}                 |
| 300    | release K0 | kb{}                       |

Follows from: Rules 8.6, 4.10.

### TV 8.10 — Hold on another key's press *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(hold_on_other_press)`.

| t (ms) | input      | expected output            |
|-------:|------------|----------------------------|
| 0      | press K0   | —                          |
| 50     | press K1   | kb{LShift}, kb{LShift, B}  |
| 80     | release K1 | kb{LShift}                 |
| 120    | release K0 | kb{}                       |

At 50 K0 becomes `LShift`; K1's press, which K0 reacted to and did not
take, is handed to `LShift` and passes on. Follows from: Rules 8.5,
8.6, 4.10.

### TV 8.11 — Permissive: another key pressed and released *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(permissive)`.

| t (ms) | input      | expected output                        |
|-------:|------------|----------------------------------------|
| 0      | press K0   | —                                      |
| 50     | press K1   | —                                      |
| 80     | release K1 | kb{LShift}, kb{LShift, B}, kb{LShift}  |
| 120    | release K0 | kb{}                                   |

Follows from: Rules 8.5, 8.6, 4.10.

### TV 8.12 — Permissive: a roll is a tap *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(permissive)`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | —                     |
| 50     | press K1   | —                     |
| 100    | release K0 | kb{A}, kb{}, kb{B}    |
| 130    | release K1 | kb{}                  |

Follows from: Rules 8.5, 8.6, 4.7.

### TV 8.13 — The term counts from the press *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(permissive)`.

| t (ms) | input      | expected output                     |
|-------:|------------|-------------------------------------|
| 0      | press K0   | —                                   |
| 150    | press K1   | —                                   |
| 190    | press K2   | —                                   |
| 200    | (timer)    | kb{LShift}, kb{LShift, B}, kb{LShift, B, C} |
| 260    | release K1 | kb{LShift, C}                       |
| 270    | release K2 | kb{LShift}                          |
| 300    | release K0 | kb{}                                |

`permissive` answers `undecided` at 150 and 190; neither ends the wait,
so the timer set at the press expires at 200. Follows from: Rules 8.6,
4.3, 4.5.

### TV 8.14 — Same-hand key: a tap at once *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(home_row)`, with `home_row` as in Rule 8.5.

| t (ms) | input      | expected output        |
|-------:|------------|------------------------|
| 0      | press K0   | —                      |
| 50     | press K1   | kb{A}, kb{}, kb{B}     |
| 90     | release K1 | kb{}                   |
| 120    | release K0 | —                      |

`chordal` answers `tapped` (K0 and K1 are both left-hand keys), so
`first_decided` does too. K0 taps `A`; K1's press continues and starts
K1's activation. Follows from: Rules 8.5, 8.6, 4.11.

### TV 8.15 — Opposite-hand key: permissive decides *(dynamic)* `[MVP stretch]`

Setup: as TV 8.14.

| t (ms) | input      | expected output                        |
|-------:|------------|----------------------------------------|
| 0      | press K0   | —                                      |
| 50     | press K2   | —                                      |
| 80     | release K2 | kb{LShift}, kb{LShift, C}, kb{LShift}  |
| 120    | release K0 | kb{}                                   |

Follows from: Rules 8.5, 8.6.

### TV 8.16 — A hold decided at the key's own release *(dynamic)* `[MVP stretch]`

Setup: `fn always_hold(me: InputSource, o: Observation) -> Verdict =
match o { self_released | term_ended => held, _ => undecided }`;
`K0 => th(always_hold)`.

| t (ms) | input      | expected output                  |
|-------:|------------|----------------------------------|
| 0      | press K0   | —                                |
| 20     | press K1   | —                                |
| 50     | release K0 | kb{LShift}, kb{LShift, B}, kb{B} |
| 80     | release K1 | kb{}                             |

At 50 K0 becomes `LShift`, which receives K0's press, then K1's deferred
press, then K0's release. Follows from: Rules 8.6, 4.10.

### TV 8.17 — Released exactly at the end of the term *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(by_term)`.

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 200    | release K0 | kb{A} then kb{}   |

Follows from: Rules 8.6, 4.4.

### TV 8.18 — Any output as tap and hold *(dynamic)* `[MVP stretch]`

Setup: `K0 => tap_or_hold(tap: VolumeUp, hold: LCtrl + LShift, term:
200ms, decide: by_term)`.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | —                     |
| 100    | release K0 | cc{VolumeUp}, cc{}    |
| 300    | press K0   | —                     |
| 500    | (timer)    | kb{LCtrl, LShift}     |
| 600    | release K0 | kb{}                  |

Follows from: Rules 8.6, 2.11, Principle 1.2.

### TV 8.19 — A decision function that writes *(static)* `[MVP stretch]`

```
state seen: bool = false
fn noting(me: InputSource, o: Observation) -> Verdict ! writes {
  seen := true
  by_term(me, o)
}
base main { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: noting)  … }
```

Expected: **error** at the keymap entry — a decision function may only
read, since `tap_or_hold` calls it in a guard; the finding arises from
the argument, so it is reported at the use. Follows from: Rules 8.5,
8.1, 4.3, 6.20.

### TV 8.20 — A decision function of the wrong type *(static)* `[MVP stretch]`

```
fn yes(me: InputSource, o: Observation) -> bool = true
base main { K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: yes)  … }
```

Expected: **error** — `(InputSource, Observation) -> bool` is not the
type of the parameter. Follows from: Rules 8.5, 6.6.

### TV 8.21 — Quick tap: press again to hold Backspace *(dynamic)* `[MVP stretch]`

Setup: the owner's Backspace of the Examples on `K0`.

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | —                        |
| 100    | release K0 | kb{Backspace} then kb{}  |
| 180    | press K0   | kb{Backspace}            |
| 900    | release K0 | kb{}                     |

Then, separately:

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | —                        |
| 100    | release K0 | kb{Backspace} then kb{}  |
| 250    | (timer)    | —                        |
| 400    | press K0   | —                        |
| 600    | (timer)    | kb{LCtrl}                |
| 650    | release K0 | kb{}                     |

The same outputs as ch. 4's TV 4.13. At 250 the window ends and `noop`
is tapped; the press at 400 starts a new activation. Follows from:
Rules 8.6, 8.7, 4.11, 4.14.

### TV 8.22 — Tap dance: one tap and two taps *(dynamic)* `[MVP stretch]`

Setup: `K0 => linger(now: none, retap: CapsLock, otherwise: Esc,
window: 200ms)`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | —                   |
| 80     | release K0 | —                   |
| 280    | (timer)    | kb{Esc} then kb{}   |

Then, separately:

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 80     | release K0 | —                 |
| 150    | press K0   | kb{CapsLock}      |
| 220    | release K0 | kb{}              |

Follows from: Rules 8.7, 4.10, 4.14.

### TV 8.23 — Tap dance interrupted by another key *(dynamic)* `[MVP stretch]`

Setup: as TV 8.22.

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | —                        |
| 80     | release K0 | —                        |
| 120    | press K1   | kb{Esc}, kb{}, kb{B}     |
| 160    | release K1 | kb{}                     |

Follows from: Rules 8.7, 4.11, 4.5.

### TV 8.24 — A step without a hold keeps no key waiting *(dynamic)* `[MVP stretch]`

Setup: as TV 8.22.

| t (ms) | input      | expected output          |
|-------:|------------|--------------------------|
| 0      | press K0   | —                        |
| 50     | press K1   | kb{Esc}, kb{}, kb{B}     |
| 90     | release K1 | kb{}                     |
| 120    | release K0 | —                        |

`linger` does not defer: at 50, while K0 is still down, K1's press
interrupts it, `Esc` is tapped and K1's press passes on at once. K0's
release then reaches no activation. Follows from: Rules 8.7, 4.12.

### TV 8.25 — Second press exactly at the end of the window *(dynamic)* `[MVP stretch]`

Setup: as TV 8.22.

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 80     | release K0 | —                 |
| 280    | press K0   | kb{CapsLock}      |
| 300    | release K0 | kb{}              |

The press at 280 comes before the timer at 280. Follows from: Rules 8.7,
4.4.

### TV 8.26 — A tap dance step with a hold *(dynamic)* `[MVP stretch]`

Setup: `K0 => tap_or_hold(tap: linger(now: none, retap: CapsLock,
otherwise: Esc, window: 200ms), hold: LCtrl, term: 200ms, decide:
by_term)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 200    | (timer)    | kb{LCtrl}       |
| 300    | release K0 | kb{}            |

Then, separately:

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 80     | release K0 | —                 |
| 150    | press K0   | kb{CapsLock}      |
| 400    | release K0 | kb{}              |

At 80 the tap-hold taps `linger`, which lingers in the same activation
and takes the press at 150. Follows from: Rules 8.6, 8.7, 4.11.

### TV 8.27 — A behavior as `now` *(static)* `[MVP stretch]`

```
base main { K0 => linger(now: toggle(nav), retap: B, otherwise: noop, window: 200ms)  … }
```

Expected: **error** — `now` has type `Option<Output>`, and no coercion
leads from `Behavior` to it. Follows from: Rules 8.7, 6.7.

### TV 8.28 — Flow tap while typing *(dynamic)*

Setup: `resident typing = track_typing(idle: 150ms)`;
`K0 => flow_tap(tap: A, otherwise: th(permissive))`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | kb{B}           |
| 30     | release K1 | kb{}            |
| 100    | press K0   | kb{A}           |
| 400    | release K0 | kb{}            |

At 100 the resident sees K0's press 100 ms after K1's and sets
`typing_recent` to true before K0's activation starts, so `flow_tap`
becomes `A`, held for as long as K0 is. Follows from: Rules 8.8, 2.10,
4.2.

### TV 8.29 — Flow tap after a pause *(dynamic)*

Setup: as TV 8.28.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | kb{B}           |
| 30     | release K1 | kb{}            |
| 400    | press K0   | —               |
| 600    | (timer)    | kb{LShift}      |
| 650    | release K0 | kb{}            |

Follows from: Rules 8.8, 8.6.

### TV 8.30 — Flow tap exactly at the idle time *(dynamic)*

Setup: as TV 8.28.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | kb{B}           |
| 30     | release K1 | kb{}            |
| 150    | press K0   | kb{A}           |
| 200    | release K0 | kb{}            |

The press at 150 comes before the resident's timer at 150. Follows
from: Rules 8.8, 4.4.

### TV 8.31 — A key override, modifier first *(dynamic)*

Setup: `mapping shift_bspc(c, mods) = override(c, mods, key: Backspace,
when: {shift}, to: Delete)`; `K0 => LShift`, `K1 => Backspace`,
`K2 => RShift`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K2   | kb{RShift}      |
| 50     | press K1   | kb{Delete}      |
| 120    | release K2 | kb{Backspace}   |
| 300    | release K1 | kb{}            |

Either Shift counts, and both are suppressed. Follows from: Rules 8.9,
4.16, 2.14.

### TV 8.32 — A key override, key first *(dynamic)*

Setup: as TV 8.31.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | kb{Backspace}   |
| 50     | press K0   | kb{Delete}      |
| 100    | release K0 | kb{Backspace}   |
| 150    | release K1 | kb{}            |

At 50 the mapping starts replacing `Backspace`; the replacement moves to
the end of the list, after the claim of `LShift`, and decides `LShift`:
Shift is not reported. Follows from: Rules 8.9, 4.16, 2.14.

### TV 8.33 — An override that needs two modifiers *(dynamic)*

Setup: `mapping m(c, mods) = override(c, mods, key: K, when: {ctrl,
shift}, to: X)`; `K0 => LShift`, `K1 => LCtrl`, `K2 => K`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | kb{LShift}          |
| 10     | press K2   | kb{LShift, K}       |
| 20     | press K1   | kb{X}               |
| 30     | release K1 | kb{LShift, K}       |
| 40     | release K2 | kb{LShift}          |
| 50     | release K0 | kb{}                |

Follows from: Rules 8.9, 4.16.

### TV 8.34 — A combo of two keys ends at either release *(dynamic)*

Setup: the combo of the Examples; `K0 => combo({K0, K1}, Esc, 30ms,
otherwise: A)`, `K1 => combo({K0, K1}, Esc, 30ms, otherwise: B)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 20     | press K1   | kb{Esc}         |
| 90     | release K1 | kb{}            |
| 100    | release K0 | —               |

At 20 K0's combo becomes `absorb`, which takes K1's press and claims
`Esc`; K1's release ends it. Follows from: Rules 4.10, 4.5, 2.13.

### TV 8.35 — A combo whose window runs out *(dynamic)*

Setup: as TV 8.34.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press K0   | —                     |
| 30     | (timer)    | kb{A}                 |
| 40     | press K1   | —                     |
| 70     | (timer)    | kb{A, B}              |
| 80     | release K1 | kb{A}                 |
| 90     | release K0 | kb{}                  |

At 30 K0's combo becomes `A`. K1's press starts K1's combo, whose own
window ends at 70. Follows from: Rules 4.3, 4.10.

### TV 8.36 — No input *(dynamic)* `[MVP stretch]`

Setup: `K0 => th(by_term)`, `K1 => linger(now: none, retap: B,
otherwise: A, window: 200ms)`.

| t (ms) | input | expected output |
|-------:|-------|-----------------|
| —      | none  | —               |

Follows from: Rules 8.6, 8.7 (nothing happens without a press).

### TV 8.37 — A key override with both Shifts *(dynamic)*

Setup: as TV 8.31.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | kb{Backspace}   |
| 50     | press K0   | kb{Delete}      |
| 60     | press K2   | —               |
| 70     | release K0 | —               |
| 80     | release K2 | kb{Backspace}   |
| 100    | release K1 | kb{}            |

At 60 the claim of `RShift` is newer than the claim of `Backspace`, but
the replacement is at the end of the list, so it still suppresses both
Shifts and the report does not change. Follows from: Rules 8.9, 4.16,
2.14.

### TV 8.38 — Quick tap: another key ends the window *(dynamic)* `[MVP stretch]`

Setup: the owner's Backspace of the Examples on `K0`.

| t (ms) | input      | expected output                   |
|-------:|------------|-----------------------------------|
| 0      | press K0   | —                                 |
| 100    | release K0 | kb{Backspace} then kb{}           |
| 120    | press K1   | kb{B}                             |
| 140    | press K0   | —                                 |
| 160    | release K1 | —                                 |
| 200    | release K0 | kb{B, Backspace}, kb{B}, kb{}     |

At 120 `linger` taps `noop`, and K1's press passes on. The press at 140
starts a new `tap_or_hold`, which defers K1's release; at 200 it taps,
and the release is let through. Follows from: Rules 8.6, 8.7, 4.6,
4.7.

## MVP

- `[MVP core]`: Rule 8.1 (the library), Rule 8.2 (`noop`).
- `[MVP stretch]`: Rule 8.3 for the `us` module only (host-layout
  constants), Rule 8.4 (default deferral capacity), Rules 8.5–8.7
  (`tap_or_hold`, decision functions, `linger`).
- Not in the MVP: the `jis` module of Rule 8.3, Rule 8.8 (flow tap needs
  a resident behavior) and Rule 8.9 (overrides need output mappings),
  and every check of expressiveness in the Examples. Without host-layout
  constants, a core program types a character with the host key and,
  where needed, Shift (`LShift + Semicolon` for `:` on a US host).

## Decisions and Claude's calls

Decided with the owner:

- **Principle 1.7 applies to the library.** The language has no notion
  of tap-hold, so the library is where flags would appear; it offers
  policies that are chosen and combined, not switches.
- **Policies: decision functions plus wrappers, and own behaviors
  beyond that.** The decision during a tap-hold key's undecided time is
  a decision function given to `tap_or_hold` (Rules 8.5, 8.6); flow
  tap, which comes before the decision, wraps `tap_or_hold`, and
  `linger`, which comes after a tap, is given as its tap; anything else is a behavior written from scratch.
  Considered: one behavior per combination (copies multiply), only
  nested wrappers (arguments repeated, later events unseen), and
  concurrent child behaviors in the core (no example needs them).
- **Timing is passed explicitly** (Rules 8.6–8.8). No default argument
  values and no program-wide setting: an effective value is always
  visible at the use, and shared through the program's own constants,
  functions, records and grids. A library factory that returns a
  configured behavior would need closures over compile-time values,
  which ch. 6 leaves open; it can be added with them.
- **A combo's result ends when any member is released**; there is no
  second variant that ends when all are released. Combos are a check of
  expressiveness, not a library declaration.
- **Key overrides are judged continuously** (output mappings, as ch. 4
  has them), not fixed at the key's press. The helper `override`
  suppresses the modifiers that triggered it.
- **Tap dance is `linger` composed with `tap_or_hold`** rather than a
  `dance` behavior: a step with a hold is a `linger` as the tap of a
  `tap_or_hold`; a step without one is a bare `linger`. The owner
  approved a `dance` with an optional hold first; writing it out showed
  that the two parts already cover it, so no argument switches between
  deferring and not.
- **`linger` covers quick tap and tap dance**, with what is output at
  once and what on a timeout given as arguments (the name was chosen
  over `again`, `tap_or_retap`, `after_tap` and `wait_until`, the last
  because Jobo's waiting is `await` and the name would suggest a general
  wait on a condition).
- **The library proper** is `noop`, the host-layout constants, the
  default deferral capacity, `tap_or_hold` with its decision functions,
  `linger`, flow tap and `override`. Combos, Caps Word, Repeat Key,
  one-shot keys, leader sequences, auto shift and speculative hold are
  written in the Examples only.
- **Small items:** the behavior that does nothing is `noop`, far from
  `none` (which means transparent, ch. 7); the default deferral capacity
  is 16; a tapped key intent is not kept claimed until the next press
  (Rule 2.15 is unchanged); the library has US and JIS host-layout
  constants; one name per host key, with no short aliases (a program
  defines its own constants); no string macros.
- **Host-layout constants are not core:** the `us` module is MVP
  stretch and the `jis` module is outside the MVP, since a core program
  can write the host key and Shift itself.
- **The limit of three-key combos stays** (Examples): the language is
  not changed so that a timeout can count from the key's press.
- **Revision of ch. 4, Rule 4.16:** with continuous judgment, pressing
  Shift while Backspace was already held gave Shift + Delete, because a
  replacement kept the age of the claim it replaced and the newer Shift
  claim outranked its suppression. The owner chose to fix the rule
  rather than document the hazard or fix overrides at the key's press.
  *Claude's call, after the fresh-reader review:*
  the fix first agreed — a replacement counts as begun when the mapping
  started giving it — still let a second Shift through (Backspace, then
  LShift, then RShift gave Shift + Delete) and made the reports depend
  on history. Rule 4.16 now moves every replacement that differs from
  its claim to the end of the list after each mapping, so it decides
  the modifiers it mentions whatever was pressed when (TVs 8.32, 8.37),
  and the reports stay a function of the claims, their order and shared
  state.

*Claude's calls:*

- Decision functions take the key's own input source and one
  observation (Rule 8.5); only releases of presses the key deferred are
  observed. They may read shared state and nothing else, because guards
  of waits may only read: Rule 4.3 now says when a guard is evaluated
  and that it may only read, with a general row in Rule 6.20, so the
  restriction is not special to the library (Rule 8.1).
- `tap_or_hold` asks the decision function inside guards (Rule 8.6), so an
  `undecided` answer defers the event without ending the wait, and the
  term keeps counting from the press. Without this, each answer would
  restart the timer, since a wait's timeout counts from the reaction
  that reached it (Rule 4.3) and elapsed time is not a value (Rule 5.8).
- `undecided` at the key's own release taps; `undecided` at the end of
  the term holds; `full` holds without asking. An earlier plan let
  `undecided` at the end of the term go on waiting without a timer; it
  was dropped because whether the warning `defer_without_timeout` then
  arises at a use would depend on how far the compiler analyzes the
  decision function.
- The library's decision functions: `by_term`, `hold_on_other_press`,
  `permissive`, `chordal` (with the program's `hand` function) and the
  helper `first_decided`; the type `Hand`.
- `linger` taps `now` at its key's release, and an interruption while
  its key is still down taps `now` and `otherwise` at once (Rule 8.7).
  `now` is an output item or key intent, since `linger` must stay after
  tapping it.
- Flow tap uses a resident `track_typing` that the program starts
  itself; a library cannot start a resident on its own in this revision
  (Rule 8.8). Ch. 2's Rule 2.10 now admits a resident declared as a
  behavior value; ch. 4's Rule 4.3 says that for a resident "any other
  input source" is any input source, and Rule 4.14 applies to behaviors
  the keymap can start.
- The owner's Backspace with `linger` ends the quick-tap window when
  another key is pressed, unlike ch. 4's `bspc_ctrl` (TV 8.38). This
  keeps `linger` one behavior for quick tap and tap dance, where an
  interrupting key must end the window.
- `override` takes a set of side-independent modifier kinds, all
  required, and suppresses both sides of each (Rule 8.9). It builds its
  replacement with the constructor `intent(k, add:, suppress:)`, whose
  full form ch. 2's Rule 2.12 now states.
- Host-layout constants for characters typed without Shift suppress
  both Shifts, so they come out right while Shift is held (Rule 8.3).
  On a JIS keyboard the `]` key is given as usage 0x32, which hosts set
  to the JIS layout read as `]`.
- `noop` finishes at once (Rule 8.2).
- Revision of ch. 6, Rule 6.19: `self` is an expression of type
  `InputSource`; using it in a behavior that a resident activation can
  run is a static error. Revision of ch. 6, Rule 6.20: the new row for
  decision functions.
- Revisions that close what earlier chapters left to this one: ch. 2
  (a tapped key intent is not kept; text is not sent as a sequence),
  ch. 4 (the default deferral capacity; concurrent child behaviors are
  not needed; `tap_or_hold` in ch. 4's examples is a simpler
  illustration of Rule 8.6; the combo of TV 4.9 is ch. 4's own), ch. 5
  (effect variables are not needed by the library), ch. 6 (no short
  aliases), ch. 7 (`noop`, and a one-shot layer as an example).

## Open questions left

- A timeout that counts from the key's own press rather than from the
  reaction that reached the wait (for example `after(30ms, from:
  press)`), which would make combos of three or more keys exact and let
  `tap_or_hold` be written as a loop instead of with guards.
- Whether a behavior should be able to read the modifiers currently
  reported, which a key override fixed at the key's press would need.
- How a library starts a resident behavior of its own (with a module
  parameter, say), so that flow tap needs no declaration in the program
  (ch. 9).
- Library factories that return configured behaviors, once closures over
  compile-time values exist (ch. 6).
- Host-layout constants for layouts other than US and JIS.
