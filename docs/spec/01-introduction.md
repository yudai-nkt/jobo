# 1. Introduction

## Overview

Jobo is a statically typed programming language for building keyboard
firmware. A Jobo program describes a keyboard: its hardware (as checked
declarations) and its behavior (what is sent to the host in response to
key presses, releases, encoder steps and the passage of time). The compiler
checks the program and produces firmware for small microcontrollers.

What sets Jobo apart from a general-purpose language is that keyboard
concepts — physical keys, the keys sent to the host, events, time, layers,
tap and hold — are part of the language itself. Because the language understands them, it
can let users express the behavior they want directly, and it can reject
programs that do not make sense before they are ever flashed.

This specification defines what Jobo programs mean, independently of how a
compiler realizes them. This chapter states the **design principles**. Every
later chapter is checked against them; a chapter that needs a principle
changed proposes a revision of this chapter, approved by the owner, rather
than deviating silently. Ch. 2 explains the notation of the
specification, says which of its parts are normative, guides the
reader through it, and indexes its terms.

## Concepts

- **Principle** — a numbered statement of what Jobo values. Principles are
  not rules about programs; they are the yardstick against which the rules
  in later chapters are judged.
- **Observable behavior** — the timed sequence of outputs that the
  behavior layer commits, in response to the timed sequence of input
  events delivered to it. This boundary between the hardware layer and the
  behavior layer is the single point at which meaning is observed; how
  input events relate to physical key movement, and how committed outputs
  relate to what reaches the host, is bounded by the layer-boundary
  contract (ch. 4). Defined precisely in ch. 3.
- **Core** — the small set of constructs whose meaning the specification
  defines directly. Every other construct (shorthand, declarations,
  syntactic sugar) is defined by *translation into the core*: a rule that
  rewrites it into core constructs, so that it means exactly what its
  rewritten form means.
## Rules

This chapter has principles instead of rules. Each principle has a
statement and its consequences for the specification. The principles are
in four groups, and within a group the more fundamental ones come first:

- **1.1–1.4: what Jobo is** — its aim and the shape of the language.
- **1.5–1.7: how keyboard behavior is written** — declarations,
  composition and policies.
- **1.8–1.12: what a program means and what is guaranteed** — observable
  meaning, determinism, effects, bounded resources and static analysis.
- **1.13–1.14: how this specification is written and maintained.**

### Principle 1.1: Expressiveness and static analyzability together

Users can write the keyboard behavior they want naturally, and that
behavior can be checked statically — not only for type consistency but
also for event conflicts and timing consistency. Neither is traded away
for the other.

*Consequences:* every chapter that defines programs or their meaning
includes both test vectors showing that intended behavior works and
vectors showing that wrong programs are rejected. Expressiveness is judged
concretely by ch. 9: the standard library (tap-hold policies, lingering,
key overrides, …) and the behaviors ch. 9 gives as examples (combos,
one-shot keys, …) must be writable in Jobo, readably. A rule that makes those
library behaviors awkward to write fails this principle.

### Principle 1.2: An independent model of keyboard behavior

Jobo is not a configuration language for any existing firmware framework.
Concepts and limitations of existing firmware are not carried into the
language; keyboard behavior is modeled as its own system of concepts.
Existing firmware is a source of use cases and pain points, not a
blueprint.

*Consequences:* artificial limits found in existing firmware — such as a
tap that cannot be an arbitrary output, or layer numbers that
silently wrap — do not exist in Jobo. Anything that can be sent to the
host can be the tap or the hold of a tap-hold behavior, and any layer can be used anywhere.

### Principle 1.3: Keyboard vocabulary and abstractions

The language offers vocabulary and abstractions that match how people think
about operating a keyboard — pressing, releasing, tapping, holding, rolling
from one key to another, pressing several keys together, layers, the
passage of time — so that keyboard behavior can be written simply. Such
concepts (for example physical keys, keys sent to the host, events,
durations, layers, tap and hold) are known to the type system and the
semantics rather than encoded as plain integers.

*Consequences:* a physical key and a key sent to the host are distinct
and never confused; durations carry units. The list above is
illustrative: the full set of built-in concepts is established in ch. 3. Later chapters may add
to it, subject to the test in Principle 1.4.

### Principle 1.4: Minimal, yet ergonomic through the right abstractions

The language aims to be minimal, and to be pleasant to program in despite
that. Ergonomics comes first from choosing and formalizing the right
abstractions, so that a small set of concepts expresses keyboard behavior
directly. When something is awkward to write, the first response is to
look for a better abstraction, not to add syntax. Shorthand and syntactic
sugar are still provided where they genuinely help, defined by translation
into the core.

*Consequences:* a proposal that adds a core concept must simplify more than
it adds: it must, for example, remove special cases elsewhere in the
specification, or make a behavior writable (or readably writable) that
otherwise is not; the proposal states which. A convenience feature (ch. 8,
ch. 9, ch. 11) states its translation into core constructs. Awkwardness
discovered in ch. 9 is first treated as a sign that an abstraction in
ch. 3–8 needs rethinking (Principle 1.14).

### Principle 1.5: Declarative by default, one semantics

Everyday programs declare what keys do — a keymap, or the choice of a
library behavior — without procedural detail. Procedural code is needed
only for custom behavior. Declarations in the behavior layer are
shorthand for behaviors, or, like the keymap, select behaviors or derive
outputs from state without performing effects; either way they get their
meaning from the same semantics, and there is no separate semantics for
them. (Hardware-layer declarations are
a different thing: pure data that is checked, with no behavior of its
own; see ch. 4.)

*Consequences:* every declarative form in ch. 8 and ch. 9 is defined by
its translation into behaviors (ch. 5), or into the functions that the
keymap and output mappings are made of. The few declarations that are not
behaviors (the keymap, ch. 3; indicator bindings, ch. 4; output mappings,
ch. 5) perform no effects and are defined by the same semantics as the
rest.

### Principle 1.6: One way to compose behaviors

When several behaviors are undecided at once (*pending*, in the terms of
ch. 5), a single set of rules decides how events are delivered, deferred,
committed, and canceled. Features such as tap-hold, combos, key
overrides, or one-shot keys are behaviors built on those rules, not
separate mechanisms with their own pairwise interaction rules.

*Consequences:* composition is defined once, in ch. 5. Its rules may
refer only to properties that every behavior has by virtue of the
semantics (e.g. what it is waiting for, when it started waiting), never
to a particular feature by name or identity. If ch. 5 lets behaviors
declare something that influences composition (a priority, say), the
declaration is available to every behavior alike and must not serve as
a feature tag in disguise. Whether a general rule is a *good* rule is
decided in ch. 5 on its merits. The standard library (ch. 9) is written in
Jobo and is the check that this is enough.

### Principle 1.7: Policies are programs, not flags

How a behavior decides — for example, when a tap-hold key becomes a
hold — is something users can write themselves. The standard library
offers such policies as small behaviors that can be chosen and combined,
not as one behavior with an ever-growing set of switches.

*Consequences:* parameters that are data (keys to send, durations, other
behaviors) are fine; a boolean or enumeration parameter that selects
between decision procedures is a flag. A library behavior like
`tap_or_hold(permissive: Bool, chordal: Bool, quick_tap: Duration, …)`
therefore fails this principle even if it is built on the general
composition rules (Principle 1.6), while
`tap_or_hold(tap: Backspace, hold: LShift, term: 200ms, decide: by_term)`
does not; ch. 9 provides composable policies instead of flags.

### Principle 1.8: Meaning is observable behavior

The specification defines only observable behavior. How a compiler or
runtime realizes it — the build artifact format, the underlying hardware
libraries, the scheduling strategy — is left to the implementation and
never affects what a program means. Every program the compiler accepts
has a defined meaning.

*Consequences:* no chapter refers to a particular implementation. Test
vectors of the behavior layer are stated in terms of input events and
committed outputs only; the vectors of the layer-boundary contract
(ch. 4) also relate these to physical movement and to what reaches the
host.

### Principle 1.9: Deterministic semantics

The same timed sequence of input events always produces the same timed
sequence of outputs. Event order, time boundaries, state transitions, and
conflict resolution are defined precisely, including events with the same
timestamp and events exactly at a timeout. Both sequences are observed at
the layer boundary (see *Observable behavior* above); how far input
events may lag behind the physical key movement, and how soon a committed
output must reach the host, are bounded by the layer-boundary contract
(ch. 4), not left open; where a bound cannot always be kept (for
instance, a wireless link that stalls), the contract defines what happens
instead.

*Consequences:* ch. 5 defines every boundary case; test vectors cover
them.

### Principle 1.10: Effects are visible

Sending output, waiting for events or time, deferring events, and
observing or changing state (such as the active layers, or the host's
Caps Lock state) are effects, and the declaration of a behavior or
function shows which effects it may perform.

*Consequences:* the list above is illustrative; ch. 6 fixes the complete
catalog of effects and how a declaration lists them. A value of type
`Behavior` carries no effects in its type; a declaration that runs a
behavior it receives names that parameter in its effect list (ch. 6).

### Principle 1.11: Bounded resources

Every Jobo program has a bound on the memory it can use, and a bound on
the work it does for each input event or timer expiry; both bounds are
known at compile time, and no program the compiler accepts runs out of
memory. How memory is laid out and reclaimed within that bound (static
allocation, a pool shared by behaviors that are never active together,
reference counting, …) is left to the implementation (Principle 1.8).
There is no unbounded recursion. A loop is allowed only if each pass
either waits for an event or a timer, or the number of passes before the
next wait is bounded; a behavior that auto-repeats until its key is
released is fine, a loop that spins without waiting is not. Every
behavior can be compiled to a state machine with finitely many *control
states* (the points in its code where it can be waiting), together with
data (timer deadlines, counters and the like) whose size is known at
compile time. Deferred events have a capacity known at compile time,
and what happens when it is reached is defined by the specification;
so is what happens when a bounded number, such as a counter,
overflows.

*Consequences:* features whose natural form has no fixed length (a
sequence of keys typed after a leader key, a macro recorded at run time,
an unbounded number of taps) have an explicit bound. Ch. 5 states the
restrictions that guarantee such state machines and defines what happens
when deferred events reach their capacity; ch. 7 defines integer
overflow. Bounded memory does not make whole-program analysis cheap:
the memory of a program is roughly the *sum* of its behaviors' states, but the number of states the whole
program can be in is their *product* (see Principle 1.12).

### Principle 1.12: Static analysis beyond types, with clear verdicts

Type checking and other static analyses are distinct, and the analyses do
not require *dependent types* (types that mention run-time values, such
as "a list of length *n*"). The specification states which properties are
checked, and classifies every finding as an **error** (the program has no
meaning), a **warning** (the program has a meaning but is probably not
what was intended, e.g. unreachable behavior), or **resolved by rule**
(not a mistake; the composition rules decide the outcome).

Every analysis the specification requires must stay tractable for real
keyboards. Because the number of states a whole program can be in grows
as the product of its behaviors' states (Principle 1.11), an analysis
works on one behavior at a time, or on a scope the specification states
(e.g. the behaviors that can be pending on the same key), rather than
by exploring every combination of states in the program. Its cost grows
at most polynomially with the size of the program; exhaustive exploration
of states is allowed only within such a stated scope. A property that can
only be checked by exhaustive search of the whole program is not
promised.

*Consequences:* ch. 7 catalogs the analyses, their scopes and their
verdicts; a conflict that the composition rules resolve (e.g. a tap-hold
key that is also part of a combo) is not an error. "Resolved by rule"
applies to the conflict itself; if an analysis that ch. 7 lists finds
that part of the program can never run (e.g. a branch after one that
matches every value), that part still gets a warning, whatever made it
unreachable. When several verdicts apply to one finding, the
most severe one is reported (error over warning over resolved by rule).

### Principle 1.13: Readable by programmers new to language design

The specification is written for readers who are fluent programmers but
have not designed or implemented a programming language. Programming
knowledge is assumed; programming-language theory is not. Wherever a rule
uses formal notation, it comes with a reading that explains the notation.

*Consequences:* every rule stated in formal notation has a reading;
the notation of the specification is explained in ch. 2, and ch. 5
starts with a primer on its own; terms from programming-language theory
are explained where they are first used; ch. 2's index of terms points
to the definition of every term.

### Principle 1.14: Correct fixes over small fixes

When a problem is found in the specification, it is fixed at its cause in
the design, even if that touches several chapters. A special case or local
patch chosen only because it changes the least text is not acceptable.

*Consequences:* a gap found while writing a later chapter (e.g. ch. 9
showing that a behavior cannot be written) is fixed by revising the
chapter where the cause lies, including ch. 1 itself if needed.

## Examples

How a later chapter is checked against these principles:

- A proposed rule says "if two tap-hold keys and a combo overlap, the combo
  wins unless the first key was pressed more than 50 ms earlier". If this
  rule exists only for the combo–tap-hold pair, it violates Principle 1.6:
  the behavior must follow from the general composition rules instead.
- A proposed feature lets a behavior keep an unlimited history of past
  key presses. It violates Principle 1.11 unless the history is bounded.

## Negative examples

None. This chapter does not define programs.

## Test vectors

None. Principles are checked through the test vectors of later chapters.

## Decisions and Claude's calls

- Principles 1.1, 1.2, 1.5, 1.9 and 1.12 come from the design principles
  agreed with the owner (design doc §2). Principle 1.6 comes from the
  agreed anti-goal against pairwise feature rules and the single
  composition mechanism (§2, §4.4). Principle 1.7 comes from the agreed
  anti-goal against a flag zoo and user-writable policies (§2, §4.4).
- Principles 1.3 (vocabulary and abstractions), 1.4 (minimal, yet
  ergonomic through the right abstractions) and 1.14 (correct fixes over
  small fixes) come from the owner's own principles. 1.3 merges the
  owner's point with the design doc's goal of first-class keyboard
  vocabulary (§2); 1.4 states the owner's "simple yet ergonomic" as:
  ergonomics primarily from well-chosen, well-formalized abstractions;
  sugar where it helps, as translation to the core.
- The owner asked that ch. 1 have no readings, and that the target reader
  be a fluent programmer new to language design (Principle 1.13).
- *Claude's calls:* Principles 1.8, 1.10, 1.11 and 1.13 were promoted from
  the design doc's goals, anti-goals and decisions (§2, §4) to principles,
  so that later chapters can be checked against them too.
- *Claude's calls (after the first fresh-reader review):*
  - Principle 1.5 covers behavior-layer declarations only; hardware
    declarations are pure data (§4.1).
  - Principle 1.9 measures determinism on input events as delivered to the
    behavior layer; latency bounds belong to the layer-boundary contract
    (ch. 4).
  - Principle 1.11 bounds memory and work per event, not running time;
    the capacity for deferred events is known at compile time and overflow is defined.
  - Principle 1.6 forbids composition rules that name a feature.
  - Principle 1.12 reports the most severe verdict when several apply.
- *Claude's calls (after the owner asked whether 1.11 is feasible):*
  - Principle 1.11 says "finitely many control states with data of
    compile-time size" instead of "finite state machine": timers and
    counters make behaviors extended state machines, not pure ones.
    Integer overflow and explicit bounds on variable-length features are
    named as obligations.
  - Principle 1.12 requires analyses to stay tractable (per behavior or
    on a stated scope), since bounded memory does not prevent the
    whole-program state space from exploding.
- Principle 1.11 states a property (a compile-time memory bound, no
  running out of memory), not a mechanism: it does not forbid dynamic
  allocation as such, so an implementation may manage memory within the
  bound however it likes. Relaxing the bound itself, for a
  microcontroller-friendly garbage collector or reference counting, is
  recorded as an open question (owner agreed).
- *Claude's call (the owner asked for the order to be reviewed):* the
  principles are grouped as listed at the top of Rules. Minimal-yet-
  ergonomic (1.4) joins the principles about what Jobo is;
  policies-as-programs (1.7) sits next to composition (1.6), which it
  builds on; observable meaning (1.8) comes first among the guarantees,
  because determinism (1.9) is stated in terms of it; effects (1.10) are a
  guarantee shown in types, so they sit with the guarantees, before
  bounded resources and static analysis; the two principles about the
  specification itself come last. Numbers used in earlier discussion of
  this chapter map to the current ones as follows:

  | Earlier | 1.1 | 1.2 | 1.3 | 1.4 | 1.5 | 1.6 | 1.7 | 1.8 | 1.9 | 1.10 | 1.11 | 1.12 | 1.13 | 1.14 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | Current | 1.1 | 1.2 | 1.3 | 1.5 | 1.9 | 1.6 | 1.10 | 1.12 | 1.11 | 1.8 | 1.13 | 1.7 | 1.4 | 1.14 |

- *Claude's calls (after the second fresh-reader review):*
  - Observable behavior is observed at one point, the boundary between
    the hardware layer and the behavior layer (Concepts, 1.8, 1.9); the
    design doc §4.3 is aligned.
  - Principle 1.11 allows loops whose every pass waits for an event or a
    timer (e.g. auto-repeat until release), forbids loops that spin
    without waiting, and makes the per-event work bound known at compile
    time. "No program the compiler accepts" replaces "a correct program".
  - Closures are no longer presented as a consequence of 1.11. They are
    left out by decision (design doc §4.6), like generics; closures that
    capture only values known at compile time would not break the bound.
  - Principle 1.3's later additions are subject to 1.4's test, and 1.4
    names what "simplify more than it adds" means.
  - Principle 1.7 distinguishes data parameters from flags.
  - Principle 1.6 lets composition depend only on properties every
    behavior has; a declared priority, if ch. 5 adds one, is available
    to all behaviors alike.
  - Principle 1.10 counts observing shared state as an effect and leaves
    the complete catalog to ch. 6.
  - Principle 1.12 gives a cost measure (polynomial in program size;
    exhaustive search only inside a stated scope) and glosses dependent
    types.
  - "Core" is defined in Concepts. The RP2040 and nRF52840 in the
    Overview are microcontroller families from the design doc's goals,
    not keyboards, so the no-product-names rule does not apply.
- Memory safety and thread safety (design doc §2 goals) get no principle
  of their own (owner agreed). That every accepted program has a defined
  meaning is stated in Principle 1.8; threads are not visible to Jobo
  programs, so thread safety is a goal for implementations, not part of
  the specification.
- *Claude's call:* Principle 1.2 names no framework, in line with the rule
  that the specification does not name existing frameworks' pitfalls.
- In the review of ch. 3 (owner agreed), the specification switched to
  American spelling, and "keycode" was replaced by plain descriptions
  ("keys sent to the host"): Jobo has no keycodes (ch. 3), and ch. 3's
  terms are not yet defined in this chapter. The meaning of the
  principles is unchanged.

- In the drafting of ch. 4 (proposed with that chapter): Principle 1.5
  also covers behavior-layer declarations that are not behaviors but
  perform no effects (the keymap, indicator bindings); Principle 1.8
  lets the contract's test vectors refer to physical movement and
  delivery to the host; Principle 1.9 requires the contract to define
  what happens when a bound cannot be kept.
- In the drafting of ch. 5 (proposed with that chapter): Principle 1.5's
  consequence lists output mappings beside the keymap and indicator
  bindings. The principle itself is unchanged: output mappings derive
  outputs without performing effects.
  Principles 1.6, 1.10 and 1.11 say "defer" where they said "hold
  back", so that "hold" keeps only its tap-hold and key-held-down
  meanings (ch. 5's terms).

- While the notation and reading guide was drafted (now ch. 2): the
  microcontroller names are removed from the Overview, since no chapter
  refers to a particular implementation (Principle 1.8); Principle
  1.7's examples are written in the syntax of ch. 11; Principle 1.13's
  consequences point to ch. 2. The principles were re-checked against
  chapters 3–11 and none needed a change (Claude's calls).

- In the consistency review of the whole specification (owner): Principle
  1.10 says that a declaration shows its effects, since ch. 6 gives the
  type `Behavior` none, and its example names state a program can
  observe; Principle 1.12's example of an unreachable part is one ch. 7
  reports, since unreachability that depends on the timing of nested
  behaviors is not analyzed (Rule 7.21). Principle 1.1's consequence
  separates the library from ch. 9's examples, Principle 1.5's names the
  functions of the keymap and output mappings, and Principle 1.7's
  example passes the decision function ch. 9 requires (Claude's calls).

## Open questions left

- Generics and closures are left out for now by decision (design doc
  §4.6), not because of any principle; the owner wants room to add
  generics later, and doing so would not conflict with Principle 1.11.
- Whether Principle 1.11 should one day be relaxed so that the memory
  bound need not be known at compile time — allowing data whose size is
  decided at run time, managed by a garbage collector or reference
  counting suited to microcontrollers — is left open; the owner wants
  this option kept. Relaxing it would make running out of memory
  something that can happen at run time, so the specification would have
  to define what is then observable (as an effect, in line with the
  design doc's position on run-time errors), and Principle 1.11 would be
  revised accordingly.

