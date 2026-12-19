# 6. Effects

## Overview

Ch. 5 said what behaviors do: wait, claim, read and write shared state.
This chapter says how a program shows *which* of these a function or a
behavior may do (Principle 1.10), and adds the few things ch. 5 left
out: state writes that undo themselves, entering the bootloader, and
tests written in the language.

The whole design fits in a few sentences:

- **Six kinds of effect.** `await` (waiting, ch. 5), `claim` (making and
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
  what ch. 5 says it means, everywhere.

Three additions complete the picture:

- **Scoped writes.** `scoped layer := Nav` sets a state variable for as
  long as the behavior that wrote it lives, the way a claim holds an
  output item. A momentary layer cannot get stuck, and two keys holding
  layers do not undo each other.
- **No clock values.** A program never reads the time. It compares
  durations by racing events against timeouts, as ch. 5's `after(d)`
  does.
- **Bootloader, reset and tests.** `bootloader()` and `reset()` end the
  run. A `scenario` block feeds timed input events to the program and
  compares its output events, in the shape of this specification's test
  vectors; a `test` block checks assertions.

## Concepts

Terms from earlier chapters (behavior, activation, claim, shared state,
host state, wait, `become`, `tap`, run, output event, …) are used as
defined there.

- **Effect** — a primitive operation that changes or observes something
  outside the code's own local data (ch. 3). This chapter fixes the
  catalog.
- **Effect kind** — one of `await`, `claim`, `reads`, `writes`, `host`,
  `system` (Rule 6.1).
- **Effect list** — the part of a function's or behavior's declaration
  that says which effects it may perform: effect kinds, and the names of
  its behavior parameters and its parameters of function type (Rule
  6.3).
- **Pure** — performing no effect: having an empty effect list.
- **Behavior parameter** — a parameter of a behavior whose type contains
  `Behavior`: `Behavior` itself, or a record or enumeration with a
  behavior in it.
- **Performed effects** — the effects a piece of code may perform on
  some path through it, worked out from the code (Rule 6.2).
- **Base value** — the value of a state variable given by its initial
  value and the plain writes made to it.
- **Plain write** — `x := v`: it changes the base value of *x*.
- **Scoped write** — `scoped x := v`: it layers a value over the base
  value for as long as the behavior that made it lives (Rule 6.7).
- **Test block** — a declaration that checks pure assertions (Rule
  6.12).
- **Scenario** — a declaration that runs the program on given input
  events and compares its output events with expected ones (Rule 6.13).

## Rules

### Rule 6.1: Effect kinds

Every effect is of exactly one of these kinds:

| kind     | the effect                                                                  | defined in |
|----------|-----------------------------------------------------------------------------|------------|
| `await`  | waiting for events or a timeout, including deferring and taking events      | Rules 5.3–5.6 |
| `claim`  | beginning or ending a claim, including tapping an output item or key intent | Rules 3.13, 3.15 |
| `reads`  | reading a shared state variable, or its base value                          | Rules 3.6, 6.7 |
| `writes` | writing a shared state variable, plainly or scoped                          | Rules 3.6, 6.7 |
| `host`   | reading host state                                                          | Rule 4.24  |
| `system` | entering the bootloader or resetting the keyboard                           | Rules 6.9, 6.10 |

No other operation is an effect. An effect list naming anything other
than an effect kind, a behavior parameter or a parameter of function
type is a static error.

*Reading:* these six words are everything a type can say about what code
does to the world outside it.

*Consequences:* local variables, arithmetic, building values (including
behavior values) and calling pure functions are not effects. `become`,
with or without `tap`, is not an effect of its own: it performs the
effects of the behavior it starts (Rule 6.2). Adding a kind in a later
revision does not change the meaning of any existing program; if
`system` is ever split into finer kinds, `system` stays as the name of
all of them (TV 6.1).

### Rule 6.2: Effects of code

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
- for an output item or key intent used as a behavior (Rule 3.7),
  `await, claim`; for `bootloader(…)` or `reset()` used as a behavior
  (Rule 6.9), `system`;
- inside a behavior, for one of its behavior parameters *p*, or a
  behavior taken from *p*, the name *p*;
- for a call of a function that returns a behavior, the effects of the
  expressions it returns, with its parameters replaced by the arguments;
- for a conditional or `match`, the union over its branches; for a
  local variable, the union over the values assigned to it.

Since no function calls itself (Rule 6.5), this always ends. Shared
state never holds behavior values (Rule 7.18), so these cases cover
every behavior value. A call through a parameter of function type *p*
performs *p* (Rule 7.13).

Building a behavior value, passing it as an argument or storing it in
local data performs nothing: a behavior's effects happen when it runs.

*Reading:* to find what code may do, collect what each operation does;
for a call, look at the callee's type; for `become e`, look at what *e*
can be. The type `Behavior` itself carries no effects, because the
compiler can always see which behaviors a value can be.

*Consequences:* `tap_or_hold(tap: A, hold: momentary(Nav), term: 200ms)` has the
effects `await`, from its own wait, `claim`, from `A`, and `writes`,
from `momentary(Nav)` (TV 6.4). A keymap that returns this value
performs nothing (TV 6.13). A helper such as `hrm(A, LCtrl)` that builds
a tap-hold has the effects of the tap-hold it builds (TV 6.14).

### Rule 6.3: Effect lists

Every function and every behavior has an effect list: a set of effect
kinds and names of its parameters, each a behavior parameter or a
parameter of function type (Rule 7.13). A name *p* in the list stands
for the effects of the argument passed for *p*.
Whether a given list must be written or may be inferred is decided in
ch. 7 (Rule 7.14).

An effect list is written after the parameters, and after the result
type of a function, with `involves` (Rule 11.12); a declaration that
writes none and must write its list is pure:

```
fn is_letter(x: HostKey) -> Bool { … }                           // pure
fn current(x: HostKey) -> KeyIntent involves reads { … }
behavior momentary(l: Layer) involves await, writes { … }
behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h { … }
behavior dance(once a: Behavior, again n: Behavior, window w: Duration) involves await, a, n { … }
```

A parameter of a function type whose result contains a behavior is not
allowed in this revision: the effects of the behaviors it returns could
not be named.

*Reading:* `involves await, t, h` reads "waits, and does whatever `t` and `h`
do". No type variables are involved: at every use, `t` and `h` are
known.

*Consequences:* a library's type says what it does without listing its
internal state, so a library can change which variables it uses without
changing its type. Standard-library policies (ch. 9) that take behaviors
are typed this way, and the combinations ch. 5 relies on (a tap-hold
inside a combo, nested tap-holds, a tap dance whose steps are nested
one inside the next) need nothing more (TVs 6.4, 6.19). Full effect polymorphism (effect
variables) is not needed for these; it can be added later without
changing the meaning of programs written now, since a named parameter
is a special case of it (TV 6.18).

### Rule 6.4: Checking effects

The performed effects of a function's or behavior's code (Rule 6.2),
with its behavior parameters and parameters of function type written by
name, must all be in its effect list; otherwise the program has a static error. In particular:

- a call of a function *f* is an error unless every kind in *f*'s effect
  list is in the caller's list;
- `become` *e* or `tap` *e* is an error unless every kind and parameter
  name in the effects of *e* is in the behavior's list.

*Reading:* code may do only what its type allows; a pure function
cannot call a function that reads state, just as a function that
declares no exceptions cannot call one that throws a checked exception.

*Consequences:* a function's effect list is a promise its callers can
rely on (TVs 6.2, 6.3, 6.5). Effect systems of this kind go back to
J. M. Lucassen and D. K. Gifford, "Polymorphic effect systems," *POPL*
1988. Whether a function value with fewer effects can be passed where
more are allowed (effect subtyping) does not arise: function values are
known at compile time, and their parameters are named (Rule 7.13).

### Rule 6.5: Where effects may occur

- `await`, `become` (with or without `tap`), and the `system` effects
  may occur only in the body of a behavior. A function's effect list never
  contains `await` or `system`.
- A function, like a behavior, has every loop bounded at compile time
  and never calls itself, directly or through other functions (as Rule
  5.17 says for behaviors; Rule 7.16 states it for the core language).
- Claims begun and writes made by a function belong to the activation
  that called it; a scoped write belongs to that activation's current
  behavior (Rule 6.7).
- The keymap (Rule 3.8), indicator bindings (Rule 4.25) and output
  mappings (Rule 5.16) perform no effects: they may call only pure
  functions. The shared state and host state they use are their
  arguments, given by the language, as those rules say.
- Test blocks and scenarios (Rules 6.12, 6.13) perform no effects
  except through the program a scenario runs: assertions are pure.

*Reading:* only behaviors wait, change behavior or end the run; the
declarations that derive outputs from state are pure; helper functions
may claim, read and write, and always finish quickly.

*Consequences:* code that must wait is a behavior and composes with
`become` (ch. 5), so every place a program can wait is a control state
of some behavior (Rule 5.17). A helper that taps a sequence of keys or
writes state is an ordinary function with `involves claim` or
`involves writes` (TV 6.20). The check that nothing follows
`bootloader()` or `reset()` (Rule 6.9) is made within one behavior, never
through calls (TV 6.10).
The keymap can never change state by being applied (TVs 6.6–6.8).

### Rule 6.6: Unused effects

An effect kind, behavior parameter or parameter of function type in a
written effect list that the code never performs on any path (Rule 6.2,
with those parameters written by name) is reported as a **warning**.

*Reading:* an effect list that promises more than the code does is not
wrong, but it may be stale.

*Consequences:* a function whose code stopped reading state keeps
compiling, with a warning that its `reads` can be dropped (TVs 6.11,
6.12). An effect list wider than the code still restricts where the
function can be called. How a warning is silenced is decided in ch. 7
(Rule 7.25).

### Rule 6.7: Scoped writes

A **scoped write** `scoped x := v` gives the shared state variable *x*
the value *v* for as long as the behavior that executed it lives in its
activation: it ends when the activation finishes (Rule 5.12) or when
that behavior is replaced by `become`, including by tapping a behavior
(`become tap`, Rule 5.10). A behavior has at most one scoped write per
variable: a new scoped write of *x* by the same behavior ends its
earlier one and takes its own place as the latest.

All plain and scoped writes of a run form one sequence, in the order
they are executed. The value of *x* at any moment is the value of the
live scoped write of *x* that is latest in that sequence, or, if none is
live, the **base value** of *x*: its initial value, changed by each
plain write of *x*. A plain write changes only the base value: while a
scoped write of *x* is live, it does not change what *x* reads.
`base_value(x)` reads the base value of *x* (an effect of kind `reads`).
For a variable of a set type, scoped adds (Rule 8.8) add their elements
to the value of *x*, not to its base value; they live and end as scoped
writes do.

When a behavior ends, its claims end first (Rules 5.10, 5.12), then its
scoped writes, all at once, and only then are deferred events let
through (Rule 5.7) or given to the behavior that replaces it (Rule
5.10). Every plain write, every scoped write and every end of
scoped writes counts as a write of the variable for Rule 5.16
(recomputing reports) and for every other rule that refers to writes;
a recomputation that changes nothing outputs nothing (Rule 3.15).

*Reading:* a scoped write is to state what a claim is to output: it
holds while its owner lives, the newest one wins, and it ends by itself.

*Consequences:*

- A momentary layer is one scoped write and a wait for the release, and
  it cannot leave the layer stuck, whatever the behavior becomes (TVs
  6.22, 6.24). Two keys holding different layers, or the same layer,
  release only their own (TVs 6.22, 6.23).
- A toggle written while a momentary layer is held takes effect when
  that layer is released (TV 6.25); a toggle that reads `base_value`
  can lock the layer being held (TV 6.26).
- A key pressed during a deferring behavior that held a layer is looked
  up after the layer is released (TV 6.27).
- A behavior that becomes one making its own scoped write (a layer-tap
  becoming `momentary(l)`) makes a new, latest write, ahead of layers
  pressed in between (TV 6.29).
- A resident activation's scoped write lasts until the resident
  finishes, which is usually the whole run.
- The number of live scoped writes is at most one per variable per
  activation, so it is bounded at compile time (Principle 1.11).
- Layers in ch. 8 are a set, held by scoped adds (Rule 8.8) and ordered
  by their position in a layer chain (Rule 8.7), not by recency.

### Rule 6.8: Time is observed only by waiting

No expression yields a timestamp, the current time or an elapsed
duration (see also Rule 3.2). The only way a program observes time is a
wait with a timeout (`after(d)`, Rule 5.3). Durations are values (Rule
3.3) that a program can pass and compare, but never obtain from the
clock.

*Reading:* "was the key held for less than 200 ms?" is asked by waiting
for the release and a 200 ms timeout, and seeing which comes first.

*Consequences:* every comparison of an elapsed time with a duration is a
race (TV 6.31): the runtime compares timestamps, and ch. 5 fixes how
(Rules 5.4, 5.9), including that "within *d*" is inclusive. Nested races
divide a duration into ranges. Comparing two elapsed times with each
other, or computing with them (an average tap time, a typing speed), is
not expressible (TV 6.21); a later revision may add it without changing
existing programs. Keeping clocks out of values is what makes timed
automata analyzable, where clocks are compared only with constants
(R. Alur and D. L. Dill, "A theory of timed automata," *Theoretical
Computer Science* 126(2), 1994), and synchronous languages for embedded
systems treat time the same way, as events to wait for (G. Berry and
G. Gonthier, "The Esterel synchronous programming language,"
*Science of Computer Programming* 19(2), 1992; F. Sant'Anna et al.,
"Safe system-level concurrency on resource-constrained nodes," *SenSys*
2013).

### Rule 6.9: Entering the bootloader and resetting

`bootloader(…)` and `reset()` are effects of kind `system`. Each ends
the behavior's code, like `become` (Rule 5.17): no statement may follow
it in its block; this is checked statically. Neither has a value: in a
behavior's code each is a statement, and at a coercion site whose type
is `Behavior` (Rule 7.7) each stands for the behavior that performs it
when activated, as an output item does (Rule 3.7). Written anywhere
else, it is a type error.

On a keyboard that is not split, when either is executed:

1. The current step stops at once: no further reaction, delivery, replay
   or claim-change event happens in it. Output events already output
   stay output (ch. 3); the indicator changes of this timestamp are not
   output. At the start of a run, the activation of the resident
   behaviors counts as the step, at timestamp 0.
2. The keyboard outputs one output event, `bootloader` or `reset`, with
   the step time. It takes effect once every earlier output event has
   been delivered (Rule 4.20).
3. The run ends. After `bootloader`, the keyboard waits for new
   firmware. After `reset`, a new run starts: shared state holds its
   initial values (Rule 3.6) and Rule 4.16 applies to keys that are
   still held.

On a split keyboard, Rule 6.10 says which half each applies to.

*Reading:* "enter the bootloader" and "reset" are the last thing the
program does: what it already sent reaches the host, nothing more does.

*Consequences:* a key bound to `bootloader()` replaces reaching for the
board's reset button (TV 6.32). The host sees the keyboard go away, and
its operating system releases every key it saw pressed. A reset
restores every state variable to its initial value (TV 6.33). The new
run starts as a run does at power-on: host state is false (Rule 4.24)
and every indicator counts as off (Rule 4.25). On a device, the host
sees the keyboard reconnect and sends its LED state again, which
arrives as host events of the new run.

### Rule 6.10: Entering the bootloader on one half

On a split keyboard (Rule 4.10), `bootloader` takes the name of a half,
as declared in the hardware layer: `bootloader(RightHalf)`. Without a half
name it is an error on a split keyboard, and with one it is an error on
a keyboard that is not split; whether the keyboard is split is known
from the program's keyset, so in a module that is not an entry module
this is an error of the program, checked as Rule 7.4 checks `half`.
`reset()` resets every half; Rule 6.9
applies to it unchanged.

When `bootloader(h)` is executed, the keyboard outputs the output event
`bootloader(h)` with the step time.

- If *h* is the host half, steps 1–3 of Rule 6.9 apply.
- Otherwise the host half tells *h* over the link, and the activation's
  code ends there, so the activation finishes (Rule 5.12); the run goes
  on. *h* enters its bootloader, and the host half, receiving nothing
  from *h*, finds the link lost as Rule 4.19 says. If the link is
  already lost, the call does nothing and outputs nothing.

*Reading:* a key can put the other half into its bootloader, so it can
be flashed without reaching for its reset button.

*Consequences:* which half enters the bootloader is written in the
program, never inferred from which half's key was pressed, so a
behavior means the same on every key (TV 6.34). Since the call ends the
code in either case, nothing in the program depends on which half is
the host half, even when it is detected at power-on (Rule 4.10).

### Rule 6.11: Entering the bootloader at power-on

The hardware layer may declare a **boot key**: a physical key such that,
if its switch is closed when the keyboard is powered, the keyboard
enters its bootloader instead of starting a run. On a split keyboard,
each half may declare its own boot key, which applies to that half. This
is not an effect: no behavior performs it, and it happens before any
run.

*Reading:* "hold this key while plugging in to flash" is a hardware
declaration.

*Consequences:* a keyboard can be flashed even when the program on it is
broken (TV 6.35). The declaration is written `boot_keys: #{K0};`, with at
most one key per half (Rule 11.20).

### Rule 6.12: Test blocks

A program may contain test blocks and scenarios (Rule 6.13). A test
block has a name and assertions.

- An **assertion** `assert e` checks that the pure expression *e* of type
  `Bool` is true when the test runs. A false assertion makes the test
  fail; it is not a compile error.

Test blocks and scenarios are not part of the program that runs on the
keyboard. They cannot read shared state or claims: assertions are pure,
and a scenario compares only what can be observed from outside
(Principle 1.8).

*Reading:* a test block checks facts about the program's values, such
as `assert is_letter(A);`. Tests with timed input are scenarios (Rule
6.13).

*Consequences:* a test block starts no run of the program and needs no
runner that supplies input (TV 6.39). An assertion with an effect is an error
(TV 6.42).

### Rule 6.13: Scenarios

A **scenario** has a name and gives, optionally, a keymap that replaces
the program's for this scenario (and, like any keymap, must cover every
input source, Rule 3.8), written in place or as the name of a keymap
declaration; optionally a deferral capacity (Rule 5.13); outside an
entry module, a keyset (Rule 10.15); then a timeline (Rule 11.21): a
sequence of times in semantic time, each with the input events of Rule
3.4 at that time (presses and releases of input sources, including
encoder steps, and host events) and the output events expected at that
time (report changes, indicator changes, `bootloader`,
`bootloader(h)`, `reset`).

A scenario runs the program from the start of a run (Rule 5.18), with
the program's hardware declarations, shared state and resident
behaviors (outside an entry module, the program Rule 10.15 describes),
and with the given events as the whole input from the layer boundary
(ch. 4). Time is simulated, so timers expire at their deadlines as
ch. 5 says. The run goes up to the latest time written in the scenario,
including every input event and timer at that time; a scenario whose
timeline is empty runs to the end of timestamp 0. If the run ends
earlier (Rule 6.9), the input events after that point are not
processed. The scenario passes if the output events of the run, with
their timestamps and in order, are exactly the expected ones.

A scenario is a static error if an `at` time is not greater than the
one before it, if the input events at one time are written in an order
that Rule 4.14 does not give them, or if they violate Rule 3.4 (for one
input source, presses and releases alternate, starting with a press).

*Reading:* a scenario is a test vector of this specification, written
in Jobo: keys pressed at given times, outputs expected at given times.

*Consequences:* a scenario needs no physical keyboard and no effect
handler: the layer-boundary contract (ch. 4) is the point where the test
runner supplies input and records output (TVs 6.36–6.38). Most dynamic
test vectors of ch. 5 and of this chapter can be written as scenarios,
so much of a conformance suite for implementations can be written in
Jobo itself; those about resets, link loss and power-on need a runner
that simulates hardware, which is not part of this rule.

## Examples

`state` declares shared state (ch. 3), `:=` writes it, `scoped` is
Rule 6.7, `involves …` is an effect list (Rule 6.3).
In `tap t: Behavior`, as in ch. 5, `tap` is the label of the argument
(`tap_or_hold(tap: A, …)`), unrelated to the keyword `tap` in a body.

**A tap-hold, typed.** Its own code waits; the rest is its arguments.

```
behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {
  match await deferring {
    release(self)    => become tap t;
    after(d) | full  => become h;
  };
}
```

**A helper that builds behaviors.** A function may return a behavior;
building it performs nothing.

```
fn hrm(k: HostKey, m: Modifier) -> Behavior { tap_or_hold(tap: k, hold: m, term: 200ms); }
```

**Layers by scoped writes.** `momentary` holds a layer while its key is
down; `toggle` switches the base value; `lock` reads the base value, so
pressed while the same layer is held, it keeps it.

```
type Layer = Base | Nav | Sym;
state layer: Layer = Base;

behavior momentary(l: Layer) involves await, writes {
  scoped layer := l;
  match await { release(self) => (); };
}                                   // the scoped write ends here

behavior toggle(l: Layer) involves reads, writes {
  layer := if layer == l { Base; } else { l; };
}

behavior lock(l: Layer) involves reads, writes {
  layer := if base_value(layer) == l { Base; } else { l; };
}
```

**A layer-tap that cannot leave its layer behind.** It holds the layer
at once, so keys pressed during its term are looked up in it, and taps
when released quickly; tapping ends the scoped write.

```
behavior layer_tap(l: Layer, tap t: Behavior, term d: Duration) involves await, writes, t {
  scoped layer := l;
  match await {
    release(self) => become tap t;  // ends the scoped write, then taps t
    after(d)      => match await { release(self) => (); };
  };
}
```

**Three ranges by racing.** No clock value is read.

```
behavior hold_levels(short a: Behavior, medium b: Behavior, long c: Behavior) involves await, a, b, c {
  match await {
    release(self) => become tap a;               // held ≤ 200 ms
    after(200ms)  => match await {
      release(self) => become tap b;             // 200 ms < held ≤ 500 ms
      after(300ms)  => become c;                 // held > 500 ms
    };
  };
}
```

**A helper function with effects.** It cannot wait, but it may claim.

```
fn type_word(k1: HostKey, k2: HostKey, k3: HostKey) involves claim {
  tap k1;
  tap k2;
  tap k3;
}
```

**A bootloader key and tests.**

```
keymap keys {
  K0 => bootloader();
  K1 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms);
}

test tap_quickly {
  0ms    press K1;
  120ms  release K1   expect kb{A}, kb{};
}

test letters {
  assert is_letter(A);
  assert !is_letter(Space);
}
```

## Negative examples

Each is rejected statically; the test vectors give the verdicts.

- An effect list with a kind that does not exist (TV 6.1).
- A pure function that calls a function that reads state (TV 6.2).
- A behavior that writes state without `writes` in its effect list
  (TV 6.3).
- A behavior that becomes a behavior parameter not named in its effect
  list (TV 6.5).
- A keymap, output mapping or indicator binding that calls a function
  with effects (TVs 6.6–6.8).
- A function that waits or enters the bootloader (TVs 6.9, 6.10).
- Code after `bootloader()` or `reset()` (TV 6.15).
- `bootloader` with a missing or unexpected half name (TVs 6.16, 6.17).
- A parameter of a function type that returns a behavior (TV 6.18).
- Reading the clock (TV 6.21).
- A scenario whose events do not alternate press and release, or break
  the same-timestamp order (TVs 6.40, 6.41), or an assertion with
  effects (TV 6.42).

## Test vectors

Vectors are read as the [Notation guide](02-notation.md#test-vectors) says. Unless a setup says otherwise,
every key not mentioned is bound to a plain output item, the behaviors
and declarations of the Examples are used, and the keymap entry for `K2`
is

```
K2 => match layer { Base => A; Nav => B; Sym => C; };
```

so that the key a press of `K2` outputs shows the layer at that press. A
keymap shown in a static vector lists only the entries that matter; the
others are as just said.


### TV 6.1 — An effect kind that does not exist *(static)*

```
fn log(x: HostKey) involves prints { … }
```

Expected: **error** — `prints` is not an effect kind, and a function has
no behavior parameters. Follows from: Rules 6.1, 6.3.

### TV 6.2 — A pure function calls one that reads state *(static)*

```
state caps: Bool = false;
fn shifted() -> Bool involves reads { caps; }
export fn pick(x: HostKey) -> KeyIntent { if shifted() { LShift + x; } else { x; }; }
```

Expected: **error** — `pick` is exported without an effect list, so it
is pure, but it calls `shifted`, whose effect list contains `reads`. Follows from: Rules 6.2, 6.4.

### TV 6.3 — A behavior writes state without saying so *(static)*

```
behavior latch() involves await { layer := Nav; match await { release(self) => (); }; }
```

Expected: **error** — the body performs `writes`, which is not in the
effect list. Follows from: Rules 6.2, 6.4.

### TV 6.4 — Effects of a behavior value with behavior arguments *(static)*

```
K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms);
K1 => tap_or_hold(tap: Space, hold: momentary(Nav), term: 200ms);
K3 => tap_or_hold(tap: A, hold: tap_or_hold(tap: B, hold: momentary(Sym), term: 500ms), term: 200ms);
```

Expected: **accepted**; the effects of the three behavior values are, in
order, `await, claim`;
`await, claim, writes`; `await, claim, writes`. `tap_or_hold`'s own
list is `await, t, h`; `A`, `LCtrl`, `Space` and `B` have
`await, claim`; `momentary(…)` has `await, writes`. Follows from:
Rules 6.2, 6.3, 3.7.

### TV 6.5 — Becoming a parameter not named in the list *(static)*

```
behavior either(first f: Behavior, second g: Behavior) involves await, f {
  match await {
    release(self) => become tap f;
    after(200ms)  => become g;
  };
}
```

Expected: **error** — `become g` performs `g`'s effects, and `g` is not
in the effect list. Follows from: Rules 6.2, 6.4.

### TV 6.6 — A keymap calls a function that reads state *(static)*

```
state caps: Bool = false;
fn letter() -> KeyIntent involves reads { if caps { LShift + A; } else { A; }; }
keymap keys { K0 => letter(); }
```

Expected: **error** — the keymap performs no effects and may call only
pure functions; state reaches it as arguments (Rule 3.8). Follows from:
Rule 6.5.

### TV 6.7 — An output mapping calls a function that claims *(static)*

```
fn bump(x: Output) -> Output involves claim { tap Escape; x; }
mapping fix(c, mods) { Some(bump(c)); }
```

Expected: **error** — an output mapping performs no effects. Follows
from: Rules 6.5, 5.16.

### TV 6.8 — An indicator binding calls a function that reads state *(static)*

```
state lower: Bool = false;
fn lower_on() -> Bool involves reads { lower; }
bind StatusInd = lower_on();
```

Expected: **error** — a binding performs no effects; it may use `lower`
directly, as an argument given by the language (Rule 4.25). Follows
from: Rule 6.5.

### TV 6.9 — A function that waits *(static)*

```
fn wait_k0() involves await { match await { press(K0) => (); }; }
```

Expected: **error** — `await` may occur only in a behavior. Follows
from: Rule 6.5.

### TV 6.10 — A function that enters the bootloader *(static)*

```
fn boot() involves system { bootloader(); }
behavior b() involves await, claim { match await { release(self) => { boot(); tap A; }; }; }
```

Expected: **error** — `system` effects may occur only in a behavior's
body, where Rule 6.9 can check that nothing follows them. Follows from:
Rules 6.5, 6.9.

### TV 6.11 — A declared kind the code never performs *(static)*

```
fn pick(x: Bool) -> HostKey involves reads { if x { A; } else { B; }; }
```

Expected: **warning** — `reads` is never performed. Follows from:
Rule 6.6.

### TV 6.12 — A named parameter the code never uses *(static)*

```
behavior just_tap(tap t: Behavior, hold h: Behavior) involves await, t, h {
  match await { release(self) => become tap t; };
}
```

Expected: **warning** — `h` is never performed. Follows from: Rule 6.6.

### TV 6.13 — Building a behavior value performs nothing *(static)*

```
keymap keys { K0 => tap_or_hold(tap: Space, hold: momentary(Nav), term: 200ms); }
```

Expected: **accepted** — the keymap returns a behavior value whose
effects include `writes`, but returning it performs nothing. Follows
from: Rules 6.2, 6.5.

### TV 6.14 — A function that returns a behavior *(static)*

```
behavior combo_or_hrm() involves await, claim {
  match await {
    release(self) => tap A;
    after(30ms)   => become hrm(A, LCtrl);
  };
}
keymap keys { K0 => hrm(S, LAlt); }
```

Expected: **accepted** — `hrm(A, LCtrl)` returns
`tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`, whose effects are
`await, claim`; `hrm` itself is pure. Follows from: Rules 6.2, 6.4.

### TV 6.15 — Code after `bootloader()` *(static)*

```
behavior boot_then_tap() involves claim, system { bootloader(); tap A; }
```

Expected: **error** — nothing may follow `bootloader()` in its block.
Follows from: Rule 6.9.

### TV 6.16 — `bootloader()` without a half on a split keyboard *(static)*

Setup: a split keyboard with halves `LeftHalf` and `RightHalf`.

```
keymap keys { RA => bootloader(); }
```

Expected: **error** — a split keyboard needs the half to name. Follows
from: Rule 6.10.

### TV 6.17 — `bootloader(RightHalf)` on a keyboard that is not split *(static)*

```
keymap keys { K0 => bootloader(RightHalf); }
```

Expected: **error** — the keyboard has no halves. Follows from:
Rule 6.10.

### TV 6.18 — A parameter that returns a behavior *(static)*

```
behavior make_then(make m: (HostKey) -> Behavior) involves await { become m(A); }
```

Expected: **error** — a parameter of a function type whose result
contains a behavior is not allowed in this revision. Follows from:
Rule 6.3.

### TV 6.19 — A record of behaviors as one parameter *(static)*

```
type Steps = { first: Behavior, second: Behavior, third: Behavior };
behavior dance3(steps s: Steps) involves await, s { … }
keymap keys { K0 => dance3(steps: Steps { first: A, second: momentary(Nav), third: bootloader() }); }
```

Expected: **accepted**; `dance3(…)` has the effects
`await, claim, writes, system`. Follows from: Rules 6.2, 6.3, 6.9.

### TV 6.20 — A helper function that claims *(static)*

```
behavior abc() involves await, claim {
  match await { release(self) => type_word(A, B, C); };
}
```

Expected: **accepted** — `type_word` has `claim`, which `abc`'s list
contains; the claims belong to `abc`'s activation. Follows from:
Rules 6.4, 6.5.

### TV 6.21 — Reading the clock *(static)*

```
behavior timed() involves await, claim {
  match await { release(self) => if elapsed() < 200ms { tap A; } else { tap B; }; };
}
```

Expected: **error** — no expression yields an elapsed duration; the
behavior is written as a race against `after(200ms)` instead. Follows
from: Rules 6.8, 3.2 (compare TV 3.28).

### TV 6.22 — Two momentary layers overlap *(dynamic)*

Setup: `K0 => momentary(Nav)`, `K1 => momentary(Sym)`.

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
`layer` stays `Sym`. At 50 no scoped write is live, and `layer` is its
base value, `Base`. Follows from: Rule 6.7.

### TV 6.23 — Two keys hold the same layer *(dynamic)*

Setup: `K0 => momentary(Nav)`, `K3 => momentary(Nav)`.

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
Follows from: Rule 6.7.

### TV 6.24 — Tapping ends a scoped write *(dynamic)*

Setup: `K0 => layer_tap(Nav, tap: Space, term: 200ms)`.

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K0   | —                   |
| 50     | press K2   | kb{B}               |
| 60     | release K2 | kb{}                |
| 100    | release K0 | kb{Space}, kb{} |
| 150    | press K2   | kb{A}               |
| 160    | release K2 | kb{}                |

At 50, `layer` is `Nav`. At 100, `become tap t` with `Space` replaces
`layer_tap`'s behavior (Rule 5.10), which ends its scoped write before
`Space` is tapped, so the layer is back to `Base`. Follows from: Rules
6.7, 5.10.

### TV 6.25 — A toggle under a momentary layer *(dynamic)*

Setup: `K0 => momentary(Nav)`, `K1 => toggle(Sym)`.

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

At 10, `toggle` reads `Nav`, which is not `Sym`, and its plain write
sets the base value to `Sym`; K0's scoped write is live, so `layer`
still reads `Nav`. At 50 it ends and `layer` reads its base value,
`Sym`. Follows from: Rule 6.7.

### TV 6.26 — Locking the layer being held *(dynamic)*

Setup: `K0 => momentary(Nav)`, `K1 => lock(Nav)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K1   | —               |
| 20     | release K1 | —               |
| 30     | release K0 | —               |
| 40     | press K2   | kb{B}           |
| 50     | release K2 | kb{}            |

At 10, `lock` reads the base value, `Base`, not the visible `Nav`, and
sets the base value to `Nav`, so the layer stays when K0 is released.
(`toggle(Nav)` would read `Nav` and set the base value to `Base`.)
Follows from: Rule 6.7.

### TV 6.27 — Scoped writes end before deferred events go on *(dynamic)*

Setup:

```
behavior preview(l: Layer, tap t: Behavior) involves await, writes, t {
  scoped layer := l;
  match await deferring {
    release(self)       => become tap t;
    after(200ms) | full => match await { release(self) => (); };
  };
}
```

`K0 => preview(Nav, tap: Space)`.

| t (ms) | input      | expected output               |
|-------:|------------|-------------------------------|
| 0      | press K0   | —                             |
| 50     | press K2   | —                             |
| 100    | release K0 | kb{Space}, kb{}, kb{A} |
| 120    | release K2 | kb{}                          |

At 50, `preview` defers K2's press. At 100 it taps `Space`: its scoped
write ends, then `Space` receives its made-up press and release, and
only then does the deferred press of K2 go on and reach the keymap,
where `layer` is `Base`. Follows from: Rules 6.7, 5.7, 5.10.

### TV 6.28 — A release and a press at the same timestamp *(dynamic)*

Setup: `K0 => momentary(Nav)`.

| t (ms) | input                   | expected output |
|-------:|-------------------------|-----------------|
| 0      | press K0                | —               |
| 100    | release K0              | —               |
| 100    | press K2                | kb{A}           |
| 150    | release K2              | kb{}            |

At 100, the release comes first (Rule 4.14), so K0's scoped write ends
before K2's press is looked up. Follows from: Rules 6.7, 4.14.

### TV 6.29 — A behavior writes the same variable again *(dynamic)*

Setup:

```
behavior two_step() involves await, writes {
  scoped layer := Nav;
  match await {
    release(self) => ();
    after(100ms)  => { scoped layer := Sym; match await { release(self) => (); }; };
  };
}
```

`K0 => two_step()`, `K1 => momentary(Base)`.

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

At 50 K1's write of `Base` is the latest. At 100 `two_step`'s second
scoped write replaces its first and becomes the latest, so `layer` is
`Sym`. At 200 it ends, and K1's write is the only one live. Follows
from: Rule 6.7.

### TV 6.30 — The end of a scoped write recomputes reports *(dynamic)*

Setup:

```
type Os = Win | Mac;
state os: Os = Win;
behavior mac_mode() involves await, writes {
  scoped os := Mac;
  match await { release(self) => (); };
}
mapping swap(c, mods) {
  if os == Mac && c == Kb(LCtrl) { Some(LGui); } else { Some(c); };
}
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
Rules 6.7, 5.16.

### TV 6.31 — Three ranges by racing *(dynamic)*

Setup: `K0 => hold_levels(short: A, medium: B, long: C)`.

| t (ms) | input      | expected output   |
|-------:|------------|-------------------|
| 0      | press K0   | —                 |
| 200    | release K0 | kb{A}, kb{}   |
| 1000   | press K0   | —                 |
| 1350   | release K0 | kb{B}, kb{}   |
| 2000   | press K0   | —                 |
| 2500   | release K0 | kb{B}, kb{}   |
| 3000   | press K0   | —                 |
| 3500   | (timer)    | kb{C}             |
| 3600   | release K0 | kb{}              |

A release exactly at a timeout comes before it (Rule 5.4): a hold of
exactly 200 ms is short, and one of exactly 500 ms is medium. At 3500
the second timeout (set at 3200, the first one's deadline) expires, and
`C` claims `C` until its key's release. No clock value is read. Follows
from: Rules 6.8, 5.4, 5.9, 5.10.

### TV 6.32 — A bootloader key ends the step *(dynamic)*

Setup:

```
behavior tap_then_boot() involves claim, system { tap A; bootloader(); }
```

`K0 => tap_then_boot()`, `K1 => B`.

| t (ms) | input      | expected output                          |
|-------:|------------|------------------------------------------|
| 0      | press K1   | kb{B}                                    |
| 10     | press K0   | kb{B, A}, kb{B}, bootloader      |
| 20     | release K1 | —                                        |

The report changes of `tap A` were output before `bootloader()` and
stay output; `bootloader` takes effect once they are delivered. The run
then ends, and nothing is processed after it. Follows from: Rule 6.9.

### TV 6.33 — A reset restores state *(dynamic)*

Setup: `K0 => toggle(Nav)`, `K1 => reset()`.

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
event (Rule 4.16), and nothing reacts to it. Follows from: Rules 6.9,
4.16, 3.6.

### TV 6.34 — The other half enters its bootloader *(dynamic)*

Setup: a split keyboard; the host half is `LeftHalf`; link timeout 100 ms;
the last message from the right half reaches the left half at 10.
`LA => bootloader(RightHalf)` on the left half, `RA => LShift` on the right
half.

| t (ms) | input      | expected output       |
|-------:|------------|-----------------------|
| 0      | press RA   | kb{LShift}            |
| 10     | press LA   | bootloader(RightHalf) |
| 110    | —          | kb{}                  |

The run goes on. The right half enters its bootloader at 10 and sends
nothing more; at 110 the host half finds the link lost and releases RA
(Rule 4.19), which ends its claim. Follows from: Rules 6.10, 4.19.

### TV 6.35 — A boot key at power-on *(dynamic)*

Setup: the hardware layer declares `K0` as the boot key
(`boot_keys: #{K0};`), and `K0`'s
switch is closed when the keyboard is powered.

Expected: the keyboard enters its bootloader; no run starts, and there
is no output event. (This vector has no timeline: it happens before
semantic time begins.) Follows from: Rule 6.11.

### TV 6.36 — A passing scenario *(test block)*

Setup: `K1 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`.

```
test hold {
  0ms    press K1;
  200ms               expect kb{LCtrl};
  300ms  release K1   expect kb{};
}
```

Expected: the test passes: the output events are exactly `kb{LCtrl}` at
200 and `kb{}` at 300. Follows from: Rule 6.13.

### TV 6.37 — A scenario that misses an output *(test block)*

Setup: as TV 6.36.

```
test missing_release {
  0ms    press K1;
  120ms  release K1   expect kb{A};
}
```

Expected: the test fails: the run outputs `kb{A}` and then `kb{}` at
120, and only the first is expected. Follows from: Rule 6.13.

### TV 6.38 — A scenario with its own keymap and no input *(test block)*

Setup: the hardware declares one key, `K0`.

```
test nothing_happens {
  keymap { K0 => A; };
}
```

Expected: the test passes: with no input and no expected output, the
run, which goes to the end of timestamp 0, outputs nothing. Follows
from: Rules 6.13, 5.4.

### TV 6.39 — Assertions *(test block)*

```
test letters {
  assert is_letter(A);
  assert is_letter(Space);
}
```

Expected: the program compiles, and the test fails at its second
assertion. Follows from: Rule 6.12.

### TV 6.40 — A scenario presses a key twice *(static)*

```
test double_press {
  0ms   press K0;
  10ms  press K0;
  20ms  release K0;
}
```

Expected: **error** — the presses and releases of `K0` do not alternate
(Rule 3.4). Follows from: Rule 6.13.

### TV 6.41 — A scenario breaks the same-timestamp order *(static)*

```
test press_before_release {
  0ms   press K0;
  50ms  press K1;
  50ms  release K0;
}
```

Expected: **error** — at one timestamp, releases come before presses
(Rule 4.14). Follows from: Rule 6.13.

### TV 6.42 — An assertion with an effect *(static)*

```
state caps: Bool = false;
fn caps_on() -> Bool involves reads { caps; }
test caps { assert !caps_on(); }
```

Expected: **error** — an assertion must be pure. Follows from:
Rules 6.5, 6.12.

## Decisions and Claude's calls

*Decided with the owner:*

- **Annotations only, a fixed catalog.** No effect handlers and no
  user-defined effects. A pure function cannot call a function with
  effects; this needs only checking, not handlers. Handlers can be added
  later without changing existing programs.
- **Types show kinds, not variables.** Variables in types would make
  types long and would leak a library's internal state into its users'
  types. Which variables are read or written is worked out by the
  compiler where an analysis needs it (Rule 5.16, ch. 7), and can be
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
  priority is ch. 8's; if a fixed priority is chosen, ch. 8 may add a
  scoped form that adds to a set.
- **No clock values**: time is compared by races only.
- **`bootloader` and `reset`** are the `system` effects. Splits name the
  half explicitly. Clearing stored settings and powering off are not in
  this revision; they fit later as `system` effects (and, for settings,
  state that persists across runs).
- **Test blocks in the language**, in the shape of test vectors.
- **An unused effect is a warning.** Performing an effect not in the
  list is the error that corresponds to a wrong return type; listing an
  effect the code does not perform only makes the type wider than
  needed, which libraries may want for stable interfaces. Whether effect
  subtyping applies to function values is left to ch. 7.

*Claude's calls:*

- Kinds: deferring and taking are part of `await`, since they are
  properties of waits (Rule 5.6); tapping an output item is `claim`;
  scoped writes are `writes`.
- The keymap, indicator bindings and output mappings perform no effects
  and call only pure functions, as Rules 3.8, 4.25 and 5.16 already say;
  their state is an argument, not a `reads`.
- Building and passing behavior values performs nothing; effects happen
  when a behavior runs. The type `Behavior` carries no effects: the
  effects of a behavior value are worked out from the expression,
  through functions that return behaviors.
- Scoped writes: a plain write changes only the base value; a scoped
  write ends only when its behavior ends (no explicit end); one scoped
  write per variable per behavior, so their number is bounded; every
  change counts as a write for Rule 5.16.
- The check of Rule 5.15 (reactions to claim-change events begin no
  claim) stays its own check: the `claim` kind covers ending claims
  too, which those reactions may do. An effect list without `claim`
  satisfies it at once.
- On a split keyboard, `reset()` resets every half; the power-on boot
  key is declared per half.
- Ch. 3's open question on elapsed durations, ch. 4's on the
  bootloader, and ch. 5's on the form of effects and on scoped writes
  now point here.
- *After a fresh-reader review:*
  - `bootloader()` and `reset()` keep what the step already output
    (output events are never taken back, ch. 3) and take effect once it
    is delivered; the step stops at once, and the indicator changes of
    that timestamp are not output. An earlier draft discarded the step's
    output, which contradicted ch. 3.
  - Nothing may follow any form of `bootloader` in its block, including
    `bootloader(h)` for a half that is not the host half; the
    activation then finishes. So code never depends on which half is
    the host half.
  - `await`, `become` (with or without `tap`) and `system` are only for
    behaviors; functions may claim, read and write, belong to the
    calling activation, and obey Rule 5.17's bounds on loops and
    recursion.
  - Scoped writes end after the behavior's claims and before deferred
    events go on, so a replayed press sees the layer released (TV 6.27).
  - `base_value(x)` reads the base value, so a layer lock can be written
    (TV 6.26); without it, a toggle under a momentary layer of the same
    layer could not lock it.
  - Test scenarios: inputs are all the input events of Rule 3.4; the
    run includes every item at the latest timestamp; same-timestamp
    order must follow Rule 4.14; a scenario keymap must be complete;
    input after the run ends is not processed; a false assertion is a
    failing test, not a compile error. Test-block vectors are a third
    kind of test vector (README updated).
- *In the consistency review of the whole specification:*
  - Decided with the owner: `bootloader(…)` and `reset()` have no value,
    and stand for a behavior only at a coercion site of type `Behavior`
    (Rule 6.9); like `become`, they end the code, and only a statement
    after one in the same block is an error (Rules 5.17, 6.9).
  - *Claude's calls:* parameters of function type may be named in an
    effect list by every rule that lists what it may name (Rules 6.1,
    6.3, 6.4), as Rule 7.13 and the library already do; the check of a
    half name in a shared module is an error of the program, like
    `half` (Rules 6.10, 7.4); Rule 6.5's example uses `involves`.
- *Revised for the device work (milestone 4):* the owner confirmed
  (2026-12-15, #83) that a new run after `reset` cannot be told from a
  run started at power-on, except for keys still held (Rule 4.16).
  Rules 4.24, 4.25 and 6.9 already said so; Rule 6.9's consequences now
  say it in one place. A device resets its microcontroller, as other
  keyboard firmware does; that is the implementation's.
- *Revised for timelines in KDL (#77):* decided with the owner
  (2026-12-19), scenarios are `scenario` blocks of their own, and a
  `test` block holds assertions only. Rule 6.12 keeps the assertions and
  the new Rule 6.13 the scenarios, with their meaning unchanged; its
  order error names an `at` time not greater than the one before, since
  a timeline writes everything at one time in one `at` node. The new
  rule comes after the chapter's last, so that no rule is renumbered.

## Open questions left

- Where effect lists must be written and where they are inferred;
  how a warning is silenced; effect subtyping for function values:
  settled in ch. 7 (Rules 7.13, 7.14, 7.25; subtyping does not arise).
- Effect variables, if parameters that are functions returning
  behaviors are needed: ch. 9's library does not need them. (The
  `tap_or_hold` and `dance` of this chapter's examples are
  illustrations; the library's `tap_or_hold` and its tap dances are in
  ch. 9.)
- How layers are ordered, and a scoped form that adds to a set: settled
  in ch. 8 (Rules 8.7, 8.8).
- Clearing stored settings, state that persists across runs, and
  powering off (a later revision, with wireless and power management).
- The syntax of effect lists, test blocks, scenarios and the boot key:
  settled in ch. 11 (Rules 11.12, 11.20, 11.21).
- A test runner that simulates hardware (resets, link loss, power-on).
- Elapsed durations as values, if a later revision finds a use for
  them.
