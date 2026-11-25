# 1. Introduction

> Status: purpose and design principles drafted first. The notation guide
> and reading guide are completed last, once every notation used in the
> specification is known.

## Overview

Jobo is a statically typed programming language for building keyboard
firmware. A Jobo program describes a keyboard: its hardware (as checked
declarations) and its behaviour (what is sent to the host in response to
key presses, releases, encoder steps and the passage of time). The compiler
checks the program and produces firmware for small microcontrollers such as
the RP2040 and nRF52840.

What sets Jobo apart from a general-purpose language is that keyboard
concepts — physical keys, keycodes, events, time, layers, tap and hold —
are part of the language itself. Because the language understands them, it
can let users express the behaviour they want directly, and it can reject
programs that do not make sense before they are ever flashed.

This specification defines what Jobo programs mean, independently of how a
compiler realises them. This chapter states the **design principles**. Every
later chapter is checked against them; a chapter that needs a principle
changed proposes a revision of this chapter, approved by the owner, rather
than deviating silently.

## Concepts

- **Principle** — a numbered statement of what Jobo values. Principles are
  not rules about programs; they are the yardstick against which the rules
  in later chapters are judged.
- **Observable behaviour** — the timed sequence of outputs a keyboard sends
  to the host (and other externally visible effects) in response to a timed
  sequence of inputs. Defined precisely in ch. 2.

## Rules

This chapter has principles instead of rules. Each principle has a
statement and its consequences for the specification. The principles are
in four groups, and within a group the more fundamental ones come first:

- **1.1–1.4: what Jobo is** — its aim and the shape of the language.
- **1.5–1.8: how keyboard behaviour is written** — declarations,
  composition, policies and effects.
- **1.9–1.12: what a program means and what is guaranteed** — observable
  meaning, determinism, bounded resources and static analysis.
- **1.13–1.14: how this specification is written and maintained.**

### Principle 1.1: Expressiveness and static analysability together

Users can write the keyboard behaviour they want naturally, and that
behaviour can be checked statically — not only for type consistency but
also for event conflicts and timing consistency. Neither is traded away
for the other.

*Consequences:* every chapter includes both test vectors showing that
intended behaviour works and vectors showing that wrong programs are
rejected. Expressiveness is judged concretely by ch. 8: the standard
library (tap-hold policies, combos, key overrides, …) must be writable in
Jobo, readably. A rule that makes those library behaviours awkward to
write fails this principle.

### Principle 1.2: An independent model of keyboard behaviour

Jobo is not a configuration language for any existing firmware framework.
Concepts and limitations of existing firmware are not carried into the
language; keyboard behaviour is modelled as its own system of concepts.
Existing firmware is a source of use cases and pain points, not a
blueprint.

*Consequences:* artificial limits found in existing firmware — such as a
tap action that cannot be an arbitrary keycode, or layer numbers that
silently wrap — do not exist in Jobo. Any keycode can be a tap or hold
action, and any layer can be used anywhere.

### Principle 1.3: Keyboard vocabulary and abstractions

The language offers vocabulary and abstractions that match how people think
about operating a keyboard — pressing, releasing, tapping, holding, rolling
from one key to another, pressing several keys together, layers, the
passage of time — so that keyboard behaviour can be written simply. Such
concepts (for example physical keys, keycodes, events, durations, layers,
tap and hold) are known to the type system and the semantics rather than
encoded as plain integers.

*Consequences:* a physical key and a keycode are distinct and never
confused; durations carry units. The list above is illustrative: the full
set of built-in concepts is established in ch. 2, and later chapters may
add to it.

### Principle 1.4: Minimal, yet ergonomic through the right abstractions

The language aims to be minimal, and to be pleasant to program in despite
that. Ergonomics comes first from choosing and formalising the right
abstractions, so that a small set of concepts expresses keyboard behaviour
directly. When something is awkward to write, the first response is to
look for a better abstraction, not to add syntax. Shorthand and syntactic
sugar are still provided where they genuinely help, defined by translation
into the core.

*Consequences:* a proposal that adds a core concept must simplify more than
it adds; a convenience feature (ch. 7, ch. 8, ch. 10) states its
translation into core constructs; awkwardness discovered in ch. 8 is first
treated as a sign that an abstraction in ch. 2–6 needs rethinking
(Principle 1.14).

### Principle 1.5: Declarative by default, one semantics

Everyday programs declare what keys do — a keymap, or the choice of a
library behaviour — without procedural detail. Procedural code is needed
only for custom behaviour. Declarations in the behaviour layer are
shorthand for behaviours and get their meaning from the same semantics;
there is no separate semantics for them. (Hardware-layer declarations are
a different thing: pure data that is checked, with no behaviour of its
own; see ch. 3.)

*Consequences:* every declarative form in ch. 7 and ch. 8 is defined by
its translation into behaviours (ch. 4).

### Principle 1.6: One way to compose behaviours

When several behaviours are undecided at once, a single set of rules
decides how events are delivered, held back, committed, and cancelled.
Features such as tap-hold, combos, key overrides, or one-shot keys are
behaviours built on those rules, not separate mechanisms with their own
pairwise interaction rules.

*Consequences:* composition is defined once, in ch. 4. Its rules may
refer only to general properties of behaviours (e.g. what they are
waiting for, when they started waiting), never to a particular feature
by name or identity. Whether a general rule is a *good* rule is decided in
ch. 4 on its merits. The standard library (ch. 8) is written in Jobo and
is the check that this is enough.

### Principle 1.7: Policies are programs, not flags

How a behaviour decides — for example, when a tap-hold key becomes a
hold — is something users can write themselves. The standard library
offers such policies as small behaviours that can be chosen and combined,
not as one behaviour with an ever-growing set of switches.

*Consequences:* a library behaviour like
`tap_or_hold(permissive: bool, chordal: bool, quick_tap: duration, …)`
fails this principle even if it is built on the general composition rules
(Principle 1.6); ch. 8 provides composable policies instead.

### Principle 1.8: Effects are visible

Sending output, waiting for events or time, holding back events, and
changing shared state are effects, and a behaviour's type shows which
effects it may perform.

*Consequences:* ch. 5 lists the effects; ch. 6 shows them in types.

### Principle 1.9: Meaning is observable behaviour

The specification defines only observable behaviour. How a compiler or
runtime realises it — the build artefact format, the underlying hardware
libraries, the scheduling strategy — is left to the implementation and
never affects what a program means.

*Consequences:* no chapter refers to a particular implementation; test
vectors are stated in terms of inputs and outputs only.

### Principle 1.10: Deterministic semantics

The same timed sequence of input events always produces the same timed
sequence of outputs. Event order, time boundaries, state transitions, and
conflict resolution are defined precisely, including events with the same
timestamp and events exactly at a timeout. "Input events" are events as
delivered to the behaviour layer, with their timestamps; how far those may
lag behind the physical key movement, and how soon a committed output must
reach the host, are bounded by the layer-boundary contract (ch. 3), not
left open.

*Consequences:* ch. 4 defines every boundary case; test vectors cover
them.

### Principle 1.11: Bounded resources

Every Jobo program has a bound on the memory it can use, known at
compile time, and a bounded amount of work for each input event or timer
expiry; a correct program never runs out of memory. How memory is laid
out and reclaimed within that bound (static allocation, a pool shared by
behaviours that are never active together, reference counting, …) is
left to the implementation (Principle 1.9). There is no unbounded
recursion, and no loop without a bound on the work it does between
events. Every behaviour can be compiled to a state machine with
finitely many control states, whose data (timer deadlines, counters and
the like) has a size known at compile time. Buffers of held-back events
have a capacity known at compile time, and what happens when one is full
is defined by the specification; so is what happens when a bounded
number, such as a counter, overflows.

*Consequences:* the language leaves out features that would break this,
such as closures. Features whose natural form has no fixed length (a
sequence of keys typed after a leader key, a macro recorded at run time,
an unbounded number of taps) have an explicit bound. Ch. 4 states the
restrictions that guarantee such state machines and defines buffer
overflow; ch. 6 defines integer overflow. Bounded memory does not make
whole-program analysis cheap: the memory of a program is roughly the
*sum* of its behaviours' states, but the number of states the whole
program can be in is their *product* (see Principle 1.12).

### Principle 1.12: Static analysis beyond types, with clear verdicts

Type checking and other static analyses are distinct, and dependent types
are not a prerequisite. The specification states which properties are
checked, and classifies every finding as an **error** (the program has no
meaning), a **warning** (the program has a meaning but is probably not
what was intended, e.g. unreachable behaviour), or **resolved by rule**
(not a mistake; the composition rules decide the outcome).

*Consequences:* ch. 6 catalogues the analyses and their verdicts; a
conflict that the composition rules resolve (e.g. a tap-hold key that is
also part of a combo) is not an error. "Resolved by rule" applies to the
conflict itself; if, as a result, part of the program can never run
(e.g. a hold branch that a combo always pre-empts), that part still gets
a warning. When several verdicts apply to one finding, the most severe
one is reported (error over warning over resolved by rule).

Every analysis the specification requires must stay tractable for real
keyboards. Because the number of states a whole program can be in grows
as the product of its behaviours' states (Principle 1.11), an analysis
works on one behaviour at a time, or on a scope the specification states
(e.g. the behaviours that can be pending on the same key), rather than
by exploring every combination of states in the program. A property that
can only be checked by such an exhaustive search is not promised.

### Principle 1.13: Readable by programmers new to language design

The specification is written for readers who are fluent programmers but
have not designed or implemented a programming language. Programming
knowledge is assumed; programming-language theory is not. Wherever a rule
uses formal notation, it comes with a reading that explains the notation.

*Consequences:* the rule format in the [README](README.md) requires a
reading for every rule stated in formal notation; ch. 4 starts with a primer
on its notation.

### Principle 1.14: Correct fixes over small fixes

When a problem is found in the specification, it is fixed at its cause in
the design, even if that touches several chapters. A special case or local
patch chosen only because it changes the least text is not acceptable.

*Consequences:* a gap found while writing a later chapter (e.g. ch. 8
showing that a behaviour cannot be written) is fixed by revising the
chapter where the cause lies, including ch. 1 itself if needed.

## Examples

How a later chapter is checked against these principles:

- A proposed rule says "if two tap-hold keys and a combo overlap, the combo
  wins unless the first key was pressed more than 50 ms earlier". If this
  rule exists only for the combo–tap-hold pair, it violates Principle 1.6:
  the behaviour must follow from the general composition rules instead.
- A proposed feature lets a behaviour keep an unlimited history of past
  key presses. It violates Principle 1.11 unless the history is bounded.

## Negative examples

None. This chapter does not define programs.

## Test vectors

None. Principles are checked through the test vectors of later chapters.

## MVP

All principles apply to the MVP as well as to the full language.

## Decisions and Claude's calls

- Principles 1.1, 1.2, 1.5, 1.10 and 1.12 come from the design principles
  agreed with the owner (design doc §2). Principle 1.6 comes from the
  agreed anti-goal against pairwise feature rules and the single
  composition mechanism (§2, §4.4). Principle 1.7 comes from the agreed
  anti-goal against a flag zoo and user-writable policies (§2, §4.4).
- Principles 1.3 (vocabulary and abstractions), 1.4 (minimal, yet
  ergonomic through the right abstractions) and 1.14 (correct fixes over
  small fixes) come from the owner's own principles. 1.3 merges the
  owner's point with the earlier "first-class vocabulary" principle; 1.4
  states the owner's "simple yet ergonomic" as: ergonomics primarily from
  well-chosen, well-formalised abstractions; sugar where it helps, as
  translation to the core.
- The owner asked that ch. 1 have no readings, and that the target reader
  be a fluent programmer new to language design (Principle 1.13).
- *Claude's calls:* Principles 1.3, 1.8, 1.9, 1.11 and 1.13 were promoted
  from the design doc's goals, anti-goals and decisions (§2, §4) to
  principles, so that later chapters can be checked against them too.
- *Claude's calls (after a fresh-reader review):*
  - Principle 1.5 covers behaviour-layer declarations only; hardware
    declarations are pure data (§4.1).
  - Principle 1.10 measures determinism on input events as delivered to
    the behaviour layer; latency bounds belong to the layer-boundary
    contract (ch. 3).
  - Principle 1.11 bounds memory and work per event, not running time;
    buffer capacity is known at compile time and overflow is defined.
  - Principle 1.6 forbids composition rules that name a feature.
  - Principle 1.12 reports the most severe verdict when several apply.
- *Claude's calls (after the owner asked whether 1.11 is feasible):*
  - Principle 1.11 says "finitely many control states with data of
    compile-time size" instead of "finite state machine": timers and
    counters make behaviours extended state machines, not pure ones.
    Integer overflow and explicit bounds on variable-length features are
    named as obligations.
  - Principle 1.12 requires analyses to stay tractable (per behaviour or
    on a stated scope), since bounded memory does not prevent the
    whole-program state space from exploding.
- Principle 1.11 states a property (a compile-time memory bound, no
  running out of memory), not a mechanism: it no longer forbids dynamic
  allocation as such, so an implementation may manage memory within the
  bound however it likes. Relaxing the bound itself, for a
  microcontroller-friendly garbage collector or reference counting, is
  recorded as an open question (owner agreed).
- *Claude's call (the owner asked for the order to be reviewed):* the
  principles are grouped as listed at the top of Rules, and renumbered
  accordingly. Minimal-yet-ergonomic (1.4) joins the principles about
  what Jobo is; policies-as-programs (1.7) sits next to composition (1.6),
  which it builds on; observable meaning (1.9) comes before determinism
  (1.10), which is stated in terms of it; the two principles about the
  specification itself come last. Earlier discussion of this chapter used
  the old numbers.
- *Claude's call:* Principle 1.2 names no framework, in line with the rule
  that the specification does not name existing frameworks' pitfalls.

## Open questions left

- Generics are left out for now by decision (design doc §4.6), not
  because of any principle; the owner wants room to add them later, and
  doing so would not conflict with Principle 1.11.
- Whether Principle 1.11 should one day be relaxed so that the memory
  bound need not be known at compile time — allowing data whose size is
  decided at run time, managed by a garbage collector or reference
  counting suited to microcontrollers — is left open; the owner wants
  this option kept. Relaxing it would make running out of memory
  something that can happen at run time, so the specification would have
  to define what is then observable (as an effect, in line with the
  design doc's position on run-time errors), and Principle 1.11 would be
  revised accordingly.

## Notation guide (completed last)

To be written once every notation used in chapters 2–11 is known.
