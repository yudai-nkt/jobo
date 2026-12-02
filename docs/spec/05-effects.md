# 5. Effects

> Status: draft. Syntax in this chapter is illustrative until ch. 10 is
> approved.

## Overview

Ch. 4 said what behaviors do: wait, claim, read and write shared state.
This chapter says how a program shows *which* of these a function or a
behavior may do (Principle 1.10), and adds the few things ch. 4 left
out: state writes that undo themselves, entering the bootloader, and
tests written in the language.

The whole design fits in a few sentences:

- **Six kinds of effect.** `await` (waiting, ch. 4), `claim` (making and
  ending claims), `reads` and `writes` (shared state), `host` (reading
  host state) and `system` (entering the bootloader, resetting). The
  list is fixed by this specification; programs cannot add kinds.
- **Types show kinds, not variables.** A function's type says that it
  reads shared state, not which variables; the compiler works out which
  variables, where an analysis needs them.
- **Behaviors taken as arguments are named.** `tap_or_hold` performs
  `await` plus whatever its `tap` and `hold` arguments perform; its type
  says so by naming them. Since every behavior argument is known at
  compile time, each use has a concrete list of kinds.
- **Effects are checked everywhere.** Code may only do what its type
  allows, so a pure function cannot call one that reads state. The
  keymap, indicator bindings and output mappings perform no effects at
  all.
- **Annotations only.** There are no effect handlers: an effect means
  what ch. 4 says it means, everywhere.

Three additions complete the picture:

- **Scoped writes.** `scoped layer := nav` sets a state variable for as
  long as the behavior that wrote it lives, the way a claim holds an
  output item. A momentary layer cannot get stuck, and two keys holding
  layers do not undo each other.
- **No clock values.** A program never reads the time. It compares
  durations by racing events against timeouts, as ch. 4's `after(d)`
  does.
- **Bootloader, reset and tests.** `bootloader()` and `reset()` end the
  run. A `test` block feeds timed input events to the program and
  compares its output events, in the shape of this specification's test
  vectors.

## Concepts

Terms from earlier chapters (behavior, activation, claim, shared state,
host state, wait, `become`, `tap`, run, output event, …) are used as
defined there.

- **Effect** — a primitive operation that changes or observes something
  outside the code's own local data (ch. 2). This chapter fixes the
  catalog.
- **Effect kind** — one of `await`, `claim`, `reads`, `writes`, `host`,
  `system` (Rule 5.1).
- **Effect list** — the part of a function's or behavior's type that
  says which effects it may perform: effect kinds, and, for a behavior,
  the names of its behavior parameters (Rule 5.3).
- **Pure** — performing no effect: having an empty effect list.
- **Behavior parameter** — a parameter of a behavior whose type contains
  `Behavior`: `Behavior` itself, or a record or enumeration with a
  behavior in it.
- **Performed effects** — the effects a piece of code may perform on
  some path through it, worked out from the code (Rule 5.2).
- **Base value** — the value of a state variable given by its initial
  value and the plain writes made to it.
- **Plain write** — `x := v`: it changes the base value of *x*.
- **Scoped write** — `scoped x := v`: it layers a value over the base
  value for as long as the behavior that made it lives (Rule 5.7).
- **Test block** — a declaration that runs the program on given input
  events and compares its output events with expected ones, or checks
  pure assertions (Rule 5.12).

## Rules

### Rule 5.1: Effect kinds `[MVP core]`

Every effect is of exactly one of these kinds:

| kind     | the effect                                                                  | defined in |
|----------|-----------------------------------------------------------------------------|------------|
| `await`  | waiting for events or a timeout, including deferring and taking events      | Rules 4.3–4.6 |
| `claim`  | beginning or ending a claim, including tapping an output item or key intent | Rules 2.13, 2.15 |
| `reads`  | reading a shared state variable, or its base value                          | Rules 2.6, 5.7 |
| `writes` | writing a shared state variable, plainly or scoped                          | Rules 2.6, 5.7 |
| `host`   | reading host state                                                          | Rule 3.24  |
| `system` | entering the bootloader or resetting the keyboard                           | Rules 5.9, 5.10 |

No other operation is an effect. An effect list naming anything else
that is not a behavior parameter is a static error.

*Reading:* these six words are everything a type can say about what code
does to the world outside it.

*Consequences:* local variables, arithmetic, building values (including
behavior values) and calling pure functions are not effects. `become`
and tapping a behavior are not effects of their own: they perform the
effects of the behavior they start (Rule 5.2). Adding a kind in a later
revision does not change the meaning of any existing program; if
`system` is ever split into finer kinds, `system` stays as the name of
all of them (TV 5.1).

### Rule 5.2: Effects of code `[MVP core]`

The performed effects of a piece of code are the union, over every path
through it, of the following:

| code                                                              | performs |
|-------------------------------------------------------------------|----------|
| `await` (any wait, deferring or not; `take`)                      | `await` |
| beginning or ending a claim; `tap` *x* for an output item or key intent *x* | `claim` |
| reading a shared state variable or its base value                 | `reads` |
| a plain or scoped write of a shared state variable                | `writes` |
| reading host state                                                | `host` |
| `bootloader(…)`, `reset()`                                        | `system` |
| a call of a function *f*                                          | the effect list of *f* |
| `become` *e*, or `tap` *e* for a behavior *e*                     | the effects of the behavior value *e* |

The **effects of a behavior value** given by an expression *e* are:

- for a behavior *B* applied to arguments, *B*'s effect list with each
  behavior parameter replaced by the effects of its argument (for a
  record or enumeration, the union over the behaviors in it);
- for an output item or key intent used as a behavior (Rule 2.7),
  `await, claim`; for `bootloader(…)` or `reset()` used as a behavior
  (Rule 5.9), `system`;
- inside a behavior, for one of its behavior parameters *p*, or a
  behavior taken from *p*, the name *p*;
- for a call of a function that returns a behavior, the effects of the
  expressions it returns, with its parameters replaced by the arguments;
- for a conditional or `match`, the union over its branches; for a
  local variable, the union over the values assigned to it.

Since no function calls itself (Rule 5.5), this always ends. Shared
state never holds behavior values (Rule 6.18), so these cases cover
every behavior value. A call through a parameter of function type *p*
performs *p* (Rule 6.13).

Building a behavior value, passing it as an argument or storing it in
local data performs nothing: a behavior's effects happen when it runs.

*Reading:* to find what code may do, collect what each operation does;
for a call, look at the callee's type; for `become e`, look at what *e*
can be. The type `Behavior` itself carries no effects, because the
compiler can always see which behaviors a value can be.

*Consequences:* `tap_or_hold(tap: A, hold: momentary(nav))` has the
effects `await`, from its own wait, `claim`, from `A`, and `writes`,
from `momentary(nav)` (TV 5.4). A keymap that returns this value
performs nothing (TV 5.13). A helper such as `hrm(A, LCtrl)` that builds
a tap-hold has the effects of the tap-hold it builds (TV 5.14).

### Rule 5.3: Effect lists `[MVP core]`

Every function and every behavior has an effect list: a set of effect
kinds and, for a behavior, names of its behavior parameters. A name *p*
in the list stands for the effects of the argument passed for *p*.
A parameter of function type is named in the same way (Rule 6.13).
Whether a given list must be written or may be inferred is decided in
ch. 6 (Rule 6.14).

Illustrative notation, used in this chapter:

```
fn is_letter(x: HostKey) -> bool                   // pure
fn current(x: HostKey) -> KeyIntent ! reads
behavior momentary(l: Layer) ! await, writes
behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) ! await, t, h
behavior dance(once a: Behavior, again n: Behavior, window w: Duration) ! await, a, n
```

A parameter of a function type whose result contains a behavior is not
allowed in this revision: the effects of the behaviors it returns could
not be named.

*Reading:* `! await, t, h` reads "waits, and does whatever `t` and `h`
do". No type variables are involved: at every use, `t` and `h` are
known.

*Consequences:* a library's type says what it does without listing its
internal state, so a library can change which variables it uses without
changing its type. Standard-library policies (ch. 8) that take behaviors
are typed this way, and the combinations ch. 4 relies on (a tap-hold
inside a combo, nested tap-holds, a tap dance whose steps are nested
one inside the next) need nothing more (TVs 5.4, 5.19). Full effect polymorphism (effect
variables) is not needed for these; it can be added later without
changing the meaning of programs written now, since a named parameter
is a special case of it (TV 5.18).

### Rule 5.4: Checking effects `[MVP core]`

The performed effects of a function's or behavior's code (Rule 5.2),
with its behavior parameters written by name, must all be in its effect
list; otherwise the program has a static error. In particular:

- a call of a function *f* is an error unless every kind in *f*'s effect
  list is in the caller's list;
- `become` *e* or `tap` *e* is an error unless every kind and parameter
  name in the effects of *e* is in the behavior's list.

*Reading:* code may do only what its type allows; a pure function
cannot call a function that reads state, just as a function that
declares no exceptions cannot call one that throws a checked exception.

*Consequences:* a function's effect list is a promise its callers can
rely on (TVs 5.2, 5.3, 5.5). Effect systems of this kind go back to
J. M. Lucassen and D. K. Gifford, "Polymorphic effect systems," *POPL*
1988. Whether a function value with fewer effects can be passed where
more are allowed (effect subtyping) does not arise: function values are
known at compile time, and their parameters are named (Rule 6.13).

### Rule 5.5: Where effects may occur `[MVP core]`

- `await`, `become`, tapping a behavior, and the `system` effects may
  occur only in the body of a behavior. A function's effect list never
  contains `await` or `system`.
- A function, like a behavior, has every loop bounded at compile time
  and never calls itself, directly or through other functions (as Rule
  4.17 says for behaviors; Rule 6.16 states it for the core language).
- Claims begun and writes made by a function belong to the activation
  that called it; a scoped write belongs to that activation's current
  behavior (Rule 5.7).
- The keymap (Rule 2.8), indicator bindings (Rule 3.25) and output
  mappings (Rule 4.16) perform no effects: they may call only pure
  functions. The shared state and host state they use are their
  arguments, given by the language, as those rules say.
- Test blocks (Rule 5.12) perform no effects except through the program
  they run: their assertions are pure.

*Reading:* only behaviors wait, change behavior or end the run; the
declarations that derive outputs from state are pure; helper functions
may claim, read and write, and always finish quickly.

*Consequences:* code that must wait is a behavior and composes with
`become` (ch. 4), so every place a program can wait is a control state
of some behavior (Rule 4.17). A helper that taps a sequence of keys or
writes state is an ordinary function with `! claim` or `! writes`
(TV 5.20). The check that `bootloader()` and `reset()` come last
(Rule 5.9) is made within one behavior, never through calls (TV 5.10).
The keymap can never change state by being applied (TVs 5.6–5.8).

### Rule 5.6: Unused effects

An effect kind or behavior parameter in a written effect list that the
code never performs on any path (Rule 5.2, with behavior parameters
written by name) is reported as a **warning**.

*Reading:* an effect list that promises more than the code does is not
wrong, but it may be stale.

*Consequences:* a function whose code stopped reading state keeps
compiling, with a warning that its `reads` can be dropped (TVs 5.11,
5.12). An effect list wider than the code still restricts where the
function can be called. How a warning is silenced is decided in ch. 6
(Rule 6.25).

### Rule 5.7: Scoped writes `[MVP stretch]`

A **scoped write** `scoped x := v` gives the shared state variable *x*
the value *v* for as long as the behavior that executed it lives in its
activation: it ends when the activation finishes (Rule 4.12) or when
that behavior is replaced by `become`, including by tapping a behavior
(Rules 4.10, 4.11). A behavior has at most one scoped write per
variable: a new scoped write of *x* by the same behavior ends its
earlier one and takes its own place as the latest.

All plain and scoped writes of a run form one sequence, in the order
they are executed. The value of *x* at any moment is the value of the
live scoped write of *x* that is latest in that sequence, or, if none is
live, the **base value** of *x*: its initial value, changed by each
plain write of *x*. A plain write changes only the base value: while a
scoped write of *x* is live, it does not change what *x* reads.
`base_value(x)` reads the base value of *x* (an effect of kind `reads`).
For a variable of a set type, scoped adds (Rule 7.8) add their elements
to the value of *x*, not to its base value; they live and end as scoped
writes do.

When a behavior ends, its claims end first (Rules 4.10, 4.12), then its
scoped writes, all at once, and only then are deferred events let
through (Rule 4.7) or given to the behavior that replaces it (Rules
4.10, 4.11). Every plain write, every scoped write and every end of
scoped writes counts as a write of the variable for Rule 4.16
(recomputing reports) and for every other rule that refers to writes;
a recomputation that changes nothing outputs nothing (Rule 2.15).

*Reading:* a scoped write is to state what a claim is to output: it
holds while its owner lives, the newest one wins, and it ends by itself.

*Consequences:*

- A momentary layer is one scoped write and a wait for the release, and
  it cannot leave the layer stuck, whatever the behavior becomes (TVs
  5.22, 5.24). Two keys holding different layers, or the same layer,
  release only their own (TVs 5.22, 5.23).
- A toggle written while a momentary layer is held takes effect when
  that layer is released (TV 5.25); a toggle that reads `base_value`
  can lock the layer being held (TV 5.26).
- A key pressed during a deferring behavior that held a layer is looked
  up after the layer is released (TV 5.27).
- A behavior that becomes one making its own scoped write (a layer-tap
  becoming `momentary(l)`) makes a new, latest write, ahead of layers
  pressed in between (TV 5.29).
- A resident activation's scoped write lasts until the resident
  finishes, which is usually the whole run.
- The number of live scoped writes is at most one per variable per
  activation, so it is bounded at compile time (Principle 1.11).
- Layers in ch. 7 are a set, held by scoped adds (Rule 7.8) and ordered
  by their position in a layer chain (Rule 7.7), not by recency.

### Rule 5.8: Time is observed only by waiting `[MVP core]`

No expression yields a timestamp, the current time or an elapsed
duration (see also Rule 2.2). The only way a program observes time is a
wait with a timeout (`after(d)`, Rule 4.3). Durations are values (Rule
2.3) that a program can pass and compare, but never obtain from the
clock.

*Reading:* "was the key held for less than 200 ms?" is asked by waiting
for the release and a 200 ms timeout, and seeing which comes first.

*Consequences:* every comparison of an elapsed time with a duration is a
race (TV 5.31): the runtime compares timestamps, and ch. 4 fixes how
(Rules 4.4, 4.9), including that "within *d*" is inclusive. Nested races
divide a duration into ranges. Comparing two elapsed times with each
other, or computing with them (an average tap time, a typing speed), is
not expressible (TV 5.21); a later revision may add it without changing
existing programs. Keeping clocks out of values is what makes timed
automata analyzable, where clocks are compared only with constants
(R. Alur and D. L. Dill, "A theory of timed automata," *Theoretical
Computer Science* 126(2), 1994), and synchronous languages for embedded
systems treat time the same way, as events to wait for (G. Berry and
G. Gonthier, "The Esterel synchronous programming language,"
*Science of Computer Programming* 19(2), 1992; F. Sant'Anna et al.,
"Safe system-level concurrency on resource-constrained nodes," *SenSys*
2013).

### Rule 5.9: Entering the bootloader and resetting `[MVP core]`

`bootloader(…)` and `reset()` are effects of kind `system`. Each must be
the last thing on its path in a behavior's code, like `become` (Rule
4.17); this is checked statically. Where a behavior is expected,
`bootloader(…)` or `reset()` may be written instead; as for output items
(Rule 2.7), it is shorthand for the behavior that performs it when
activated.

On a keyboard that is not split, when either is executed:

1. The current step stops at once: no further reaction, delivery, replay
   or claim-change event happens in it. Output events already output
   stay output (ch. 2); the indicator changes of this timestamp are not
   output. At the start of a run, the activation of the resident
   behaviors counts as the step, at timestamp 0.
2. The keyboard outputs one output event, `bootloader` or `reset`, with
   the step time. It takes effect once every earlier output event has
   been delivered (Rule 3.20).
3. The run ends. After `bootloader`, the keyboard waits for new
   firmware. After `reset`, a new run starts: shared state holds its
   initial values (Rule 2.6) and Rule 3.16 applies to keys that are
   still held.

On a split keyboard, Rule 5.10 says which half each applies to.

*Reading:* "enter the bootloader" and "reset" are the last thing the
program does: what it already sent reaches the host, nothing more does.

*Consequences:* a key bound to `bootloader()` replaces reaching for the
board's reset button (TV 5.32). The host sees the keyboard go away, and
its operating system releases every key it saw pressed. A reset
restores every state variable to its initial value (TV 5.33).

### Rule 5.10: Entering the bootloader on one half

On a split keyboard (Rule 3.10), `bootloader` takes the name of a half,
as declared in the hardware layer: `bootloader(right)`. Without a half
name it is an error on a split keyboard, and with one it is an error on
a keyboard that is not split. `reset()` resets every half; Rule 5.9
applies to it unchanged.

When `bootloader(h)` is executed, the keyboard outputs the output event
`bootloader(h)` with the step time.

- If *h* is the host half, steps 1–3 of Rule 5.9 apply.
- Otherwise the host half tells *h* over the link, and the activation's
  code ends there, so the activation finishes (Rule 4.12); the run goes
  on. *h* enters its bootloader, and the host half, receiving nothing
  from *h*, finds the link lost as Rule 3.19 says. If the link is
  already lost, the call does nothing and outputs nothing.

*Reading:* a key can put the other half into its bootloader, so it can
be flashed without reaching for its reset button.

*Consequences:* which half enters the bootloader is written in the
program, never inferred from which half's key was pressed, so a
behavior means the same on every key (TV 5.34). Since the call is last
on its path in either case, nothing in the program depends on which
half is the host half, even when it is detected at power-on (Rule 3.10).

### Rule 5.11: Entering the bootloader at power-on

The hardware layer may declare a **boot key**: a physical key such that,
if its switch is closed when the keyboard is powered, the keyboard
enters its bootloader instead of starting a run. On a split keyboard,
each half may declare its own boot key, which applies to that half. This
is not an effect: no behavior performs it, and it happens before any
run.

*Reading:* "hold this key while plugging in to flash" is a hardware
declaration.

*Consequences:* a keyboard can be flashed even when the program on it is
broken (TV 5.35). The exact form of the declaration belongs to the
hardware layer's syntax (ch. 10).

### Rule 5.12: Test blocks

A program may contain test blocks. A test block has a name and either
assertions or a scenario.

- An **assertion** `assert e` checks that the pure expression *e* of type
  `bool` is true when the test runs. A false assertion makes the test
  fail; it is not a compile error.
- A **scenario** gives, optionally, a keymap that replaces the program's
  for this test (and, like any keymap, must cover every input source,
  Rule 2.8); then a sequence of input events of Rule 2.4 (presses and
  releases of input sources, including encoder steps, and host events),
  each with a timestamp in semantic time; and the expected output events
  (report changes, indicator changes, `bootloader`, `bootloader(h)`,
  `reset`), each with a timestamp.

A scenario runs the program from the start of a run (Rule 4.18), with
the program's hardware declarations, shared state and resident
behaviors, and with the given events as the whole input from the layer
boundary (ch. 3). Time is simulated, so timers expire at their deadlines
as ch. 4 says. The run goes up to the latest timestamp written in the
scenario, including every input event and timer at that timestamp; a
scenario with no timestamps runs to the end of timestamp 0. If the run
ends earlier (Rule 5.9), the input events after that point are not
processed. The scenario passes if the output events of the run, with
their timestamps and in order, are exactly the expected ones.

A scenario is a static error if its input events are not in timestamp
order, if events with the same timestamp are written in an order that
Rule 3.14 does not give them, or if they violate Rule 2.4 (for one input
source, presses and releases alternate, starting with a press).

Test blocks are not part of the program that runs on the keyboard. They
cannot read shared state or claims: they compare only what can be
observed from outside (Principle 1.8).

*Reading:* a test is a test vector of this specification, written in
Jobo: keys pressed at given times, outputs expected at given times.

*Consequences:* a test needs no physical keyboard and no effect handler:
the layer-boundary contract (ch. 3) is the point where the test runner
supplies input and records output (TVs 5.36–5.39). Most dynamic test
vectors of ch. 4 and of this chapter can be written as test blocks, so
much of a conformance suite for implementations can be written in Jobo
itself; those about resets, link loss and power-on need a runner that
simulates hardware, which is not part of this rule.

## Examples

All syntax is illustrative. `state` declares shared state (ch. 2), `:=`
writes it, `scoped` is Rule 5.7, `! …` is an effect list (Rule 5.3).
In `tap t: Behavior`, as in ch. 4, `tap` is the label of the argument
(`tap_or_hold(tap: A, …)`), unrelated to the keyword `tap` in a body.

**A tap-hold, typed.** Its own code waits; the rest is its arguments.

```
behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) ! await, t, h {
  match await deferring {
    release(self)    => tap t
    after(d) | full  => become h
  }
}
```

**A helper that builds behaviors.** A function may return a behavior;
building it performs nothing.

```
fn hrm(k: HostKey, m: Modifier) -> Behavior = tap_or_hold(tap: k, hold: m, term: 200ms)
```

**Layers by scoped writes.** `momentary` holds a layer while its key is
down; `toggle` switches the base value; `lock` reads the base value, so
pressed while the same layer is held, it keeps it.

```
type Layer = base | nav | sym
state layer: Layer = base

behavior momentary(l: Layer) ! await, writes {
  scoped layer := l
  match await { release(self) => () }
}                                   // the scoped write ends here

behavior toggle(l: Layer) ! reads, writes {
  layer := if layer == l then base else l
}

behavior lock(l: Layer) ! reads, writes {
  layer := if base_value(layer) == l then base else l
}
```

**A layer-tap that cannot leave its layer behind.** It holds the layer
at once, so keys pressed during its term are looked up in it, and taps
when released quickly; tapping ends the scoped write.

```
behavior layer_tap(l: Layer, tap t: Behavior, term d: Duration) ! await, writes, t {
  scoped layer := l
  match await {
    release(self) => tap t        // ends the scoped write, then taps t
    after(d)      => match await { release(self) => () }
  }
}
```

**Three ranges by racing.** No clock value is read.

```
behavior hold_levels(short a: Behavior, medium b: Behavior, long c: Behavior) ! await, a, b, c {
  match await {
    release(self) => tap a                       // held ≤ 200 ms
    after(200ms)  => match await {
      release(self) => tap b                     // 200 ms < held ≤ 500 ms
      after(300ms)  => become c                  // held > 500 ms
    }
  }
}
```

**A helper function with effects.** It cannot wait, but it may claim.

```
fn type_word(k1: HostKey, k2: HostKey, k3: HostKey) ! claim {
  tap k1
  tap k2
  tap k3
}
```

**A bootloader key and tests.**

```
keymap {
  K0 => bootloader()
  K1 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)
}

test "tap quickly" {
  0ms    press K1
  120ms  release K1   expect kb{A}, kb{}
}

test "letters" {
  assert is_letter(A)
  assert not is_letter(Space)
}
```

## Negative examples

Each is rejected statically; the test vectors give the verdicts.

- An effect list with a kind that does not exist (TV 5.1).
- A pure function that calls a function that reads state (TV 5.2).
- A behavior that writes state without `writes` in its effect list
  (TV 5.3).
- A behavior that becomes a behavior parameter not named in its effect
  list (TV 5.5).
- A keymap, output mapping or indicator binding that calls a function
  with effects (TVs 5.6–5.8).
- A function that waits or enters the bootloader (TVs 5.9, 5.10).
- Code after `bootloader()` or `reset()` (TV 5.15).
- `bootloader` with a missing or unexpected half name (TVs 5.16, 5.17).
- A parameter of a function type that returns a behavior (TV 5.18).
- Reading the clock (TV 5.21).
- A test scenario whose events do not alternate press and release, or
  break the same-timestamp order (TVs 5.40, 5.41), or an assertion with
  effects (TV 5.42).

## Test vectors

Notation as in ch. 4: `kb{…}` is a keyboard report change, `—` means no
output, outputs in one cell joined by "then" are output in that order,
times are in milliseconds. `bootloader`, `bootloader(h)` and `reset` are
the output events of Rules 5.9 and 5.10. Unless a setup says otherwise,
every key not mentioned is bound to a plain output item, the behaviors
and declarations of the Examples are used, and the keymap entry for `K2`
is

```
K2 => match layer { base => A, nav => B, sym => C }
```

so that the key a press of `K2` outputs shows the layer at that press. A
keymap shown in a static vector lists only the entries that matter; the
others are as just said.

Test-block vectors (TVs 5.36–5.39) give a test block and whether the
test passes; they are a third kind besides static and dynamic.

### TV 5.1 — An effect kind that does not exist *(static)* `[MVP core]`

```
fn log(x: HostKey) ! prints { … }
```

Expected: **error** — `prints` is not an effect kind, and a function has
no behavior parameters. Follows from: Rules 5.1, 5.3.

### TV 5.2 — A pure function calls one that reads state *(static)* `[MVP core]`

```
state caps: bool = false
fn shifted() -> bool ! reads = caps
fn pick(x: HostKey) -> KeyIntent = if shifted() then LShift + x else x
```

Expected: **error** — `pick` is pure, but calls `shifted`, whose effect
list contains `reads`. Follows from: Rules 5.2, 5.4.

### TV 5.3 — A behavior writes state without saying so *(static)* `[MVP stretch]`

```
behavior latch() ! await { layer := nav; match await { release(self) => () } }
```

Expected: **error** — the body performs `writes`, which is not in the
effect list. Follows from: Rules 5.2, 5.4.

### TV 5.4 — Effects of a behavior value with behavior arguments *(static)* `[MVP core]`

```
tap_or_hold(tap: A, hold: LCtrl, term: 200ms)
tap_or_hold(tap: Space, hold: momentary(nav), term: 200ms)
tap_or_hold(tap: A, hold: tap_or_hold(tap: B, hold: momentary(sym), term: 500ms), term: 200ms)
```

Expected: **accepted**; their effects are, in order, `await, claim`;
`await, claim, writes`; `await, claim, writes`. `tap_or_hold`'s own
list is `await, t, h`; `A`, `LCtrl`, `Space` and `B` have
`await, claim`; `momentary(…)` has `await, writes`. Follows from:
Rules 5.2, 5.3, 2.7.

### TV 5.5 — Becoming a parameter not named in the list *(static)* `[MVP stretch]`

```
behavior either(first f: Behavior, second g: Behavior) ! await, f {
  match await {
    release(self) => tap f
    after(200ms)  => become g
  }
}
```

Expected: **error** — `become g` performs `g`'s effects, and `g` is not
in the effect list. Follows from: Rules 5.2, 5.4.

### TV 5.6 — A keymap calls a function that reads state *(static)* `[MVP core]`

```
state caps: bool = false
fn letter() -> KeyIntent ! reads = if caps then LShift + A else A
keymap { K0 => letter() }
```

Expected: **error** — the keymap performs no effects and may call only
pure functions; state reaches it as arguments (Rule 2.8). Follows from:
Rule 5.5.

### TV 5.7 — An output mapping calls a function that claims *(static)*

```
fn bump(x: Output) -> Output ! claim = { tap Escape; x }
mapping fix(c, mods) = some(bump(c))
```

Expected: **error** — an output mapping performs no effects. Follows
from: Rules 5.5, 4.16.

### TV 5.8 — An indicator binding calls a function that reads state *(static)* `[MVP core]`

```
state lower: bool = false
fn lower_on() -> bool ! reads = lower
bind StatusInd = lower_on()
```

Expected: **error** — a binding performs no effects; it may use `lower`
directly, as an argument given by the language (Rule 3.25). Follows
from: Rule 5.5.

### TV 5.9 — A function that waits *(static)* `[MVP core]`

```
fn wait_k0() ! await { match await { press(K0) => () } }
```

Expected: **error** — `await` may occur only in a behavior. Follows
from: Rule 5.5.

### TV 5.10 — A function that enters the bootloader *(static)* `[MVP core]`

```
fn boot() ! system { bootloader() }
behavior b() ! await, claim { match await { release(self) => { boot(); tap A } } }
```

Expected: **error** — `system` effects may occur only in a behavior's
body, where Rule 5.9 can check that nothing follows them. Follows from:
Rules 5.5, 5.9.

### TV 5.11 — A declared kind the code never performs *(static)*

```
fn pick(x: bool) -> HostKey ! reads = if x then A else B
```

Expected: **warning** — `reads` is never performed. Follows from:
Rule 5.6.

### TV 5.12 — A named parameter the code never uses *(static)*

```
behavior just_tap(tap t: Behavior, hold h: Behavior) ! await, t, h {
  match await { release(self) => tap t }
}
```

Expected: **warning** — `h` is never performed. Follows from: Rule 5.6.

### TV 5.13 — Building a behavior value performs nothing *(static)* `[MVP core]`

```
keymap { K0 => tap_or_hold(tap: Space, hold: momentary(nav), term: 200ms) }
```

Expected: **accepted** — the keymap returns a behavior value whose
effects include `writes`, but returning it performs nothing. Follows
from: Rules 5.2, 5.5.

### TV 5.14 — A function that returns a behavior *(static)* `[MVP core]`

```
behavior combo_or_hrm() ! await, claim {
  match await {
    release(self) => tap A
    after(30ms)   => become hrm(A, LCtrl)
  }
}
keymap { K0 => hrm(S, LAlt) }
```

Expected: **accepted** — `hrm(A, LCtrl)` returns
`tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`, whose effects are
`await, claim`; `hrm` itself is pure. Follows from: Rules 5.2, 5.4.

### TV 5.15 — Code after `bootloader()` *(static)* `[MVP core]`

```
behavior boot_then_tap() ! claim, system { bootloader(); tap A }
```

Expected: **error** — `bootloader()` must be the last thing on its path.
Follows from: Rule 5.9.

### TV 5.16 — `bootloader()` without a half on a split keyboard *(static)*

Setup: a split keyboard with halves `left` and `right`.

```
keymap { RA => bootloader() }
```

Expected: **error** — a split keyboard needs the half to name. Follows
from: Rule 5.10.

### TV 5.17 — `bootloader(right)` on a keyboard that is not split *(static)*

```
keymap { K0 => bootloader(right) }
```

Expected: **error** — the keyboard has no halves. Follows from:
Rule 5.10.

### TV 5.18 — A parameter that returns a behavior *(static)*

```
behavior make_then(make m: (HostKey) -> Behavior) ! await { become m(A) }
```

Expected: **error** — a parameter of a function type whose result
contains a behavior is not allowed in this revision. Follows from:
Rule 5.3.

### TV 5.19 — A record of behaviors as one parameter *(static)*

```
type Steps = { first: Behavior, second: Behavior, third: Behavior }
behavior dance3(steps s: Steps) ! await, s { … }
keymap { K0 => dance3(steps: Steps { first: A, second: momentary(nav), third: bootloader() }) }
```

Expected: **accepted**; `dance3(…)` has the effects
`await, claim, writes, system`. Follows from: Rules 5.2, 5.3, 5.9.

### TV 5.20 — A helper function that claims *(static)* `[MVP core]`

```
behavior abc() ! await, claim {
  match await { release(self) => type_word(A, B, C) }
}
```

Expected: **accepted** — `type_word` has `claim`, which `abc`'s list
contains; the claims belong to `abc`'s activation. Follows from:
Rules 5.4, 5.5.

### TV 5.21 — Reading the clock *(static)* `[MVP core]`

```
behavior timed() ! await, claim {
  match await { release(self) => if elapsed() < 200ms then tap A else tap B }
}
```

Expected: **error** — no expression yields an elapsed duration; the
behavior is written as a race against `after(200ms)` instead. Follows
from: Rules 5.8, 2.2 (compare TV 2.28).

### TV 5.22 — Two momentary layers overlap *(dynamic)* `[MVP stretch]`

Setup: `K0 => momentary(nav)`, `K1 => momentary(sym)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K1   | —               |
| 20     | release K0 | —               |
| 30     | press K2   | kb{C}           |
| 40     | release K2 | kb{}            |
| 50     | release K1 | —               |
| 60     | press K2   | kb{A}           |
| 70     | release K2 | kb{}            |

At 20, K0's scoped write ends, but K1's, the latest, is still live, so
`layer` stays `sym`. At 50 no scoped write is live, and `layer` is its
base value, `base`. Follows from: Rule 5.7.

### TV 5.23 — Two keys hold the same layer *(dynamic)* `[MVP stretch]`

Setup: `K0 => momentary(nav)`, `K3 => momentary(nav)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K3   | —               |
| 20     | release K0 | —               |
| 30     | press K2   | kb{B}           |
| 40     | release K2 | kb{}            |
| 50     | release K3 | —               |
| 60     | press K2   | kb{A}           |
| 70     | release K2 | kb{}            |

Each key's scoped write is its own; releasing K0 ends only K0's.
Follows from: Rule 5.7.

### TV 5.24 — Tapping ends a scoped write *(dynamic)* `[MVP stretch]`

Setup: `K0 => layer_tap(nav, tap: Space, term: 200ms)`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | —                   |
| 50     | press K2   | kb{B}               |
| 60     | release K2 | kb{}                |
| 100    | release K0 | kb{Space} then kb{} |
| 150    | press K2   | kb{A}               |
| 160    | release K2 | kb{}                |

At 50, `layer` is `nav`. At 100, `tap Space` replaces `layer_tap`'s
behavior (Rule 4.11), which ends its scoped write before `Space` is
tapped, so the layer is back to `base`. Follows from: Rules 5.7, 4.11.

### TV 5.25 — A toggle under a momentary layer *(dynamic)* `[MVP stretch]`

Setup: `K0 => momentary(nav)`, `K1 => toggle(sym)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K1   | —               |
| 20     | release K1 | —               |
| 30     | press K2   | kb{B}           |
| 40     | release K2 | kb{}            |
| 50     | release K0 | —               |
| 60     | press K2   | kb{C}           |
| 70     | release K2 | kb{}            |

At 10, `toggle` reads `nav`, which is not `sym`, and its plain write
sets the base value to `sym`; K0's scoped write is live, so `layer`
still reads `nav`. At 50 it ends and `layer` reads its base value,
`sym`. Follows from: Rule 5.7.

### TV 5.26 — Locking the layer being held *(dynamic)* `[MVP stretch]`

Setup: `K0 => momentary(nav)`, `K1 => lock(nav)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K1   | —               |
| 20     | release K1 | —               |
| 30     | release K0 | —               |
| 40     | press K2   | kb{B}           |
| 50     | release K2 | kb{}            |

At 10, `lock` reads the base value, `base`, not the visible `nav`, and
sets the base value to `nav`, so the layer stays when K0 is released.
(`toggle(nav)` would read `nav` and set the base value to `base`.)
Follows from: Rule 5.7.

### TV 5.27 — Scoped writes end before deferred events go on *(dynamic)* `[MVP stretch]`

Setup:

```
behavior preview(l: Layer, tap t: Behavior) ! await, writes, t {
  scoped layer := l
  match await deferring {
    release(self)       => tap t
    after(200ms) | full => match await { release(self) => () }
  }
}
```

`K0 => preview(nav, tap: Space)`.

| t (ms) | input      | expected output               |
|-------:|------------|-------------------------------|
| 0      | press K0   | —                             |
| 50     | press K2   | —                             |
| 100    | release K0 | kb{Space} then kb{} then kb{A} |
| 120    | release K2 | kb{}                          |

At 50, `preview` defers K2's press. At 100 it taps `Space`: its scoped
write ends, then `Space` receives its made-up press and release, and
only then does the deferred press of K2 go on and reach the keymap,
where `layer` is `base`. Follows from: Rules 5.7, 4.7, 4.10, 4.11.

### TV 5.28 — A release and a press at the same timestamp *(dynamic)* `[MVP stretch]`

Setup: `K0 => momentary(nav)`.

| t (ms) | input                   | expected output |
|-------:|-------------------------|-----------------|
| 0      | press K0                | —               |
| 100    | release K0, press K2    | kb{A}           |
| 150    | release K2              | kb{}            |

At 100, the release comes first (Rule 3.14), so K0's scoped write ends
before K2's press is looked up. Follows from: Rules 5.7, 3.14.

### TV 5.29 — A behavior writes the same variable again *(dynamic)* `[MVP stretch]`

Setup:

```
behavior two_step() ! await, writes {
  scoped layer := nav
  match await {
    release(self) => ()
    after(100ms)  => { scoped layer := sym; match await { release(self) => () } }
  }
}
```

`K0 => two_step()`, `K1 => momentary(base)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 50     | press K1   | —               |
| 70     | press K2   | kb{A}           |
| 80     | release K2 | kb{}            |
| 150    | press K2   | kb{C}           |
| 160    | release K2 | kb{}            |
| 200    | release K0 | —               |
| 210    | press K2   | kb{A}           |
| 220    | release K2 | kb{}            |

At 50 K1's write of `base` is the latest. At 100 `two_step`'s second
scoped write replaces its first and becomes the latest, so `layer` is
`sym`. At 200 it ends, and K1's write is the only one live. Follows
from: Rule 5.7.

### TV 5.30 — The end of a scoped write recomputes reports *(dynamic)*

Setup:

```
type Os = win | mac
state os: Os = win
behavior mac_mode() ! await, writes {
  scoped os := mac
  match await { release(self) => () }
}
mapping swap(c, mods) = if os == mac and c == kb(LCtrl) then some(LGui) else some(c)
```

`K0 => LCtrl`, `K1 => mac_mode()`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | kb{LCtrl}       |
| 10     | press K1   | kb{LGui}        |
| 20     | release K1 | kb{LCtrl}       |
| 30     | release K0 | kb{}            |

At 10 and at 20 the value of `os` changes, which counts as a write of a
variable the mapping reads, so the reports are recomputed. Follows from:
Rules 5.7, 4.16.

### TV 5.31 — Three ranges by racing *(dynamic)* `[MVP stretch]`

Setup: `K0 => hold_levels(short: A, medium: B, long: C)`.

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 200    | release K0 | kb{A} then kb{}   |
| 1000   | press K0   | —                 |
| 1350   | release K0 | kb{B} then kb{}   |
| 2000   | press K0   | —                 |
| 2500   | release K0 | kb{B} then kb{}   |
| 3000   | press K0   | —                 |
| 3500   | —          | kb{C}             |
| 3600   | release K0 | kb{}              |

A release exactly at a timeout comes before it (Rule 4.4): a hold of
exactly 200 ms is short, and one of exactly 500 ms is medium. At 3500
the second timeout (set at 3200, the first one's deadline) expires, and
`C` claims `C` until its key's release. No clock value is read. Follows
from: Rules 5.8, 4.4, 4.9, 4.10, 4.11.

### TV 5.32 — A bootloader key ends the step *(dynamic)* `[MVP core]`

Setup:

```
behavior tap_then_boot() ! claim, system { tap A; bootloader() }
```

`K0 => tap_then_boot()`, `K1 => B`.

| t (ms) | input      | expected output                          |
|-------:|------------|------------------------------------------|
| 0      | press K1   | kb{B}                                    |
| 10     | press K0   | kb{B, A} then kb{B} then bootloader      |
| 20     | release K1 | —                                        |

The report changes of `tap A` were output before `bootloader()` and
stay output; `bootloader` takes effect once they are delivered. The run
then ends, and nothing is processed after it. Follows from: Rule 5.9.

### TV 5.33 — A reset restores state *(dynamic)* `[MVP core]`

Setup: `K0 => toggle(nav)`, `K1 => reset()`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | release K0 | —               |
| 20     | press K2   | kb{B}           |
| 30     | release K2 | kb{}            |
| 40     | press K1   | reset           |
| 50     | release K1 | —               |
| 60     | press K2   | kb{A}           |
| 70     | release K2 | kb{}            |

After the reset a new run starts, with `layer` at its initial value.
(Times in the new run are shown on the same scale for readability.)
K1 is held at the start of the new run, so its release produces no input
event (Rule 3.16), and nothing reacts to it. Follows from: Rules 5.9,
3.16, 2.6.

### TV 5.34 — The other half enters its bootloader *(dynamic)*

Setup: a split keyboard; the host half is `left`; link timeout 100 ms;
the last message from the right half reaches the left half at 10.
`LA => bootloader(right)` on the left half, `RA => LShift` on the right
half.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press RA   | kb{LShift}            |
| 10     | press LA   | bootloader(right)     |
| 110    | —          | kb{}                  |

The run goes on. The right half enters its bootloader at 10 and sends
nothing more; at 110 the host half finds the link lost and releases RA
(Rule 3.19), which ends its claim. Follows from: Rules 5.10, 3.19.

### TV 5.35 — A boot key at power-on *(dynamic)*

Setup: the hardware layer declares `K0` as the boot key, and `K0`'s
switch is closed when the keyboard is powered.

Expected: the keyboard enters its bootloader; no run starts, and there
is no output event. (This vector has no timeline: it happens before
semantic time begins.) Follows from: Rule 5.11.

### TV 5.36 — A passing scenario *(test block)*

Setup: `K1 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`.

```
test "hold" {
  0ms    press K1
  200ms               expect kb{LCtrl}
  300ms  release K1   expect kb{}
}
```

Expected: the test passes: the output events are exactly `kb{LCtrl}` at
200 and `kb{}` at 300. Follows from: Rule 5.12.

### TV 5.37 — A scenario that misses an output *(test block)*

Setup: as TV 5.36.

```
test "missing release" {
  0ms    press K1
  120ms  release K1   expect kb{A}
}
```

Expected: the test fails: the run outputs `kb{A}` and then `kb{}` at
120, and only the first is expected. Follows from: Rule 5.12.

### TV 5.38 — A scenario with its own keymap and no input *(test block)*

Setup: the hardware declares one key, `K0`.

```
test "nothing happens" {
  keymap { K0 => A }
}
```

Expected: the test passes: with no input and no expected output, the
run, which goes to the end of timestamp 0, outputs nothing. Follows
from: Rules 5.12, 4.4.

### TV 5.39 — Assertions *(test block)*

```
test "letters" {
  assert is_letter(A)
  assert is_letter(Space)
}
```

Expected: the program compiles, and the test fails at its second
assertion. Follows from: Rule 5.12.

### TV 5.40 — A scenario presses a key twice *(static)*

```
test "double press" {
  0ms   press K0
  10ms  press K0
  20ms  release K0
}
```

Expected: **error** — the presses and releases of `K0` do not alternate
(Rule 2.4). Follows from: Rule 5.12.

### TV 5.41 — A scenario breaks the same-timestamp order *(static)*

```
test "press before release" {
  0ms   press K0
  50ms  press K1
  50ms  release K0
}
```

Expected: **error** — at one timestamp, releases come before presses
(Rule 3.14). Follows from: Rule 5.12.

### TV 5.42 — An assertion with an effect *(static)*

```
state caps: bool = false
fn caps_on() -> bool ! reads = caps
test "caps" { assert not caps_on() }
```

Expected: **error** — an assertion must be pure. Follows from:
Rules 5.5, 5.12.

## MVP

Core: effect kinds, effects of code, effect lists, checking, where
effects may occur, observing time only by waiting, and entering the
bootloader or resetting (Rules 5.1–5.5, 5.8, 5.9). Stretch: scoped
writes (Rule 5.7), which come with layers and shared state (Rule 2.6).
Not in the MVP: unused-effect warnings (Rule 5.6), the bootloader of one
half and at power-on (Rules 5.10, 5.11), and test blocks (Rule 5.12),
whose runner is built after the MVP.

## Decisions and Claude's calls

*Decided with the owner:*

- **Annotations only, a fixed catalog.** No effect handlers and no
  user-defined effects. A pure function cannot call a function with
  effects; this needs only checking, not handlers. Handlers can be added
  later without changing existing programs.
- **Types show kinds, not variables.** Variables in types would make
  types long and would leak a library's internal state into its users'
  types. Which variables are read or written is worked out by the
  compiler where an analysis needs it (Rule 4.16, ch. 6), and can be
  shown by tools.
- **Behavior parameters are named in effect lists**, not typed with
  effect variables. Behavior arguments are known at compile time, so no
  generics are needed; effect variables can be added if a later chapter
  needs them (for example, for parameters that are functions returning
  behaviors).
- **Scoped writes**, layered over a base value like claims, newest
  first. A bitmask of layers would solve two different layers
  overlapping, but not two keys holding the same layer nor a layer left
  stuck by `become`. Whether layers are ordered by recency or by a fixed
  priority is ch. 7's; if a fixed priority is chosen, ch. 7 may add a
  scoped form that adds to a set.
- **No clock values**: time is compared by races only.
- **`bootloader` and `reset`** are the `system` effects. Splits name the
  half explicitly. Clearing stored settings and powering off are not in
  this revision; they fit later as `system` effects (and, for settings,
  state that persists across runs).
- **Test blocks in the language**, in the shape of test vectors, not in
  the MVP.
- **An unused effect is a warning.** Performing an effect not in the
  list is the error that corresponds to a wrong return type; listing an
  effect the code does not perform only makes the type wider than
  needed, which libraries may want for stable interfaces. Whether effect
  subtyping applies to function values is left to ch. 6.

*Claude's calls:*

- Kinds: deferring and taking are part of `await`, since they are
  properties of waits (Rule 4.6); tapping an output item is `claim`;
  scoped writes are `writes`.
- The keymap, indicator bindings and output mappings perform no effects
  and call only pure functions, as Rules 2.8, 3.25 and 4.16 already say;
  their state is an argument, not a `reads`.
- Building and passing behavior values performs nothing; effects happen
  when a behavior runs. The type `Behavior` carries no effects: the
  effects of a behavior value are worked out from the expression,
  through functions that return behaviors.
- Scoped writes: a plain write changes only the base value; a scoped
  write ends only when its behavior ends (no explicit end); one scoped
  write per variable per behavior, so their number is bounded; every
  change counts as a write for Rule 4.16.
- The check of Rule 4.15 (reactions to claim-change events begin no
  claim) stays its own check: the `claim` kind covers ending claims
  too, which those reactions may do. An effect list without `claim`
  satisfies it at once.
- On a split keyboard, `reset()` resets every half; the power-on boot
  key is declared per half.
- Ch. 2's open question on elapsed durations, ch. 3's on the
  bootloader, and ch. 4's on the form of effects and on scoped writes
  now point here.
- *After a fresh-reader review:*
  - `bootloader()` and `reset()` keep what the step already output
    (output events are never taken back, ch. 2) and take effect once it
    is delivered; the step stops at once, and the indicator changes of
    that timestamp are not output. An earlier draft discarded the step's
    output, which contradicted ch. 2.
  - Every form of `bootloader` must be last on its path, including
    `bootloader(h)` for a half that is not the host half; the
    activation then finishes. So code never depends on which half is
    the host half.
  - `await`, `become`, tapping a behavior and `system` are only for
    behaviors; functions may claim, read and write, belong to the
    calling activation, and obey Rule 4.17's bounds on loops and
    recursion.
  - Scoped writes end after the behavior's claims and before deferred
    events go on, so a replayed press sees the layer released (TV 5.27).
  - `base_value(x)` reads the base value, so a layer lock can be written
    (TV 5.26); without it, a toggle under a momentary layer of the same
    layer could not lock it.
  - Test scenarios: inputs are all the input events of Rule 2.4; the
    run includes every item at the latest timestamp; same-timestamp
    order must follow Rule 3.14; a scenario keymap must be complete;
    input after the run ends is not processed; a false assertion is a
    failing test, not a compile error. Test-block vectors are a third
    kind of test vector (README updated).

## Open questions left

- Where effect lists must be written and where they are inferred;
  how a warning is silenced; effect subtyping for function values:
  settled in ch. 6 (Rules 6.13, 6.14, 6.25; subtyping does not arise).
- Effect variables, if parameters that are functions returning
  behaviors are needed: ch. 8's library does not need them. (The
  `tap_or_hold` and `dance` of this chapter's examples are
  illustrations; the library's `tap_or_hold` and its tap dances are in
  ch. 8.)
- How layers are ordered, and a scoped form that adds to a set: settled
  in ch. 7 (Rules 7.7, 7.8).
- Clearing stored settings, state that persists across runs, and
  powering off (a later revision, with wireless and power management).
- The syntax of effect lists, test blocks and the boot key (ch. 10).
- A test runner that simulates hardware (resets, link loss, power-on).
- Elapsed durations as values, if a later revision finds a use for
  them.
