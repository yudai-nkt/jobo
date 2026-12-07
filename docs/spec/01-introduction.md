# 1. Introduction

> Status: draft.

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
than deviating silently. The chapter ends with a guide to the notation
of the specification, a guide to reading it, and an index of its terms.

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
  contract (ch. 3). Defined precisely in ch. 2.
- **Core** — the small set of constructs whose meaning the specification
  defines directly. Every other construct (shorthand, declarations,
  syntactic sugar) is defined by *translation into the core*: a rule that
  rewrites it into core constructs, so that it means exactly what its
  rewritten form means.
- **Normative**, **informative** — a normative part of the
  specification states requirements an implementation must conform to;
  an informative part explains or illustrates and adds none. Which parts
  are which is stated in the [Notation guide](#normative-and-informative-parts).
- **Test vector** — a conformance case: a program with the compiler's
  verdict, a timed sequence of inputs with the outputs expected, or a
  test block with whether it passes (format in the
  [Notation guide](#test-vectors-1)).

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
concretely by ch. 8: the standard library (tap-hold policies, combos, key
overrides, …) must be writable in Jobo, readably. A rule that makes those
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
illustrative: the full set of built-in concepts is established in ch. 2. Later chapters may add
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
otherwise is not; the proposal states which. A convenience feature (ch. 7,
ch. 8, ch. 10) states its translation into core constructs. Awkwardness
discovered in ch. 8 is first treated as a sign that an abstraction in
ch. 2–7 needs rethinking (Principle 1.14).

### Principle 1.5: Declarative by default, one semantics

Everyday programs declare what keys do — a keymap, or the choice of a
library behavior — without procedural detail. Procedural code is needed
only for custom behavior. Declarations in the behavior layer are
shorthand for behaviors, or, like the keymap, select behaviors or derive
outputs from state without performing effects; either way they get their
meaning from the same semantics, and there is no separate semantics for
them. (Hardware-layer declarations are
a different thing: pure data that is checked, with no behavior of its
own; see ch. 3.)

*Consequences:* every declarative form in ch. 7 and ch. 8 is defined by
its translation into behaviors (ch. 4). The few declarations that are not
behaviors (the keymap, ch. 2; indicator bindings, ch. 3; output mappings,
ch. 4) perform no effects and are defined by the same semantics as the
rest.

### Principle 1.6: One way to compose behaviors

When several behaviors are undecided at once (*pending*, in the terms of
ch. 4), a single set of rules decides how events are delivered, deferred,
committed, and canceled. Features such as tap-hold, combos, key
overrides, or one-shot keys are behaviors built on those rules, not
separate mechanisms with their own pairwise interaction rules.

*Consequences:* composition is defined once, in ch. 4. Its rules may
refer only to properties that every behavior has by virtue of the
semantics (e.g. what it is waiting for, when it started waiting), never
to a particular feature by name or identity. If ch. 4 lets behaviors
declare something that influences composition (a priority, say), the
declaration is available to every behavior alike and must not serve as
a feature tag in disguise. Whether a general rule is a *good* rule is
decided in ch. 4 on its merits. The standard library (ch. 8) is written in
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
`tap_or_hold(tap: Backspace, hold: LShift, term: 200ms)` does not; ch. 8
provides composable policies instead of flags.

### Principle 1.8: Meaning is observable behavior

The specification defines only observable behavior. How a compiler or
runtime realizes it — the build artifact format, the underlying hardware
libraries, the scheduling strategy — is left to the implementation and
never affects what a program means. Every program the compiler accepts
has a defined meaning.

*Consequences:* no chapter refers to a particular implementation. Test
vectors of the behavior layer are stated in terms of input events and
committed outputs only; the vectors of the layer-boundary contract
(ch. 3) also relate these to physical movement and to what reaches the
host.

### Principle 1.9: Deterministic semantics

The same timed sequence of input events always produces the same timed
sequence of outputs. Event order, time boundaries, state transitions, and
conflict resolution are defined precisely, including events with the same
timestamp and events exactly at a timeout. Both sequences are observed at
the layer boundary (see *Observable behavior* above); how far input
events may lag behind the physical key movement, and how soon a committed
output must reach the host, are bounded by the layer-boundary contract
(ch. 3), not left open; where a bound cannot always be kept (for
instance, a wireless link that stalls), the contract defines what happens
instead.

*Consequences:* ch. 4 defines every boundary case; test vectors cover
them.

### Principle 1.10: Effects are visible

Sending output, waiting for events or time, deferring events, and
observing or changing shared state (such as which keys are held) are
effects, and a behavior's type shows which effects it may perform.

*Consequences:* the list above is illustrative; ch. 5 fixes the complete
catalog of effects, and ch. 6 shows them in types.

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
an unbounded number of taps) have an explicit bound. Ch. 4 states the
restrictions that guarantee such state machines and defines what happens
when deferred events reach their capacity; ch. 6 defines integer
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

*Consequences:* ch. 6 catalogs the analyses, their scopes and their
verdicts; a conflict that the composition rules resolve (e.g. a tap-hold
key that is also part of a combo) is not an error. "Resolved by rule"
applies to the conflict itself; if, as a result, part of the program can
never run (e.g. a hold branch that a combo always pre-empts), that part
still gets a warning. When several verdicts apply to one finding, the
most severe one is reported (error over warning over resolved by rule).

### Principle 1.13: Readable by programmers new to language design

The specification is written for readers who are fluent programmers but
have not designed or implemented a programming language. Programming
knowledge is assumed; programming-language theory is not. Wherever a rule
uses formal notation, it comes with a reading that explains the notation.

*Consequences:* every rule stated in formal notation has a reading
(Notation guide below); the notation of the specification is explained
in the Notation guide, and ch. 4 starts with a primer on its own; terms
from programming-language theory are explained where they are first
used; the Index of terms points to the definition of every term.

### Principle 1.14: Correct fixes over small fixes

When a problem is found in the specification, it is fixed at its cause in
the design, even if that touches several chapters. A special case or local
patch chosen only because it changes the least text is not acceptable.

*Consequences:* a gap found while writing a later chapter (e.g. ch. 8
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
    (ch. 3).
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
    behavior has; a declared priority, if ch. 4 adds one, is available
    to all behaviors alike.
  - Principle 1.10 counts observing shared state as an effect and leaves
    the complete catalog to ch. 5.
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
- In the review of ch. 2 (owner agreed), the specification switched to
  American spelling, and "keycode" was replaced by plain descriptions
  ("keys sent to the host"): Jobo has no keycodes (ch. 2), and ch. 2's
  terms are not yet defined in this chapter. The meaning of the
  principles is unchanged.

- In the drafting of ch. 3 (proposed with that chapter): Principle 1.5
  also covers behavior-layer declarations that are not behaviors but
  perform no effects (the keymap, indicator bindings); Principle 1.8
  lets the contract's test vectors refer to physical movement and
  delivery to the host; Principle 1.9 requires the contract to define
  what happens when a bound cannot be kept.
- In the drafting of ch. 4 (proposed with that chapter): Principle 1.5's
  consequence lists output mappings beside the keymap and indicator
  bindings. The principle itself is unchanged: output mappings derive
  outputs without performing effects.
  Principles 1.6, 1.10 and 1.11 say "defer" where they said "hold
  back", so that "hold" keeps only its tap-hold and key-held-down
  meanings (ch. 4's terms).

- In the drafting of the notation and reading guides (decided with the
  owner):
  - **What is normative**: rule statements, the grammar, the tables a
    rule makes part of itself, the library source of ch. 8, and the test
    vectors. A vector that contradicts the rules is a defect; until it
    is fixed, the rule prevails. Readings, Consequences, Examples and
    the other sections are informative. Making vectors informative was
    considered and rejected: vectors are what pin down prose that can be
    read two ways.
  - **One home for notation**: the explanations of the rule and test
    vector formats move from the README, a document for the writers of
    the specification, into this chapter; each chapter's Test vectors
    section keeps only its own defaults.
  - **Outputs in a row are separated by commas**, as in a test block
    line, instead of being joined by "then"; the vectors of every
    chapter are rewritten.
  - **An index of terms**, linking each term to the chapter that defines
    it, without repeating definitions.
- *Claude's calls (notation and reading guides):*
  - The meanings of *must*, *may*, *error*, *warning* and *left to the
    implementation*.
  - A Concepts entry is informative; where a rule defines the same term,
    the rule's definition is normative.
  - The microcontroller names are removed from the Overview, since no
    chapter refers to a particular implementation (Principle 1.8).
    Principle 1.7's examples are written in the syntax of ch. 10, and
    Principle 1.13's consequences point to the guides. The principles
    were re-checked against chapters 2–10 and none needed a change.
  - The index marks the two terms spelled the same with different
    meanings (*item* in ch. 4 and ch. 10, *tap* in ch. 2 and ch. 4)
    instead of renaming one of them: in each place they are used, what
    is tapped (a claim or a behavior) or what holds the item (the queue
    or braces) tells them apart.
- *Claude's calls (after the fresh-reader review of the guides):*
  - Ch. 4's "How to read the rules" and each chapter's vector defaults
    are normative, since its rules and vectors cannot be read without
    them.
  - The index lists every term set in bold in a Concepts entry, not
    only the first, and *configuration* from ch. 4.
  - Test vectors were aligned with the guide rather than the guide
    widened: a row with two inputs became two rows in the order of
    Rule 3.14, timer rows are marked `(timer)`, and `none` became `—`.
    Words in parentheses, summary rows and timestamps in a cell are
    described in the guide; ch. 3 explains its contract columns.
  - Grammar blocks in ch. 10 are marked `ebnf`, and its list of reserved
    words `text`, so that TV 10.1's "every other block parses" holds.
  - Rule 9.11's implied `main` and imports apply to every chapter but
    ch. 9 (ch. 10's vectors relied on them); Rule 3.6 states that a
    matrix without diodes is outside the contract, which only its
    consequences said; Rule 3.13's consequences no longer claim that no
    late event is ever dropped, which contradicted Rule 3.19.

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

## Notation guide

This guide explains how the specification is written: which parts of it
bind an implementation, what its words and symbols mean, and how its
rules and test vectors are read. Notation that belongs to one chapter
(the configurations of ch. 4, the extra columns of ch. 3's vectors) is
explained in that chapter; the grammar notation is Rule 10.1's.

### Normative and informative parts

The **normative** parts of the specification are the parts an
implementation must conform to:

- the statement of each rule;
- the grammar of ch. 10, and the tables a rule makes part of itself
  (such as the operator table of Rule 10.14, the catalog of Rule 6.3
  and the appendices of names in ch. 10);
- the standard library's source in ch. 8, for the meaning of the library
  (Rule 8.3);
- ch. 4's "How to read the rules", which fixes how the rules of ch. 4
  are read;
- the test vectors, each together with the defaults its chapter's Test
  vectors section states.

Everything else is **informative**: it explains, motivates or
illustrates, and adds no requirement. This covers each rule's *Reading*
and *Consequences*, the Overview and Concepts of each chapter, Examples
and Negative examples, Decisions and Claude's calls, Open questions
left, this guide, and the formatting guide outside the specification.
A Concepts entry introduces a term; where a rule defines the same term,
the rule's definition is the normative one.

A test vector that does not follow from the rules, or that contradicts
them, is a defect in the specification, to be fixed in whichever of the
two is wrong. Until it is fixed, the rule's statement prevails.

The principles of this chapter are not requirements on programs or
implementations either: they are the standard the rules are judged by.

### Words used in rules

- **must**, **must not** — a requirement. On a program, breaking it is a
  static error unless the rule says otherwise; on an implementation, it
  is a condition of conformance.
- **may** — a permission. On an implementation, a choice the
  specification leaves open; whatever it chooses, the observable
  behavior stays within what the rules allow.
- **error**, **static error** — the program is rejected by the compiler
  and has no meaning (Principle 1.12, Rule 6.20). Jobo has no run-time
  errors: every situation at run time has a defined outcome.
- **warning** — the program is accepted and has a meaning, but is
  probably not what was intended (Rule 6.20). A program may turn
  warnings into errors (Rule 6.25).
- **left to the implementation** — the specification does not fix the
  answer (for example, how many bits store an `Int` variable).

### Rules and principles

A rule has a heading with its number and name (`Rule 4.3: Waits`), then
its statement, then usually a *Reading* in plain English, and always its
*Consequences*: what follows for programs and for later chapters.
Principles (`Principle 1.11`) have the same form, without a reading.

References are written as follows:

| reference | means |
|---|---|
| ch. 4 | chapter 4 |
| Rule 4.3, Rules 4.5–4.11 | a rule, a range of rules |
| Principle 1.11 | a principle of this chapter |
| TV 4.12 | test vector 12 of ch. 4 |
| design doc §4.6 | a section of the [design of this specification](../superpowers/specs/2026-11-24-jobo-language-spec-design.md), which records intent and is not part of the specification |

### Test vectors

A test vector is a conformance case. Its heading gives its number, its
name and its kind:

- *(static)* — a program and the compiler's verdict: **accepted**,
  **warning** or **error**, with the reason.
  **Accepted** assumes an implementation that leaves out no feature the
  program uses (Rule 6.26).
- *(dynamic)* — a setup, and a table of timed inputs with the outputs
  expected (or, where a table cannot show it, the expected outputs in
  words).
- *(test block)* — a Jobo test block (Rule 5.12) and whether the test
  passes.

Every vector names the rules it checks in a **Follows from** line.

**Setups.** A setup shows only what matters to the vector. Each
chapter's Test vectors section states the defaults its vectors share
(the keys declared, the keymap entries not shown, the library behaviors
used); a vector's own setup overrides them.

**Tables.** A dynamic vector's table has one row per input event, timer
or other moment of interest, in time order:

| t (ms) | input | expected output |
|---:|---|---|
| 0 | press K0 | — |
| 120 | release K0 | kb{A}, kb{} |

- **t (ms)** — the timestamp of the row, in milliseconds of semantic
  time from the start of the run (1 ms = 1000 µs); fractions such as
  `50.5` are allowed. Rows with the same timestamp are in the order they
  are processed.
- **input** — the input event of the row: `press K0`, `release K0`, an
  encoder step `step(E0, cw)` or `step(E0, ccw)`, a host event
  `led(CapsLock, on)`, `suspend` or `resume`. `(timer)` marks a row
  with no input, where a timer expires; `—` marks a row with no input.
  Other words in parentheses, such as `(deep sleep)` or `release K1
  (made up)`, describe what happens at that moment; the vector's setup
  or its chapter explains them.
- **expected output** — the output events at that timestamp, in order,
  separated by commas; `—` means none.

A table whose only row is `— | — | —` describes a run with no input at
all. A row may also summarize several events in words, with a range of
times (`0–50`). Outputs are written as follows:

| output | means |
|---|---|
| `kb{LShift, A}` | the keyboard report changes to one with the modifiers and host keys listed |
| `kb{}` | the keyboard report changes to an empty one |
| `cc{VolumeUp}`, `cc{}` | the consumer report changes likewise |
| `ind(CapsInd, on)` | an indicator turns on (or `off`) |
| `bootloader`, `bootloader(RightHalf)`, `reset` | the output events of Rules 5.9 and 5.10 |
| `kb{A} at 198` | the output has the timestamp given, not the row's |
| `— (deferred by K0)` | words in parentheses explain the cell and add nothing to it |

A row's outputs are written in the syntax of a test block line
(Rule 10.21), so a table can be copied into a test block row by row.
Some chapters add columns (ch. 3's *physical*, *boundary* and
*delivered*) and explain them where they are used.

### Notation in prose

| notation | means |
|---|---|
| *x*, *k*, *d* | italic letters stand for any value, key, duration and so on, as the sentence says; they are not Jobo names |
| `code` | Jobo source text, or a name from a program |
| *b*₁ … *b*ₙ, *v*ᵢ, *R*ᵢ₊₁ | a numbered sequence; *v*ᵢ is any one of its elements, *R*ᵢ₊₁ the one after *R*ᵢ |
| *K*, *K′* | two different things of the same sort |
| … | the sequence goes on in the same way |
| {*m*}, ∅ | a set of the elements listed; the empty set |
| (*x*, ∅, ∅) | a tuple, a group of values in a fixed order |
| *r*·*c*, *n* − 1, *t* ≤ *t₀* + *d*, *a* ≥ *b* | arithmetic and comparison as in mathematics |
| *x* → *y* | *x* becomes, or is mapped to, *y* (`Shift + Backspace → Delete`) |
| 2³¹ − 1 | a power |
| µs, ms, s | microseconds, milliseconds, seconds |

### Code and diagrams

Code blocks are Jobo in the syntax of ch. 10, except blocks marked
`ebnf`, which hold the grammar of ch. 10, and blocks marked `text`,
which hold diagrams, lists and general forms. TV 10.1 says which blocks
must parse; a vector whose
expected verdict is a syntax error is not valid Jobo, by design. A code
block shows what matters: each chapter's Test vectors section says what
the rest of a vector's program is, and a program in an example or a
vector of any chapter but ch. 9 has its `main` and its standard-library
imports implied (Rule 9.11). Several files are shown in one block as
sections that begin with a `// file …` comment.

Where code shows the general form of a construct, names with subscripts
or primes (`b₁; … bₙ;`, `(T₁, …, Tₙ) -> T`, `if c B₁ else B₂`) are
placeholders, like the italic letters of prose, not Jobo names.

Diagrams are drawn as text, in blocks marked `text`, or as rendered
diagrams (`mermaid`); they illustrate and are not Jobo code.

## Reading guide

No one needs to read the whole specification in order. This guide says
what each chapter is for and which chapters to read for a purpose.

### Map of the chapters

| ch. | topic | builds on |
|---|---|---|
| 1 | Principles, this guide, the index of terms | — |
| 2 | The domain model: keys, events, time, behaviors, state, claims and reports, the keymap | 1 |
| 3 | The hardware layer and the contract at the boundary between hardware and behavior | 2 |
| 4 | How behaviors run: waits, deferring, the activation queue, composition, timers | 2, 3 |
| 5 | Effects, and test blocks | 2–4 |
| 6 | Types, the core language, the static checks and their verdicts | 2–5 |
| 7 | Keymaps and layers | 2, 4–6 |
| 8 | The standard library: tap-hold, combos, one-shot keys and others, written in Jobo | 4–7 |
| 9 | Modules, packages, keysets and how a program is assembled | 3, 6–8 |
| 10 | The concrete syntax: the grammar of everything above | 2–9 |

### Reading paths

- **Writing a keymap.** The Overview and Concepts of ch. 2, then ch. 7,
  then the parts of ch. 8 for the behaviors you use. Ch. 10's Examples
  show complete programs; ch. 9's Examples show how a keymap is shared
  between keyboards.
- **Writing behaviors or a library.** Ch. 2, then ch. 4 (start with its
  "How to read the rules"), ch. 5 and ch. 6; ch. 8 is the collection of
  worked examples.
- **Describing a keyboard's hardware.** Ch. 3, then ch. 9's keysets,
  boards and connectors, and Rule 10.20 for the syntax.
- **Implementing Jobo.** Every chapter, in order, reading ch. 10 early
  enough to parse the examples. The test vectors are the conformance
  cases; the [implementation order](../implementation/order.md) suggests
  which rules to implement first.

### Where to look things up

- A term: the [Index of terms](#index-of-terms) below.
- The kinds of top-level declaration, and why each exists: Rule 10.9.
- Every check the compiler makes, with its verdict: Rule 6.20.
- The names of host keys and consumer controls: Rule 6.3 and the
  appendices of ch. 10.
- Reserved words and contextual keywords: Rule 10.5.
- The operators and their precedence: Rule 10.14.

## Index of terms

Every term introduced in a chapter's Concepts, with the chapter where it
is defined. A term listed under two chapters is introduced in the
first and defined fully or refined in the second, unless its entry says
that the two are different terms.

| term | defined in |
|---|---|
| Activation | [ch. 2](02-domain-model.md#concepts) |
| Activation queue | [ch. 4](04-behavior-semantics.md#concepts) |
| Active layer | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Adds | [ch. 2](02-domain-model.md#concepts) |
| Ahead of | [ch. 4](04-behavior-semantics.md#concepts) |
| Base | [ch. 9](09-program-structure.md#concepts) |
| Base block | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Base value | [ch. 5](05-effects.md#concepts) |
| Become | [ch. 4](04-behavior-semantics.md#concepts) |
| Behavior | [ch. 2](02-domain-model.md#concepts) |
| Behavior layer | [ch. 2](02-domain-model.md#concepts) |
| Behavior parameter | [ch. 5](05-effects.md#concepts) |
| Behind | [ch. 4](04-behavior-semantics.md#concepts) |
| Board | [ch. 3](03-hardware-layer.md#concepts) |
| Build report | [ch. 3](03-hardware-layer.md#concepts), [ch. 6](06-types-and-static-analysis.md#concepts) |
| Cell | [ch. 10](10-concrete-syntax.md#concepts) |
| Character | [ch. 10](10-concrete-syntax.md#concepts) |
| Claim | [ch. 2](02-domain-model.md#concepts) |
| Claim-change event | [ch. 4](04-behavior-semantics.md#concepts) |
| Coercion | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Coercion site | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Committed | [ch. 4](04-behavior-semantics.md#concepts) |
| Compile-time evaluable | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Compile-time parameter | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Configuration | [ch. 4](04-behavior-semantics.md#how-to-read-the-rules) |
| Connector | [ch. 3](03-hardware-layer.md#concepts) |
| Consumer control | [ch. 2](02-domain-model.md#concepts) |
| Consumer report | [ch. 2](02-domain-model.md#concepts) |
| Contextual keyword | [ch. 10](10-concrete-syntax.md#concepts) |
| Core | [ch. 1](#concepts) |
| Deadline | [ch. 4](04-behavior-semantics.md#concepts) |
| Debounce | [ch. 3](03-hardware-layer.md#concepts) |
| Decision function | [ch. 8](08-standard-library.md#concepts) |
| Deep sleep | [ch. 3](03-hardware-layer.md#concepts) |
| Deferral capacity | [ch. 4](04-behavior-semantics.md#concepts) |
| Deferred | [ch. 3](03-hardware-layer.md#concepts) |
| Deferred events | [ch. 4](04-behavior-semantics.md#concepts) |
| Deferring | [ch. 4](04-behavior-semantics.md#concepts) |
| Deferring wait | [ch. 4](04-behavior-semantics.md#concepts) |
| Delivered report | [ch. 3](03-hardware-layer.md#concepts) |
| Delivery bound | [ch. 3](03-hardware-layer.md#concepts) |
| Delivery rate | [ch. 3](03-hardware-layer.md#concepts) |
| Dependency | [ch. 9](09-program-structure.md#concepts) |
| Direct pin | [ch. 3](03-hardware-layer.md#concepts) |
| Doc comment | [ch. 10](10-concrete-syntax.md#concepts) |
| Duration | [ch. 2](02-domain-model.md#concepts) |
| Eager | [ch. 3](03-hardware-layer.md#concepts) |
| Effect | [ch. 2](02-domain-model.md#concepts), [ch. 5](05-effects.md#concepts) |
| Effect kind | [ch. 5](05-effects.md#concepts) |
| Effect list | [ch. 5](05-effects.md#concepts) |
| Encoder | [ch. 2](02-domain-model.md#concepts) |
| Encoder phases | [ch. 3](03-hardware-layer.md#concepts) |
| Entry | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Entry module | [ch. 9](09-program-structure.md#concepts) |
| Enumerable type | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Enumeration | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Event time | [ch. 4](04-behavior-semantics.md#concepts) |
| Exported | [ch. 6](06-types-and-static-analysis.md#concepts), [ch. 9](09-program-structure.md#concepts) |
| Extension | [ch. 9](09-program-structure.md#concepts) |
| Finding | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Finish | [ch. 4](04-behavior-semantics.md#concepts) |
| `full` | [ch. 4](04-behavior-semantics.md#concepts) |
| Grid | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Guard | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Half | [ch. 3](03-hardware-layer.md#concepts) |
| Hand | [ch. 8](08-standard-library.md#concepts) |
| Hardware layer | [ch. 2](02-domain-model.md#concepts) |
| Head expression | [ch. 10](10-concrete-syntax.md#concepts) |
| Host | [ch. 2](02-domain-model.md#concepts) |
| Host connection | [ch. 3](03-hardware-layer.md#concepts) |
| Host event | [ch. 2](02-domain-model.md#concepts) |
| Host half | [ch. 3](03-hardware-layer.md#concepts) |
| Host key | [ch. 2](02-domain-model.md#concepts) |
| Host state | [ch. 3](03-hardware-layer.md#concepts) |
| Host-layout constant | [ch. 2](02-domain-model.md#concepts), [ch. 8](08-standard-library.md#concepts) |
| Idle scanning | [ch. 3](03-hardware-layer.md#concepts) |
| Implements | [ch. 9](09-program-structure.md#concepts) |
| Import | [ch. 9](09-program-structure.md#concepts) |
| Indicator | [ch. 3](03-hardware-layer.md#concepts) |
| Indicator binding | [ch. 3](03-hardware-layer.md#concepts) |
| Informative | [ch. 1](#concepts) |
| Input event | [ch. 2](02-domain-model.md#concepts) |
| Input source | [ch. 2](02-domain-model.md#concepts) |
| Item | [ch. 4](04-behavior-semantics.md#concepts) (what one step processes), [ch. 10](10-concrete-syntax.md#concepts) (an entry inside braces; a different term) |
| Key intent | [ch. 2](02-domain-model.md#concepts) |
| Keyboard | [ch. 2](02-domain-model.md#concepts) |
| Keyboard report | [ch. 2](02-domain-model.md#concepts) |
| Keymap | [ch. 2](02-domain-model.md#concepts) |
| Keymap declaration | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Keymap entry | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Keyset | [ch. 9](09-program-structure.md#concepts) |
| Label | [ch. 10](10-concrete-syntax.md#concepts) |
| Late event | [ch. 3](03-hardware-layer.md#concepts) |
| Layer block | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Layer chain | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Layer set | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Layer-boundary contract | [ch. 3](03-hardware-layer.md#concepts) |
| Layout | [ch. 3](03-hardware-layer.md#concepts) |
| Lets them through | [ch. 4](04-behavior-semantics.md#concepts) |
| Lingering | [ch. 8](08-standard-library.md#concepts) |
| Link | [ch. 3](03-hardware-layer.md#concepts) |
| Matrix | [ch. 3](03-hardware-layer.md#concepts) |
| Microcontroller | [ch. 3](03-hardware-layer.md#concepts) |
| Modifier | [ch. 2](02-domain-model.md#concepts) |
| Module | [ch. 9](09-program-structure.md#concepts) |
| Module order | [ch. 9](09-program-structure.md#concepts) |
| Momentary layer, toggle, layer-tap, tri-layer | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Narrowing pattern | [ch. 9](09-program-structure.md#concepts) |
| Normative | [ch. 1](#concepts) |
| Observable behavior | [ch. 1](#concepts), see also *Observable output* |
| Observable output | [ch. 2](02-domain-model.md#concepts) |
| Observation | [ch. 8](08-standard-library.md#concepts) |
| Output delivery bound | [ch. 3](03-hardware-layer.md#concepts) |
| Output event | [ch. 2](02-domain-model.md#concepts) |
| Output item | [ch. 2](02-domain-model.md#concepts) |
| Output mapping | [ch. 4](04-behavior-semantics.md#concepts) |
| Own input source | [ch. 4](04-behavior-semantics.md#concepts) |
| Package | [ch. 9](09-program-structure.md#concepts) |
| Pending | [ch. 4](04-behavior-semantics.md#concepts) |
| Performed effects | [ch. 5](05-effects.md#concepts) |
| Physical key | [ch. 2](02-domain-model.md#concepts) |
| Physical time | [ch. 3](03-hardware-layer.md#concepts) |
| Pin reference | [ch. 3](03-hardware-layer.md#concepts) |
| Pins | [ch. 3](03-hardware-layer.md#concepts) |
| Place | [ch. 10](10-concrete-syntax.md#concepts) |
| Plain write | [ch. 5](05-effects.md#concepts) |
| Primitive type | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Principle | [ch. 1](#concepts) |
| Private | [ch. 9](09-program-structure.md#concepts) |
| Production | [ch. 10](10-concrete-syntax.md#concepts) |
| Program | [ch. 9](09-program-structure.md#concepts) |
| Program's keyset | [ch. 9](09-program-structure.md#concepts) |
| Program's types | [ch. 9](09-program-structure.md#concepts) |
| Pure | [ch. 5](05-effects.md#concepts) |
| Reaction | [ch. 4](04-behavior-semantics.md#concepts) |
| Record | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Remote wakeup | [ch. 3](03-hardware-layer.md#concepts) |
| Replay | [ch. 4](04-behavior-semantics.md#concepts) |
| Report | [ch. 2](02-domain-model.md#concepts) |
| Report capacity | [ch. 3](03-hardware-layer.md#concepts) |
| Reserved word | [ch. 10](10-concrete-syntax.md#concepts) |
| Resident behavior | [ch. 2](02-domain-model.md#concepts) |
| Resolution | [ch. 3](03-hardware-layer.md#concepts) |
| Round-robin matrix | [ch. 3](03-hardware-layer.md#concepts) |
| Run | [ch. 2](02-domain-model.md#concepts) |
| Saturation | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Scan | [ch. 3](03-hardware-layer.md#concepts) |
| Scan method | [ch. 3](03-hardware-layer.md#concepts) |
| Scan period | [ch. 3](03-hardware-layer.md#concepts) |
| Scoped add | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Scoped write | [ch. 5](05-effects.md#concepts) |
| Semantic time | [ch. 2](02-domain-model.md#concepts) |
| Shared state | [ch. 2](02-domain-model.md#concepts) |
| Standard library | [ch. 8](08-standard-library.md#concepts) |
| Step | [ch. 4](04-behavior-semantics.md#concepts) |
| Step time | [ch. 4](04-behavior-semantics.md#concepts) |
| Suppresses | [ch. 2](02-domain-model.md#concepts) |
| Syntax error | [ch. 10](10-concrete-syntax.md#concepts) |
| Take | [ch. 4](04-behavior-semantics.md#concepts) |
| Tap | [ch. 2](02-domain-model.md#concepts) (a claim made and ended at once), [ch. 4](04-behavior-semantics.md#concepts) (of a behavior; a different term) |
| Term | [ch. 8](08-standard-library.md#concepts) |
| Test block | [ch. 5](05-effects.md#concepts) |
| Test vector | [ch. 1](#concepts) |
| Timer | [ch. 4](04-behavior-semantics.md#concepts) |
| Timestamp precision | [ch. 3](03-hardware-layer.md#concepts) |
| Token | [ch. 10](10-concrete-syntax.md#concepts) |
| Transparent | [ch. 7](07-keymaps-and-layers.md#concepts) |
| Trivia | [ch. 10](10-concrete-syntax.md#concepts) |
| Type | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Upper name, lower name | [ch. 10](10-concrete-syntax.md#concepts) |
| Used declarations | [ch. 9](09-program-structure.md#concepts) |
| Value semantics | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Verdict | [ch. 8](08-standard-library.md#concepts) |
| Wait | [ch. 4](04-behavior-semantics.md#concepts) |
| Warning name | [ch. 6](06-types-and-static-analysis.md#concepts) |
| Widening | [ch. 9](09-program-structure.md#concepts) |
| Window | [ch. 8](08-standard-library.md#concepts) |
| Wiring | [ch. 3](03-hardware-layer.md#concepts) |
