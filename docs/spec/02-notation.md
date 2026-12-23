# 2. Notation and reading guide

## Overview

This chapter explains how the specification is written and how to find
your way in it. It states which parts bind an implementation, what the
words and symbols of the rules and test vectors mean, which chapters to
read for a purpose, and where each term is defined. It defines no part
of the language: it is the key to reading the chapters that do.

## Concepts

- **Normative**, **informative** — a normative part of the
  specification states requirements an implementation must conform to;
  an informative part explains or illustrates and adds none. Which parts
  are which is stated [below](#normative-and-informative-parts).
- **Test vector** — a conformance case: a program with the compiler's
  verdict, a timed sequence of inputs with the outputs expected, or a
  test block with whether it passes (format [below](#test-vectors)).

## Notation guide

This guide explains how the specification is written: which parts of it
bind an implementation, what its words and symbols mean, and how its
rules and test vectors are read. Notation that belongs to one chapter
(the configurations of ch. 5) is explained in that chapter; the grammar
notation is Rule 11.1's.

### Normative and informative parts

The **normative** parts of the specification are the parts an
implementation must conform to:

- the statement of each rule;
- the grammar of ch. 11, and the tables a rule makes part of itself
  (such as the operator table of Rule 11.14, the catalog of Rule 7.3
  and the appendices of names in ch. 11);
- the standard library's source in ch. 9, for the meaning of the library
  (Rule 9.1);
- ch. 5's "How to read the rules", which fixes how the rules of ch. 5
  are read;
- the test vectors, each together with the defaults its chapter's Test
  vectors section states.

Everything else is **informative**: it explains, motivates or
illustrates, and adds no requirement. This covers each rule's *Reading*
and *Consequences*, the Overview and Concepts of each chapter, Examples
and Negative examples, Decisions and Claude's calls, Open questions
left, this chapter, and the formatting guide outside the specification.
A Concepts entry introduces a term; where a rule defines the same term,
the rule's definition is the normative one.

A test vector that does not follow from the rules, or that contradicts
them, is a defect in the specification, to be fixed in whichever of the
two is wrong. Until it is fixed, the rule's statement prevails.

The principles of ch. 1 are not requirements on programs or
implementations either: they are the standard the rules are judged by.

### Words used in rules

- **must**, **must not** — a requirement. On a program, breaking it is a
  static error unless the rule says otherwise; on an implementation, it
  is a condition of conformance.
- **may** — a permission. On an implementation, a choice the
  specification leaves open; whatever it chooses, the observable
  behavior stays within what the rules allow.
- **error**, **static error** — the program is rejected by the compiler
  and has no meaning (Principle 1.12, Rule 7.20). Jobo has no run-time
  errors: every situation at run time has a defined outcome.
- **warning** — the program is accepted and has a meaning, but is
  probably not what was intended (Rule 7.20). A program may turn
  warnings into errors (Rule 7.25).
- **left to the implementation** — the specification does not fix the
  answer (for example, how many bits store an `Int` variable).

### Rules and principles

A rule has a heading with its number and name (`Rule 5.3: Waits`), then
its statement, then usually a *Reading* in plain English, and always its
*Consequences*: what follows for programs and for later chapters.
Principles (`Principle 1.11`) have the same form, without a reading.

References are written as follows:

| reference | means |
|---|---|
| ch. 5 | chapter 5 |
| Rule 5.3, Rules 5.5–5.11 | a rule, a range of rules |
| Principle 1.11 | a principle of ch. 1 |
| TV 5.12 | test vector 12 of ch. 5 |
| design doc §4.6 | a section of the [design of this specification](../superpowers/specs/2026-11-24-jobo-language-spec-design.md), which records intent and is not part of the specification |

### Test vectors

A test vector is a conformance case. Its heading gives its number, its
name and its kind:

- *(static)* — a program and the compiler's verdict: **accepted**,
  **warning** or **error**, with the reason.
  **Accepted** assumes an implementation that leaves out no feature the
  program uses (Rule 7.26).
- *(dynamic)* — a setup, and a timeline of timed inputs with the
  outputs expected (or, where a timeline cannot show it, the expected
  outputs in words).
- *(test block)* — a Jobo test block or scenario (Rules 6.12, 6.13) and
  whether it passes.

Every vector names the rules it checks in a **Follows from** line.

**Setups.** A setup shows only what matters to the vector. Each
chapter's Test vectors section states the defaults its vectors share
(the keys declared, the keymap entries not shown, the library behaviors
used); a vector's own setup overrides them.

**Timelines.** A dynamic vector gives its inputs and expected outputs
as a timeline, the notation of a scenario block (Rule 11.21), in a code
block marked `kdl`. A vector with several runs ("Then, separately:")
has one block per run, in order.

```kdl
at 0 { press K0 }
at 120 {
    release K0
    expect { kb A; kb }   // a tap of A
}
```

- **`at`** — a timestamp, in milliseconds of semantic time from the
  start of the run (1 ms = 1000 µs); fractions of up to three digits
  such as `50.5` or `25.001` are allowed. Its children are the input
  events at that timestamp, in the order they are processed, then,
  optionally, one `expect` node holding the output events at that timestamp, in order.
  An `at` node with only `expect` is a moment where a timer expires, or
  where output comes without an input; a timestamp with neither input
  nor output is not written. Each timestamp has one `at` node, and
  timestamps increase.
- **Comments** — `//` to the end of the line, and `/* … */`. Comments
  describe what happens at that moment or explain the timeline (`//
  deep sleep`, `// made up by the boundary`); they add nothing to it,
  and the vector's setup or its chapter explains them.
- **Ranges and repetitions are written out.** Events over a range of
  times, or repeated ("again every 0.5 ms"), are written as the events
  they stand for, each at its own timestamp. An output with a timestamp
  of its own stands in that timestamp's `at` node.

A block with no `at` node (only a comment, or nothing) describes a run
with no input at all, which runs to the end of timestamp 0. The nodes
are:

| node | means |
|---|---|
| `press K0`, `release K0` | a press or release of an input source |
| `step E0 cw`, `step E0 ccw` | an encoder step |
| `led Caps on`, `led Caps off` | a host event: a host LED changes (Rule 7.3) |
| `suspend`, `resume` | a host event: the host suspends or resumes the connection |
| `kb LShift A` | the keyboard report changes to one with the modifiers and host keys listed |
| `kb` | the keyboard report changes to an empty one |
| `cc VolumeUp`, `cc` | the consumer report changes likewise |
| `ind CapsInd on`, `ind CapsInd off` | an indicator turns on, or off |
| `bootloader`, `bootloader RightHalf`, `reset` | the output events of Rules 6.9 and 6.10 |

A timeline made of these nodes can be copied into a scenario block as
it is (Rule 11.21). What a scenario cannot state — physical times,
delivered reports, the link between halves, alternative outcomes — is
written in the vector notation below. Words that say more than a
timeline can, such as the setup and why the outcome follows, stay
prose around the block.

### Vector notation

The timelines of the specification's test vectors may also use the
nodes and properties of this section. They state what happens around
the behavior layer, at the switches, on the link between halves and at
the host, which a scenario's run does not model. They are notation for
reading the specification, not part of the language: a scenario block
that uses one is a syntax error (Rule 11.21). The list is closed: a
vector uses no other node or property.

- **Where nodes stand.** At the top level of a timeline: `start`,
  `physical`, `at` and `either`. In an `at` node: its inputs (those
  of the table above, `protocol` and `connect`), then `expect`, then
  any number of `delivered` nodes.
- **Properties** are written `name=value`, with no space around `=`,
  after the node's name and arguments. Only the nodes below that list
  a property may have it. A time in a property is written as an `at`
  time, in milliseconds.
- **Two clocks.** `at` times are semantic time and `physical` times are
  physical time (ch. 4). Each kind of node has strictly increasing
  times, and the two are not compared: the specification interleaves
  them in the order of their times where it can, a `physical` node
  before an `at` node of the same time, but that order carries no
  meaning.

**`start { … }`** — the state when the run starts, before timestamp 0.
A timeline has at most one, before every other node. Its children:

- `closed K0` — the switch of `K0` is closed when the run starts (Rule
  4.16);
- `disconnected` — no host is connected when the run starts; it
  connects with `connect` (Rule 4.21). Without it, the host is
  connected from the start;
- `protocol boot` or `protocol report` — the protocol the host chose
  before the run (Rule 4.22). Without it, the report protocol.

```kdl
// setup: K1 => B
start { closed K0 }
physical 30 { closes K1 }
at 30 {
    press K1
    expect { kb B }
}
physical 60 { opens K0 }   // K0 was closed from the start: no release
```

**`physical <time> { … }`** — changes in the hardware at a physical
time, in milliseconds, in the order they happen. Its children:

- `closes K0`, `opens K0` — the switch of `K0` closes, or opens;
- `detent E0 cw`, `detent E0 ccw` — the encoder `E0` turns one detent
  in that direction, ending at this time, and every change of its
  phases is read (Rule 4.15);
- `skips E0` — the phases of `E0` change by two positions between two
  scans, so the direction cannot be told (Rule 4.15);
- `link stalls` — the last message from the other half arrives; none
  arrives after it until the link recovers or is lost, so the changes
  of the other half that follow wait on the link (Rule 4.19);
- `link recovers` — after a stall, messages arrive again, the ones that
  waited first;
- `link lost` — the host half detects that the link is lost (Rule
  4.19);
- `link restored` — the link works again after a loss;
- `discarded press RA`, `discarded release RA` — an event of the other
  half arrives, and the boundary discards it: no input event comes of
  it (Rule 4.19).

In a timeline with `physical` nodes, the inputs of the `at` nodes are
not given to the run: they are what the boundary must deliver to the
behavior layer from the physical changes and the vector's setup, and
it delivers no other. The expected outputs are read as in any timeline.

```kdl
// setup: K0 taps A when released before its term; K1 => B (TV 4.20)
physical 0 { closes K0 }
at 0 { press K0 }
physical 120.3 { closes K1 }
physical 120.6 { opens K0 }
at 121 {
    release K0
    press K1
    expect { kb A; kb; kb B }
}
```

**`arrives=<time>`** — on an input of an `at` node: the physical time
at which the boundary hands the event over, when it differs from the
event's timestamp (Rule 4.13).

```kdl
physical 0 { closes K0 }
at 0 { press K0 arrives=5 }   // deferred debounce: seen at 5, stamped 0
```

**`protocol boot`, `protocol report`** — as an input of an `at` node,
the host chooses the boot protocol or the report protocol: a protocol
event (Rule 4.22). It changes no committed output, only what is
delivered, and comes before the input events of its timestamp.

**`connect`** — as an input of an `at` node, the host connects (Rule
4.21). It comes before the input events of its timestamp.

**`delivered { … }`** — after `expect` in an `at` node: reports
delivered to the host for that timestamp, in order (Rules 4.20–4.23).
Its children are `kb` and `cc` nodes; `delivered` with no children,
written `delivered`, means that nothing is delivered. A vector writes
`delivered` nodes where what is delivered differs from the outputs
committed, or where the time of delivery matters. The `delivered` nodes
of an `at` node, taken in their order, list every report delivered for
its timestamp. Without a `delivered` node, the committed report changes
of the timestamp are delivered as they are. A window may be given, as
one of two pairs of properties, both of a pair or neither:

- `from=<time> to=<time>` — every report of the node is delivered at a
  physical time from the `at` time plus `from` to the `at` time plus
  `to`, both included;
- `gap_from=<time> gap_to=<time>` — every report of the node is
  delivered from `gap_from` to `gap_to` after the delivery of the last
  report of the nearest `delivered` node before it in the timeline that
  has reports, both bounds included, for windows that a vector states
  in terms of an unknown time *d*. A `delivered` node with `gap_from=`
  needs such a node before it.

In each pair, the first time is not greater than the second. Without a
window, a `delivered` node does not state the time of delivery beyond
what Rule 4.20 allows.

```kdl
at 0 {
    step E0 cw
    expect { cc VolumeUp; cc }
    delivered from=0 to=1 { cc VolumeUp }
    delivered gap_from=10 gap_to=11 { cc }
}
```

```kdl
start { disconnected }
at 0 {
    press K1
    expect { kb LShift }
    delivered   // no host yet
}
at 100 {
    connect
    delivered { kb LShift; cc }
}
```

**`either { outcome { … }; outcome { … } }`** — two or more outcomes, of
which the run must match one, where the outcome depends on timing that
the contract does not fix. Each `outcome` node holds a sequence of `at`
nodes, at least one; a KDL node has one block of children, so each
alternative is a node of its own. The `either` node stands among the
top-level nodes, and the times of each outcome's `at` nodes come after
the `at` nodes before it and before those after it. The timeline is
matched with the `either` node replaced by the `at` nodes of one of its
outcomes.

```kdl
physical 0 { closes RA }   // on the other half; the link delays it
physical 25 { closes K0 }
either {
    outcome {
        at 25 {
            press K0
            expect { kb B }
        }
        at 25.001 {
            press RA arrives=30
            expect { kb B A }
        }
    }
    outcome {
        at 20 {
            press RA arrives=30
            expect { kb A }
        }
        at 25 {
            press K0
            expect { kb A B }
        }
    }
}
```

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
| `press K0`, `kb A`, `kb` | an input or output event, named as a node of a timeline ([above](#test-vectors)); `kb` alone is the empty keyboard report |

### Code and diagrams

Code blocks are Jobo in the syntax of ch. 11, except blocks marked
`ebnf`, which hold the grammar of ch. 11, blocks marked `kdl`, which
hold the timelines of test vectors ([above](#test-vectors)), blocks
marked `text`, which hold diagrams, lists and general forms, and blocks
marked `mermaid`, which hold rendered diagrams. TV 11.1 says which
blocks must parse; a vector whose expected verdict is a syntax error
is not valid Jobo, by design. A code block shows what matters: each chapter's Test vectors section says what
the rest of a vector's program is, and a program in an example or a
vector of any chapter but ch. 10 has its `main` and its standard-library
imports implied (Rule 10.11). Several files are shown in one block as
sections that begin with a `// file …` comment.

Where code shows the general form of a construct, names with subscripts
or primes (`b₁; … bₙ;`, `(T₁, …, Tₙ) -> T`, `if c B₁ else B₂`) are
placeholders, like the italic letters of prose, not Jobo names.

Diagrams illustrate and are not Jobo code.

## Reading guide

No one needs to read the whole specification in order. This guide says
what each chapter is for and which chapters to read for a purpose.

### Map of the chapters

| ch. | topic | builds on |
|---|---|---|
| 1 | Purpose and design principles | — |
| 2 | How to read the specification, and the index of terms | 1 |
| 3 | The domain model: keys, events, time, behaviors, state, claims and reports, the keymap | 1 |
| 4 | The hardware layer and the contract at the boundary between hardware and behavior | 3 |
| 5 | How behaviors run: waits, deferring, the activation queue, composition, timers | 3, 4 |
| 6 | Effects, test blocks and scenarios | 3–5 |
| 7 | Types, the core language, the static checks and their verdicts | 3–6 |
| 8 | Keymaps and layers | 3, 5–7 |
| 9 | The standard library, written in Jobo: tap-hold, lingering, flow tap, key overrides, host-layout constants; combos, one-shot keys and others as examples | 5–8 |
| 10 | Modules, packages, keysets and how a program is assembled | 4, 7–9 |
| 11 | The concrete syntax: the grammar of everything above | 3–10 |

### Reading paths

- **Writing a keymap.** The Overview and Concepts of ch. 3, then ch. 8,
  then the parts of ch. 9 for the behaviors you use. Ch. 11's Examples
  show complete programs; ch. 10's Examples show how a keymap is shared
  between keyboards.
- **Writing behaviors or a library.** Ch. 3, then ch. 5 (start with its
  "How to read the rules"), ch. 6 and ch. 7; ch. 9 is the collection of
  worked examples.
- **Describing a keyboard's hardware.** Ch. 4, then ch. 10's keysets,
  boards and connectors, and Rule 11.20 for the syntax.
- **Implementing Jobo.** Every chapter, in order, reading ch. 11 early
  enough to parse the examples. The test vectors are the conformance
  cases; the [implementation order](../implementation/order.md) suggests
  which rules to implement first.

### Where to look things up

- A term: the [Index of terms](#index-of-terms) below.
- The kinds of top-level declaration, and why each exists: Rule 11.9.
- Every check the compiler makes, with its verdict: Rule 7.20.
- The names of host keys and consumer controls: Rule 7.3 and the
  appendices of ch. 11.
- Reserved words and contextual keywords: Rule 11.5.
- The operators and their precedence: Rule 11.14.

## Index of terms

Every term introduced in a chapter's Concepts, and every term a rule
defines in bold, with the chapter (and, for the latter, the rule) where
it is defined. A term listed under two chapters is introduced in the
first and defined fully or refined in the second, unless its entry says
that the two are different terms.

| term | defined in |
|---|---|
| Activation | [ch. 3](03-domain-model.md#concepts) |
| Activation queue | [ch. 5](05-behavior-semantics.md#concepts) |
| Active layer | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Adds | [ch. 3](03-domain-model.md#concepts) |
| Ahead of | [ch. 5](05-behavior-semantics.md#concepts) |
| Assertion | [ch. 6, Rule 6.12](06-effects.md#rule-612-test-blocks) |
| Base | [ch. 10](10-program-structure.md#concepts) |
| Base block | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Base value | [ch. 6](06-effects.md#concepts) |
| Become | [ch. 5](05-behavior-semantics.md#concepts) |
| Behavior | [ch. 3](03-domain-model.md#concepts) |
| Behavior layer | [ch. 3](03-domain-model.md#concepts) |
| Behavior parameter | [ch. 6](06-effects.md#concepts) |
| Behind | [ch. 5](05-behavior-semantics.md#concepts) |
| Board | [ch. 4](04-hardware-layer.md#concepts) |
| Boot key | [ch. 6, Rule 6.11](06-effects.md#rule-611-entering-the-bootloader-at-power-on) |
| Build report | [ch. 4](04-hardware-layer.md#concepts), [ch. 7](07-types-and-static-analysis.md#concepts) |
| Built-in name | [ch. 10, Rule 10.14](10-program-structure.md#rule-1014-the-standard-librarys-modules-and-built-in-names) |
| Burst | [ch. 7, Rule 7.23](07-types-and-static-analysis.md#rule-723-sustained-report-overproduction) |
| Cell | [ch. 11](11-concrete-syntax.md#concepts) |
| Character | [ch. 11](11-concrete-syntax.md#concepts) |
| Claim | [ch. 3](03-domain-model.md#concepts) |
| Claim-change event | [ch. 5](05-behavior-semantics.md#concepts) |
| Coercion | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Coercion site | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Committed | [ch. 5](05-behavior-semantics.md#concepts) |
| Compile-time context | [ch. 7, Rule 7.10](07-types-and-static-analysis.md#rule-710-compile-time-evaluation-and-compile-time-parameters) |
| Compile-time evaluable | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Compile-time parameter | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Compile-time type | [ch. 7, Rule 7.18](07-types-and-static-analysis.md#rule-718-what-shared-state-and-local-data-can-hold) |
| Compile-time value | [ch. 7, Rule 7.13](07-types-and-static-analysis.md#rule-713-functions-and-function-values) |
| Configuration | [ch. 5](05-behavior-semantics.md#how-to-read-the-rules) |
| Connector | [ch. 4](04-hardware-layer.md#concepts) |
| Consumer control | [ch. 3](03-domain-model.md#concepts) |
| Consumer report | [ch. 3](03-domain-model.md#concepts) |
| Contextual keyword | [ch. 11](11-concrete-syntax.md#concepts) |
| Core | [ch. 1](01-introduction.md#concepts) |
| Deadline | [ch. 5](05-behavior-semantics.md#concepts) |
| Debounce | [ch. 4](04-hardware-layer.md#concepts) |
| Decision function | [ch. 9](09-standard-library.md#concepts) |
| Declaration order | [ch. 10, Rule 10.1](10-program-structure.md#rule-101-modules) |
| Deep sleep | [ch. 4](04-hardware-layer.md#concepts) |
| Deferral capacity | [ch. 5](05-behavior-semantics.md#concepts) |
| Deferred | [ch. 4](04-hardware-layer.md#concepts) (a mode of debounce; a different term from ch. 5's *deferring*) |
| Deferred events | [ch. 5](05-behavior-semantics.md#concepts) |
| Deferring | [ch. 5](05-behavior-semantics.md#concepts) |
| Deferring wait | [ch. 5](05-behavior-semantics.md#concepts) |
| Delivered report | [ch. 4](04-hardware-layer.md#concepts) |
| Delivery bound | [ch. 4](04-hardware-layer.md#concepts) |
| Delivery rate | [ch. 4](04-hardware-layer.md#concepts) |
| Dependency | [ch. 10](10-program-structure.md#concepts) |
| Direct pin | [ch. 4](04-hardware-layer.md#concepts) |
| Doc comment | [ch. 11](11-concrete-syntax.md#concepts) |
| Due | [ch. 5, Rule 5.8](05-behavior-semantics.md#rule-58-timers-behind-a-pending-activation) |
| Duration | [ch. 3](03-domain-model.md#concepts) |
| Eager | [ch. 4](04-hardware-layer.md#concepts) |
| Effect | [ch. 3](03-domain-model.md#concepts), [ch. 6](06-effects.md#concepts) |
| Effect kind | [ch. 6](06-effects.md#concepts) |
| Effect list | [ch. 6](06-effects.md#concepts) |
| Encoder | [ch. 3](03-domain-model.md#concepts) |
| Encoder phases | [ch. 4](04-hardware-layer.md#concepts) |
| Entry | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Entry module | [ch. 10](10-program-structure.md#concepts) |
| Enumerable type | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Enumeration | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Event time | [ch. 5](05-behavior-semantics.md#concepts) |
| Exhaustive | [ch. 7, Rule 7.15](07-types-and-static-analysis.md#rule-715-pattern-matching) |
| Expect annotation | [ch. 7, Rule 7.25](07-types-and-static-analysis.md#rule-725-warning-control) |
| Exported | [ch. 7](07-types-and-static-analysis.md#concepts), [ch. 10](10-program-structure.md#concepts) |
| Extension | [ch. 10](10-program-structure.md#concepts) |
| Feature | [ch. 7, Rule 7.26](07-types-and-static-analysis.md#rule-726-features-an-implementation-leaves-out) |
| Finding | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Finish | [ch. 5](05-behavior-semantics.md#concepts) |
| `full` | [ch. 5](05-behavior-semantics.md#concepts) |
| Grid | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Guard | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Half | [ch. 4](04-hardware-layer.md#concepts) |
| Hand | [ch. 9](09-standard-library.md#concepts) |
| Handedness | [ch. 4, Rule 4.10](04-hardware-layer.md#rule-410-split-halves) |
| Hardware layer | [ch. 3](03-domain-model.md#concepts) |
| Head expression | [ch. 11](11-concrete-syntax.md#concepts) |
| Host | [ch. 3](03-domain-model.md#concepts) |
| Host connection | [ch. 4](04-hardware-layer.md#concepts) |
| Host event | [ch. 3](03-domain-model.md#concepts) |
| Host half | [ch. 4](04-hardware-layer.md#concepts) |
| Host key | [ch. 3](03-domain-model.md#concepts) |
| Host state | [ch. 4](04-hardware-layer.md#concepts) |
| Host-layout constant | [ch. 3](03-domain-model.md#concepts), [ch. 9](09-standard-library.md#concepts) |
| Idle scanning | [ch. 4](04-hardware-layer.md#concepts) |
| Implements | [ch. 10](10-program-structure.md#concepts) |
| Import | [ch. 10](10-program-structure.md#concepts) |
| Indicator | [ch. 4](04-hardware-layer.md#concepts) |
| Indicator binding | [ch. 4](04-hardware-layer.md#concepts) |
| Ineffective mapping | [ch. 7, Rule 7.21](07-types-and-static-analysis.md#rule-721-unreachable-code-ineffective-mappings-and-unused-variables) |
| Informative | [ch. 2](#concepts) |
| Input event | [ch. 3](03-domain-model.md#concepts) |
| Input source | [ch. 3](03-domain-model.md#concepts) |
| Item | [ch. 5](05-behavior-semantics.md#concepts) (what one step processes), [ch. 11](11-concrete-syntax.md#concepts) (an entry inside braces; a different term) |
| Key intent | [ch. 3](03-domain-model.md#concepts) |
| Keyboard | [ch. 3](03-domain-model.md#concepts) |
| Keyboard report | [ch. 3](03-domain-model.md#concepts) |
| Keymap | [ch. 3](03-domain-model.md#concepts) |
| Keymap declaration | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Keymap entry | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Keyset | [ch. 10](10-program-structure.md#concepts) |
| Label | [ch. 11](11-concrete-syntax.md#concepts) |
| Late event | [ch. 4](04-hardware-layer.md#concepts) |
| Layer block | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Layer chain | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Layer set | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Layer-boundary contract | [ch. 4](04-hardware-layer.md#concepts) |
| Layout | [ch. 4](04-hardware-layer.md#concepts) |
| Lets them through | [ch. 5](05-behavior-semantics.md#concepts) |
| Lingering | [ch. 9](09-standard-library.md#concepts) |
| Link | [ch. 4](04-hardware-layer.md#concepts) |
| Lost (link) | [ch. 4, Rule 4.19](04-hardware-layer.md#rule-419-the-link-between-halves) |
| Matrix | [ch. 4](04-hardware-layer.md#concepts) |
| Mention | [ch. 3, Rule 3.14](03-domain-model.md#rule-314-reports-are-derived-from-claims) |
| Microcontroller | [ch. 4](04-hardware-layer.md#concepts) |
| Modifier | [ch. 3](03-domain-model.md#concepts) |
| Module | [ch. 10](10-program-structure.md#concepts) |
| Module order | [ch. 10](10-program-structure.md#concepts) |
| Momentary layer, toggle, layer-tap, tri-layer | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Narrowing | [ch. 10, Rule 10.8](10-program-structure.md#rule-108-the-programs-keyset-and-its-types) |
| Narrowing pattern | [ch. 10](10-program-structure.md#concepts) |
| Node | [ch. 11](11-concrete-syntax.md#concepts) |
| Normative | [ch. 2](#concepts) |
| Observable behavior | [ch. 1](01-introduction.md#concepts), see also *Observable output* |
| Observable output | [ch. 3](03-domain-model.md#concepts) |
| Observation | [ch. 9](09-standard-library.md#concepts) |
| Outcome | [ch. 5, Rule 5.3](05-behavior-semantics.md#rule-53-waits) |
| Output delivery bound | [ch. 4](04-hardware-layer.md#concepts) |
| Output event | [ch. 3](03-domain-model.md#concepts) |
| Output item | [ch. 3](03-domain-model.md#concepts) |
| Output mapping | [ch. 5](05-behavior-semantics.md#concepts) |
| Own input source | [ch. 5](05-behavior-semantics.md#concepts) |
| Package | [ch. 10](10-program-structure.md#concepts) |
| Pending | [ch. 5](05-behavior-semantics.md#concepts) |
| Performed effects | [ch. 6](06-effects.md#concepts) |
| Physical key | [ch. 3](03-domain-model.md#concepts) |
| Physical time | [ch. 4](04-hardware-layer.md#concepts) |
| Pin reference | [ch. 4](04-hardware-layer.md#concepts) |
| Pins | [ch. 4](04-hardware-layer.md#concepts) |
| Place | [ch. 11](11-concrete-syntax.md#concepts) |
| Plain write | [ch. 6](06-effects.md#concepts) |
| Prelude | [ch. 7, Rule 7.17](07-types-and-static-analysis.md#rule-717-names-and-scopes) |
| Primitive type | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Principle | [ch. 1](01-introduction.md#concepts) |
| Private | [ch. 10](10-program-structure.md#concepts) |
| Production | [ch. 11](11-concrete-syntax.md#concepts) |
| Program | [ch. 10](10-program-structure.md#concepts) |
| Program's keyset | [ch. 10](10-program-structure.md#concepts) |
| Program's types | [ch. 10](10-program-structure.md#concepts) |
| Protocol | [ch. 4](04-hardware-layer.md#concepts) |
| Protocol event | [ch. 4, Rule 4.22](04-hardware-layer.md#rule-422-report-capacity) |
| Pure | [ch. 6](06-effects.md#concepts) |
| Reaction | [ch. 5](05-behavior-semantics.md#concepts) |
| Record | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Remote wakeup | [ch. 4](04-hardware-layer.md#concepts) |
| Replay | [ch. 5](05-behavior-semantics.md#concepts) |
| Report | [ch. 3](03-domain-model.md#concepts) |
| Report capacity | [ch. 4](04-hardware-layer.md#concepts) |
| Reserved word | [ch. 11](11-concrete-syntax.md#concepts) |
| Resident behavior | [ch. 3](03-domain-model.md#concepts) |
| Resolution | [ch. 4](04-hardware-layer.md#concepts) |
| Round-robin matrix | [ch. 4](04-hardware-layer.md#concepts) |
| Run | [ch. 3](03-domain-model.md#concepts) |
| Saturation | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Scan | [ch. 4](04-hardware-layer.md#concepts) |
| Scan method | [ch. 4](04-hardware-layer.md#concepts) |
| Scan period | [ch. 4](04-hardware-layer.md#concepts) |
| Scenario | [ch. 6](06-effects.md#concepts), [ch. 6, Rule 6.13](06-effects.md#rule-613-scenarios) |
| Scoped add | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Scoped write | [ch. 6](06-effects.md#concepts) |
| Semantic time | [ch. 3](03-domain-model.md#concepts) |
| Shadow | [ch. 7, Rule 7.17](07-types-and-static-analysis.md#rule-717-names-and-scopes) |
| Shared state | [ch. 3](03-domain-model.md#concepts) |
| Standard library | [ch. 9](09-standard-library.md#concepts) |
| Step | [ch. 5](05-behavior-semantics.md#concepts) |
| Step time | [ch. 5](05-behavior-semantics.md#concepts) |
| Stuck state | [ch. 7, Rule 7.22](07-types-and-static-analysis.md#rule-722-stuck-states) |
| Suppresses | [ch. 3](03-domain-model.md#concepts) |
| Syntax error | [ch. 11](11-concrete-syntax.md#concepts) |
| Take | [ch. 5](05-behavior-semantics.md#concepts) |
| Tap | [ch. 3](03-domain-model.md#concepts) (a claim made and ended at once), [ch. 5](05-behavior-semantics.md#concepts) (of a behavior; a different term) |
| Term | [ch. 9](09-standard-library.md#concepts) |
| Test block | [ch. 6](06-effects.md#concepts) |
| Test vector | [ch. 2](#concepts) |
| Timer | [ch. 5](05-behavior-semantics.md#concepts) |
| Timeline | [ch. 11](11-concrete-syntax.md#concepts) |
| Timer-paced | [ch. 7, Rule 7.23](07-types-and-static-analysis.md#rule-723-sustained-report-overproduction) |
| Timestamp precision | [ch. 4](04-hardware-layer.md#concepts) |
| Token | [ch. 11](11-concrete-syntax.md#concepts) |
| Transparent | [ch. 8](08-keymaps-and-layers.md#concepts) |
| Trivia | [ch. 11](11-concrete-syntax.md#concepts) |
| Type | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Unreachable | [ch. 7, Rule 7.21](07-types-and-static-analysis.md#rule-721-unreachable-code-ineffective-mappings-and-unused-variables) |
| Unused variable | [ch. 7, Rule 7.21](07-types-and-static-analysis.md#rule-721-unreachable-code-ineffective-mappings-and-unused-variables) |
| Upper name, lower name | [ch. 11](11-concrete-syntax.md#concepts) |
| Used declarations | [ch. 10](10-program-structure.md#concepts) |
| Value semantics | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Verdict | [ch. 9](09-standard-library.md#concepts) |
| Wait | [ch. 5](05-behavior-semantics.md#concepts) |
| Warning name | [ch. 7](07-types-and-static-analysis.md#concepts) |
| Widening | [ch. 10](10-program-structure.md#concepts) |
| Window | [ch. 9](09-standard-library.md#concepts) |
| Wiring | [ch. 4](04-hardware-layer.md#concepts) |

## Decisions and Claude's calls

Decided with the owner:

- **A chapter of its own.** The guides were first written at the end
  of ch. 1; they became ch. 2, and the chapters after it moved up by
  one, so that they come before the chapters they explain and ch. 1
  keeps only the principles. Numbering it ch. 0 was considered, to
  keep every rule's number; the owner chose the usual numbering,
  which no published version yet depends on.
- The guides themselves:
  - **What is normative**: rule statements, the grammar, the tables a
    rule makes part of itself, the library source of ch. 9, and the test
    vectors. A vector that contradicts the rules is a defect; until it
    is fixed, the rule prevails. Readings, Consequences, Examples and
    the other sections are informative. Making vectors informative was
    considered and rejected: vectors are what pin down prose that can be
    read two ways.
  - **One home for notation**: the explanations of the rule and test
    vector formats move from the README, a document for the writers of
    the specification, into this chapter; each chapter's Test vectors
    section keeps only its own defaults.
  - **Outputs in a row were separated by commas**, as in a test block
    line, instead of being joined by "then", and the vectors of every
    chapter were rewritten so. The rows have since become timelines
    (below).
  - **An index of terms**, linking each term to the chapter that defines
    it, without repeating definitions.

Claude's calls:

- *While drafting the guides:*
  - The meanings of *must*, *may*, *error*, *warning* and *left to the
    implementation*.
  - A Concepts entry is informative; where a rule defines the same term,
    the rule's definition is normative.
  - The index marks the two terms spelled the same with different
    meanings (*item* in ch. 5 and ch. 11, *tap* in ch. 3 and ch. 5)
    instead of renaming one of them: in each place they are used, what
    is tapped (a claim or a behavior) or what holds the item (the queue
    or braces) tells them apart.
- *After the fresh-reader review of the guides:*
  - Ch. 5's "How to read the rules" and each chapter's vector defaults
    are normative, since its rules and vectors cannot be read without
    them.
  - The index lists every term set in bold in a Concepts entry, not
    only the first, and *configuration* from ch. 5.
  - Test vectors were aligned with the guide rather than the guide
    widened: a row with two inputs became two rows in the order of
    Rule 4.14, timer rows were marked `(timer)`, and `none` became `—`.
    Words in parentheses, summary rows and timestamps in a cell were
    described in the guide, and ch. 4 explained its contract columns.
  - Grammar blocks in ch. 11 are marked `ebnf`, and its list of reserved
    words `text`, so that TV 11.1's "every other block parses" holds.
  - Rule 10.11's implied `main` and imports apply to every chapter but
    ch. 10 (ch. 11's vectors relied on them); Rule 4.6 states that a
    matrix without diodes is outside the contract, which only its
    consequences said; Rule 4.13's consequences no longer claim that no
    late event is ever dropped, which contradicted Rule 4.19.
- *In the consistency review of the whole specification:*
  - Decided with the owner: the index also lists the terms that rules
    define in bold, linked to the rule, as Principle 1.13 promises; the
    two senses of *deferred* are told apart, like *item* and *tap*.
  - *Claude's calls:* the library source is normative by Rule 9.1, not
    9.3; `mermaid` blocks are named with `text` and `ebnf`; the guide
    listed all of ch. 4's columns and said which parts of a table a test
    block could not state; the map of chapters separates ch. 9's library
    from its examples; host LEDs were written `led(Caps, on)` (Rule 7.3),
    now `led Caps on`.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15), tables wrote the host's choice of protocol as
  `protocol(boot)` and `protocol(report)` (Rule 4.22). A test block
  could not state them, since they change no committed output; a
  timeline writes them `protocol boot` and `protocol report`, in the
  vector notation.
- *Revised for timelines in KDL (#77):* decided with the owner
  (2026-12-19), a dynamic vector's tables become timelines in ` ```kdl `
  blocks, the notation of scenario blocks (Rule 11.21), so that the
  specification, scenarios, the conformance cases and `jobo run` share
  one notation and the conformance runner reads the vectors from the
  specification. Tables were easier to scan in the rendered chapter;
  keeping them would have kept two notations and a check that they
  agree. Words in parentheses become comments, and ranges and
  repetitions are written out. Vectors that a scenario cannot state use
  the vector notation, which every vector can then be read in (decided
  with the owner, 2026-12-19 and 2026-12-20, over leaving ch. 4's
  pending vectors partly in prose).
  - *Claude's calls:* the names of the vector nodes and properties.
    `start` holds the state before the run (a key already closed, no
    host, the protocol); `link` takes a word (`stalls`, `recovers`,
    `lost`, `restored`), and the last message before a stall is the
    stall itself; a link that delays one event is written as the
    event's `arrives=` rather than as a node of its own; a discarded
    arrival is a `physical` child, since it has no timestamp;
    `delivered` without children means nothing is delivered, and
    `gap_from=`/`gap_to=` measure a window from the previous delivery.
  - *Claude's calls, when ch. 4 was converted:* a window's bounds are
    both included, and a gap is measured from the last report of the
    nearest earlier `delivered` node with reports; a `delivered` node
    may also repeat the committed reports to state when they are
    delivered (TV 4.44, each within Rule 4.20's bound of the one
    before); outputs at the start of a run, before any
    input, are the first outputs of the `at 0` node's `expect` (an `at 0`
    with only `expect` when no input comes at 0), since resident
    behaviors are activated at timestamp 0 (Rule 3.10); prose names
    inputs and outputs as nodes (`kb A`, `led Caps on`), so that the
    specification has one notation for them.

## Open questions left

None.
