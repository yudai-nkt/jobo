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
statement, a reading, and its consequences for the specification.

> **Principle 1.1 (Expressiveness and static analysability together).**
> Users can write the keyboard behaviour they want naturally, and that
> behaviour can be checked statically — not only for type consistency but
> also for event conflicts and timing consistency. Neither is traded away
> for the other.
>
> *Reading:* Jobo should be pleasant to write *and* catch mistakes early.
> If a feature is easy to write but cannot be checked, or checkable but
> awkward to write, the design is not finished.
>
> *Consequences:* every chapter includes both test vectors showing that
> intended behaviour works and vectors showing that wrong programs are
> rejected. Expressiveness is judged concretely by ch. 8: the standard
> library (tap-hold policies, combos, key overrides, …) must be writable in
> Jobo, readably. A rule that makes those library behaviours awkward to
> write fails this principle.

> **Principle 1.2 (An independent model of keyboard behaviour).** Jobo is
> not a configuration language for any existing firmware framework.
> Concepts and limitations of existing firmware are not carried into the
> language; keyboard behaviour is modelled as its own system of concepts.
> Existing firmware is a source of use cases and pain points, not a
> blueprint.
>
> *Reading:* Jobo starts from what keyboards do, not from how some existing
> firmware happens to implement it.
>
> *Consequences:* artificial limits found in existing firmware — such as a
> tap action that cannot be an arbitrary keycode, or layer numbers that
> silently wrap — do not exist in Jobo. Any keycode can be a tap or hold
> action, and any layer can be used anywhere.

> **Principle 1.3 (Keyboard vocabulary is first-class).** Physical keys,
> keycodes, events, durations, layers, and tap/hold are primitive concepts
> of the language, known to its type system and its semantics.
>
> *Reading:* The language itself knows what a key, a keycode and a
> millisecond are; they are not encoded as plain integers.
>
> *Consequences:* a physical key and a keycode are distinct and never
> confused (ch. 2); durations carry units (ch. 2, ch. 6).

> **Principle 1.4 (Declarative by default, one semantics).** Everyday
> programs declare what keys do — a keymap, or the choice of a library
> behaviour — without procedural detail. Procedural code is needed only for
> custom behaviour. Declarations in the behaviour layer are shorthand for
> behaviours and get their meaning from the same semantics; there is no
> separate semantics for them. (Hardware-layer declarations are a different
> thing: pure data that is checked, with no behaviour of its own; see
> ch. 3.)
>
> *Reading:* Most of the time you say *what* a key does, not *how*. When you
> need something special you can write it out, and both mean the same kind
> of thing underneath.
>
> *Consequences:* every declarative form in ch. 7 and ch. 8 is defined by
> its translation into behaviours (ch. 4).

> **Principle 1.5 (Deterministic semantics).** The same timed sequence of
> input events always produces the same timed sequence of outputs. Event
> order, time boundaries, state transitions, and conflict resolution are
> defined precisely, including events with the same timestamp and events
> exactly at a timeout. "Input events" are events as delivered to the
> behaviour layer, with their timestamps; how far those may lag behind the
> physical key movement, and how soon a committed output must reach the
> host, are bounded by the layer-boundary contract (ch. 3), not left
> open.
>
> *Reading:* A keyboard running Jobo never "sometimes" does something
> different. If you can describe what your fingers did and when, the
> specification tells you exactly what the computer receives.
>
> *Consequences:* ch. 4 defines every boundary case; test vectors cover
> them.

> **Principle 1.6 (One way to compose behaviours).** When several
> behaviours are undecided at once, a single set of rules decides how
> events are delivered, held back, committed, and cancelled. Features such
> as tap-hold, combos, key overrides, or one-shot keys are behaviours built
> on those rules, not separate mechanisms with their own pairwise
> interaction rules.
>
> *Reading:* There is one answer to "what happens when two things want the
> same key press", and every feature uses it. Adding a feature never
> requires a new special case for how it interacts with every other
> feature.
>
> *Consequences:* composition is defined once, in ch. 4. Its rules may
> refer only to general properties of behaviours (e.g. what they are
> waiting for, when they started waiting), never to a particular feature
> by name or identity. Whether a general rule is a *good* rule is decided in
> ch. 4 on its merits. The standard library (ch. 8) is written in Jobo and
> is the check that this is enough.

> **Principle 1.7 (Effects are visible).** Sending output, waiting for
> events or time, holding back events, and changing shared state are
> effects, and a behaviour's type shows which effects it may perform.
>
> *Reading:* You can tell from a function's type whether it can send a key
> to the computer or wait for time to pass, without reading its body.
>
> *Consequences:* ch. 5 lists the effects; ch. 6 shows them in types.

> **Principle 1.8 (Static analysis beyond types, with clear verdicts).**
> Type checking and other static analyses are distinct, and dependent types
> are not a prerequisite. The specification states which properties are
> checked, and classifies every finding as an **error** (the program has no
> meaning), a **warning** (the program has a meaning but is probably not
> what was intended, e.g. unreachable behaviour), or **resolved by rule**
> (not a mistake; the composition rules decide the outcome).
>
> *Reading:* Jobo checks more than types — conflicts, timing, unreachable
> cases — and always says clearly whether something is wrong, suspicious,
> or fine.
>
> *Consequences:* ch. 6 catalogues the analyses and their verdicts; a
> conflict that the composition rules resolve (e.g. a tap-hold key that is
> also part of a combo) is not an error. "Resolved by rule" applies to the
> conflict itself; if, as a result, part of the program can never run
> (e.g. a hold branch that a combo always pre-empts), that part still gets
> a warning. When several verdicts apply to one finding, the most severe
> one is reported (error over warning over resolved by rule).

> **Principle 1.9 (Bounded resources).** Every Jobo program has a memory
> footprint known at compile time, and a bounded amount of work for each
> input event or timer expiry. There is no dynamic memory allocation, no
> unbounded recursion, and no loop without a bound on the work it does
> between events; every behaviour can be compiled to a finite state machine.
> Buffers of held-back events have a capacity known at compile time, and
> what happens when one is full is defined by the specification.
>
> *Reading:* If a program compiles, it cannot run out of memory on the
> keyboard because of something the user typed, and it always gets through
> each key press quickly. Behaviours may still last as long as you like —
> a key can auto-repeat or a layer can stay on for hours — because waiting
> costs nothing.
>
> *Consequences:* the language leaves out features that would break this,
> such as closures; ch. 4 states the restrictions that guarantee finite
> state machines and defines buffer overflow.

> **Principle 1.10 (Meaning is observable behaviour).** The specification
> defines only observable behaviour. How a compiler or runtime realises it —
> the build artefact format, the underlying hardware libraries, the
> scheduling strategy — is left to the implementation and never affects
> what a program means.
>
> *Reading:* Two correct Jobo compilers may build very different firmware,
> but a keyboard behaves identically with either.
>
> *Consequences:* no chapter refers to a particular implementation; test
> vectors are stated in terms of inputs and outputs only.

> **Principle 1.11 (Readable by its users).** The specification is written
> to be followed by someone who knows keyboards but is new to language
> design. Every precise rule comes with a plain-English reading.
>
> *Reading:* You should not need a degree in programming languages to read
> this document.
>
> *Consequences:* the rule format in the [README](README.md) requires a
> reading for every rule; ch. 4 starts with a primer on its notation.

> **Principle 1.12 (Policies are programs, not flags).** How a behaviour
> decides — for example, when a tap-hold key becomes a hold — is something
> users can write themselves. The standard library offers such policies as
> small behaviours that can be chosen and combined, not as one behaviour
> with an ever-growing set of switches.
>
> *Reading:* If the built-in way to decide tap versus hold does not suit
> you, you write your own instead of waiting for a new option to be added.
>
> *Consequences:* a library behaviour like
> `tap_or_hold(permissive: bool, chordal: bool, quick_tap: duration, …)`
> fails this principle even if it is built on the general composition rules
> (Principle 1.6); ch. 8 provides composable policies instead.

## Examples

How a later chapter is checked against these principles:

- A proposed rule says "if two tap-hold keys and a combo overlap, the combo
  wins unless the first key was pressed more than 50 ms earlier". If this
  rule exists only for the combo–tap-hold pair, it violates Principle 1.6:
  the behaviour must follow from the general composition rules instead.
- A proposed feature lets a behaviour keep an unlimited history of past
  key presses. It violates Principle 1.9 unless the history is bounded.

## Negative examples

None. This chapter does not define programs.

## Test vectors

None. Principles are checked through the test vectors of later chapters.

## MVP

All principles apply to the MVP as well as to the full language.

## Decisions and Claude's calls

- Principles 1.1, 1.2, 1.4, 1.5 and 1.8 come from the design principles
  agreed with the owner (design doc §2). Principle 1.6 comes from the
  agreed anti-goal against pairwise feature rules and the single
  composition mechanism (§2, §4.4). Principle 1.12 comes from the agreed
  anti-goal against a flag zoo and user-writable policies (§2, §4.4).
- *Claude's calls:* Principles 1.3, 1.7, 1.9, 1.10 and 1.11 were promoted
  from the design doc's goals, anti-goals and decisions (§2, §4) to
  principles, so that later chapters can be checked against them too.
- *Claude's calls (after a fresh-reader review):*
  - Principle 1.4 covers behaviour-layer declarations only; hardware
    declarations are pure data (§4.1).
  - Principle 1.5 measures determinism on input events as delivered to the
    behaviour layer; latency bounds belong to the layer-boundary contract
    (ch. 3).
  - Principle 1.9 bounds memory and work per event, not running time;
    buffer capacity is known at compile time and overflow is defined.
  - Principle 1.6 forbids composition rules that name a feature.
  - Principle 1.8 reports the most severe verdict when several apply.
- *Claude's call:* Principle 1.2 names no framework, in line with the rule
  that the specification does not name existing frameworks' pitfalls.

## Open questions left

None for the principles. Generics are left out for now by decision
(design doc §4.6), not because of any principle; the owner wants room to
add them later, and doing so would not conflict with Principle 1.9.

## Notation guide (completed last)

To be written once every notation used in chapters 2–11 is known.
