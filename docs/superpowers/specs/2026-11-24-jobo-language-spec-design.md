# Jobo Language Specification — Design of the Spec Project

Date: 2026-11-24
Status: Draft for owner review

This document designs the *specification* of Jobo, not its compiler. The
deliverable of the project it describes is a written language specification
(domain model, type system, effects, semantics). No compiler code is in scope
yet.

## 1. Intent and why

Jobo is a statically typed programming language specialized for building
keyboard firmware. The owner wants it because:

- They are drawn to languages that bake a domain's concepts into the language
  so that mistakes become static errors (prior art they cite: SATySFi for
  typesetting, Numbat for physical units, Flow's `hook` declarations and
  render types for React).
- QMK, which they like and know reasonably well, has concrete pain points:
  - **Lossy keycode encoding.** Keycodes are 16-bit integers with packed
    fields. `MT(MOD_LCTL, KC_PLUS)` silently taps `=` because `MT` masks the
    tap keycode with `0xFF`; `LM(17, MOD_RALT)` silently activates layer 1
    because `LM` masks the layer with `0xF`. **Jobo removes these limits
    altogether:** any keycode can be a tap or hold action and any layer can
    be used anywhere. That such truncating code becomes inexpressible is a
    consequence, not the goal.
  - **Tap-hold is a zoo of flags.** Permissive Hold, Chordal Hold, Flow Tap,
    Quick Tap, `TAPPING_TERM` etc. are separate knobs. The owner wants one
    unified formulation with tap/hold at the core, and easier-to-understand
    timing tuning.
  - **Per-key policies require hand-written C.** Example the owner wants to
    write declaratively: a Backspace on a tap-hold key should auto-repeat when
    held alone, while other keys resolve to their hold action.
  - **Key Overrides are yet another separate mechanism.** (e.g. Shift +
    Backspace → Delete.) The owner wants them handled uniformly with tap-hold
    and the other behaviors. The concrete abstraction is not drawn yet.
  - **Generated-header black magic.** `QMK_KEYBOARD_H` is generated per
    keyboard, so tooling (LSP) cannot work across multiple keyboards.
  - **This list is not exhaustive.** More pain points may be added at any
    time, including design- and architecture-level limits of ZMK and RMK.
- The plan and the spec chapters (`docs/spec/`) describe pain points
  generically and never name a framework's pitfalls; this section is the
  exception because it records the owner's motivation.
- The owner is new to language implementation (but knows keyboard firmware
  frameworks somewhat) and develops with coding agents.

The specification is therefore also a learning artifact for the owner. Its
target reader is a fluent programmer (the owner is comfortable with
programming) who has not designed or implemented a programming language:
programming knowledge is assumed, programming-language theory is not.

## 2. Goals, non-goals, anti-goals

### Goals (of the language)

- Firmware small enough to run on RP2040 and nRF52840.
- Rich keyboard-specific language features; keyboard vocabulary (keycodes,
  durations, events, layers, tap/hold) as first-class primitives.
- Static typing and an effect system: sending keycodes and other side effects
  are visible in types.
- Memory safety, thread safety, an async runtime, performance, power
  efficiency.
- (Low priority) a compiler small enough to run in the browser, e.g. via WASM.

### Goals (of this spec project)

- A specification precise enough that a compiler can be built from it, and
  that the owner can read and reason about.
- An **MVP** for the first implementation: enough to build firmware with
  basic input for a **small macropad**. *Revised (owner, 2026-12-03):* the
  MVP is a plan for where implementation starts, not part of the language,
  and what matters is the order of the work rather than names for its
  parts. The specification has no MVP subset, tags or chapter; the order
  of implementation, starting with the profile below as refined in
  discussion, is `docs/implementation/order.md`. The items below record
  the original intent.
  - **MVP hardware profile (Claude's call):** a handful of key switches wired
    one key per pin (diode-less, direct pin), one rotary encoder, optionally
    an extra switch and simple LEDs; an RP2040-class board connected over USB
    only. Wireless (nRF52840 + BLE) is not needed for the MVP.
  - **MVP core:** direct-pin scanning, static keymap, encoder rotation mapped
    to keycodes (incl. consumer/media keys).
  - **MVP stretch (owner: "if possible in MVP, definitely in the final
    language"):** layers and tap-hold.
  - *Claude's call:* pointing devices (e.g. trackballs with an optical
    sensor, typically wireless) are outside the MVP because they add pointer
    output, a sensor driver and BLE at once. They are in the full vision, so
    the domain model must leave room for them (motion events in, pointer
    reports out).
- The core (event/time model, types, effects) is designed for the full vision
  (tap-hold policies, layers, combos) from the start, even though the MVP uses
  only a subset. Retrofitting the core later is what we want to avoid.

### Non-goals

- Compiler implementation (for now).
- Jobo compile time, firmware compile time, self-hosting.
- Re-implementing HAL, HID stacks, or drivers.
- RGB / OLED support (out of scope initially).
- Pointing devices in the MVP (in the full vision; see above).
- Programmable scanning (custom scan algorithms written in Jobo).
- Runtime keymap changes (VIA/Vial-style remapping, settings persisted to
  flash). Keymaps are fixed at compile time (owner agreed).
- Generics, closures, unbounded loops (owner agreed; see §4.6).

### Design principles

Adopted after reviewing the owner's earlier design notes (made with another
AI) against this document:

- **Expressiveness and static analyzability together.** Users can write the
  behavior they want naturally, *and* that behavior can be checked
  statically — not only type consistency but also event conflicts and timing
  consistency. These are pursued together, not traded off.
- **Not a configuration language for QMK or ZMK.** Concepts and limitations
  of existing firmware are not carried into the spec; keyboard behavior is
  modeled as an independent system of concepts. (Existing firmware is still
  used as a source of use cases and pain points.)
- **Declarative by default.** Everyday programs declare what keys do (e.g.
  a keymap, or selecting a standard-library policy); procedural detail is
  needed only for custom behavior. Declarations get their meaning by
  desugaring to behaviors (§4.5), so there is one semantics, not a separate
  one for declarations.
- **Predictable (deterministic) semantics.** The same timed input sequence
  always yields the same timed output. Event order, time boundaries, state
  transitions and conflict resolution are defined precisely.
- **Static analysis beyond types.** Type checking and static analysis are
  distinct; dependent types are not a prerequisite. The spec states which
  properties are checked and classifies each finding as
  - an **error** (the program has no meaning),
  - a **warning** (e.g. unreachable behavior), or
  - **resolved by rule** (not a mistake; e.g. tap-hold on A plus a combo on
    A+S is usually intended, and the composition rules decide the outcome).

  Lowering each behavior to a state machine with finitely many control
  states (§4.5) is what makes per-behavior analyses such as reachability
  feasible; whole-program analyses must stay within a stated scope
  (ch. 1, Principle 1.12).

### Anti-goals (would make this a failure even if technically complete)

- Re-creating a flag zoo: a fixed menu of tap-hold modes that grows a new
  flag for each use case.
- Defining features (Mod-Tap, Combo, Tap Dance, One-shot, …) individually
  with pairwise composition rules between them. That needs on the order of N²
  rules. Composition is defined **once**, in the behavior semantics (§4.4).
- Semantics that cannot guarantee bounded memory on an MCU.
- A spec that depends on the build artifact format (native binary vs WASM on
  WAMR vs other).
- A spec the owner cannot follow.

## 3. Constraints

- Targets: RP2040, nRF52840 class MCUs.
- Builds on existing low-level foundations (e.g. Rust's Embassy/RMK are
  candidates); Jobo does not re-implement them. Which foundation is chosen is
  an implementation question and must not leak into the spec.
- Build artifact format is an **open question** (single native binary, WASM
  on WAMR, or something else). The spec defines only observable behavior.
- Documentation committed to the repo is written in English, with
  American spelling (owner, in the review of ch. 3).

## 4. Decisions made with the owner

### 4.1 Two-layer program structure

A Jobo program has two layers with different natures:

1. **Hardware layer: typed declarations, pure data.** No computation, time, or
   effects. Describes MCU, scan method and pins, debounce, physical layout,
   encoders, split halves. The compiler *checks* it and *hands the values to*
   the existing runtime's implementation. `scanner` is a type of declared
   value, not something users program.
2. **Behavior layer: the only part with program semantics.** Keymaps, layers,
   tap-hold, combos, macros. Types, effects, and time live here.

The compiler is responsible for: checking the hardware layer, defining and
checking the behavior layer, checking consistency between them (e.g. keymap
arity matches layout), and generating firmware. It is not responsible for scan
algorithms, HID stacks, or drivers.

Placement of borderline features (proposed by Claude, not objected to by the
owner):

| Feature | Placement |
|---|---|
| Debounce | Hardware-layer parameter |
| Rotary encoder | Declared in hardware layer; rotation arrives as events in the behavior layer |
| Split-keyboard link | Declared in hardware layer; behavior layer sees one keyboard |
| RGB / OLED | Out of scope initially |

### 4.2 Scan methods

Scanning is chosen from a fixed set of methods with parameters. The set,
as settled in ch. 4: **direct pin** (one key per pin; used by the MVP
target); **matrix** with diodes, whose diode direction may be per
key (the duplex matrix, 2rc keys); and the **round-robin matrix**
("二乗マトリクス", n pins for up to n(n−1) keys), which is the same circuit
as what keyboard builders call Charlieplexing, with an optional interrupt
pin as its low-power variant. Each method has static validity rules in the
spec (e.g. diode requirements, no pin used twice, pins exist on the MCU).

Low-power scanning may pause or thin out scanning. Therefore the spec must
state a **layer-boundary contract**: what the behavior layer may assume about
event timestamps (precision) and delivery latency. Tap-hold timing semantics
depend on this.

Implementing scanners that the chosen foundation lacks is runtime-library
work, outside the spec.

### 4.3 Observable semantics

The meaning of a program is the timed sequence of HID reports (and other
externally observable outputs) produced in response to a timed sequence of
input events (key press/release, encoder steps). Both are observed at the
boundary between the hardware layer and the behavior layer; how input
events relate to physical key movement, and how committed outputs relate
to what reaches the host, is bounded by the layer-boundary contract
(§4.2). How a backend realizes this is free.

*Claude's calls on the vocabulary:*

- Outputs: keyboard reports and consumer (media) reports are in scope;
  pointer reports are in the full vision but not the MVP.
- The report capacity (e.g. six host keys under the boot protocol) is
  declared with the host connection and affects only delivery; ch. 4
  fixes which items are delivered when a report exceeds it.
- Host-to-device inputs (Caps Lock/LED state, USB suspend/resume, later BLE
  connection changes) are modeled as input events too.

### 4.4 Behavior model: a key's behavior is a process, not a value

Established from the owner's Backspace example:

- Whether a press is a tap or a hold depends not only on duration but also on
  other events during the press (e.g. another key pressed).
- The outcome is not necessarily binary (e.g. a third outcome "auto-repeat").
- Decisions can change over time: owner's current preference is that if
  Backspace is auto-repeating and another key is pressed, repeating stops and
  the key acts as Shift from then on. The owner is not certain this covers
  every use case — hence the next point.
- **Resolution policies are user-writable.** Common policies (Permissive Hold,
  Chordal Hold, Flow Tap equivalents, etc.) are provided as a standard library
  written in Jobo itself. Users normally select them declaratively; only
  special cases (like the Backspace one) are written by hand.
- **Pending vs committed.** The semantics distinguish
  - *pending*: undecided; other events may be buffered and interpreted after
    resolution (as existing firmware does internally);
  - *committed*: output already sent. HID output cannot be retracted. "Changing
    a decision" means changing future behavior only.
- **One composition mechanism.** When several behaviors are pending at once
  (tap-hold on A, a combo on A+S, …), a single set of rules decides how events
  are delivered, buffered, committed and canceled. Priority, commit timing,
  buffering, cancellation conditions and simultaneously satisfied conditions
  are all answered there, not per feature. Features are standard-library
  behaviors on top of it.

Reference behavior for the Backspace key (hold = Shift). Revised in ch. 5:
this is a check that the language can express decisions that depend on
other keys, have more than two outcomes and change after output is
committed, not the owner's own configuration (which is tap Backspace,
hold Ctrl, with a quick tap; ch. 5, TV 5.13). "Auto-repeat" here means
keeping Backspace claimed so that the host repeats it.

```
press ─┬─ release (short)                       → tap Backspace once
       ├─ another key pressed while held        → act as Shift
       └─ no other key within timeout           → commit to auto-repeat Backspace
                └─ another key pressed later    → stop repeat, act as Shift
other tap-hold keys:
press ─┬─ release (short)                       → tap keycode
       └─ otherwise                             → hold keycode
```

### 4.5 Surface style: sequential code with `await`, lowered to state machines

Users write behaviors as sequential code that awaits events and timeouts;
waiting, emitting, and buffering are effects visible in types. The language is
restricted (e.g. no unbounded recursion, bounded buffering) so that every
behavior lowers to a state machine with finitely many control states and
data (timer deadlines, counters) of compile-time size (ch. 1,
Principle 1.11). The spec defines the meaning of
the sequential surface in terms of that state-machine semantics. (Analogy: Rust
`async fn` lowered to state machines.) Small-step operational semantics
(execution as a sequence of state transitions) is the first candidate for
writing this down, as it fits the state-machine foundation.

Declarative forms (e.g. `layer Base { A -> B }`) are shorthand that desugar to
behaviors. Event-handler / callback style (e.g. `on hold(A, 200ms) { … }`) is
**not** adopted: it splits one timeline across several handlers, the same
weakness as approach A.

Illustrative only. Concrete syntax (spelling, keywords, punctuation) is
deliberately *not* decided at this stage; it is settled last, in ch. 11,
after the structure and meaning of programs are fixed:

```
behavior bspc_shift() {
  match await {
    release(self) => tap Bspc
    press(other)  => become LShift
    after(200ms)  => {
      claim Bspc                     // the host repeats it
      match await {
        press(other)  => { end Bspc; become LShift }
        release(self) => end Bspc
      }
    }
  }
}
```

### 4.6 Size of the core language

Jobo is a small core, not a general-purpose language and not a closed DSL:

- **In:** user-defined functions with parameters; enums and records;
  behaviors as values (so policies can take tap/hold keycodes, timeouts, or
  other behaviors as arguments); **pattern matching with exhaustiveness
  checking** (owner proposed, Claude agreed). Pattern matching is how a
  behavior branches on which awaited event arrived and how enums and records
  are taken apart; exhaustiveness checking makes "an event case was
  forgotten" a static error.
- **Out (owner agreed):** generics; closures (functions capturing variables
  from their surroundings); unbounded loops; unbounded recursion. A loop
  whose every pass waits for an event or a timer (e.g. auto-repeat until
  release) is not unbounded in this sense (ch. 1, Principle 1.11).
- All configuration a policy needs is passed as explicit arguments, e.g.
  `key(0) = tap_or_hold(tap: Bspc, hold: LShift, term: 200ms)`. Because
  keymaps are fixed at compile time, every behavior value and its arguments
  are known at compile time, so no dynamic allocation is needed. This
  supports the bounded-memory guarantee.

### 4.7 No foreign-function escape hatch (for now) — Claude's call

User programs cannot call Rust/C. Foundation-dependent features (bootloader
jump, reset, later BLE profile switching) are defined as built-in vocabulary
with declared effects. Whether an escape hatch is ever needed stays open
(§8).

### 4.8 Rigor of the specification — Claude's call

Each chapter has prose rules, each with its consequences and, where the
target reader needs one, a plain-English reading; examples, negative
examples, and **conformance test vectors**: tables of timed input events and
the expected timed outputs (or the expected static error). These double as
future compiler tests. No proof assistant or model checker.

## 5. Approaches considered for the behavior model

| Approach | Trade-off | Outcome |
|---|---|---|
| A. Declared state machines | Easiest to check statically (exhaustiveness, bounded memory) and to formalize; but sequential logic is fragmented across states, and states multiply when combined with layers/combos | Kept as the **semantic foundation** |
| B. Sequential coroutines with effects (`await`) | Reads like the timeline; matches the effect-system and async-runtime goals; but requires precise rules for how events are delivered to multiple concurrently waiting behaviors | **Chosen by the owner** as the surface |
| C. Stream / FRP combinators | Declarative and compositional; but pending vs committed is awkward to express and bounded memory is hard to guarantee | Rejected |
| D. Event handlers / callbacks (`on hold(A, 200ms) { … }`) | Familiar and terse; but fragments one timeline across handlers like A, without A's analyzability | Rejected (raised in the owner's earlier notes) |
| E. Individual features with pairwise composition rules | Each feature is simple to state alone; but rules grow ~N² and recreate the flag zoo | Rejected in favor of one composition mechanism |

## 6. Proposed structure of the specification (Claude's call)

Location: `docs/spec/` in this repository, Markdown, one file per chapter.
Each chapter contains: informal explanation for the owner, precise rules
(typing rules / semantics in semi-formal notation with plain-English
reading), examples, and **negative examples** (programs that must be
rejected). Pain points from §1 are covered by examples and test vectors
without naming any framework. ~~Chapters mark which parts are in the MVP
subset.~~ (Revised: the MVP is planned outside the specification; see §2.)

Chapters are numbered in reading order; dynamic semantics comes before
static semantics (types), because the behavior is what represents the
domain, and types exist to rule out wrong behavior (owner's decision).

1. Introduction and design principles
2. Notation and reading guide: which parts are normative, how rules and
   test vectors are read, reading paths, and an index of terms. *Revised
   (owner, 2026-12-07):* first written as part of ch. 1, then made a
   chapter of its own; chapters 2–10 became 3–11.
3. Domain model: the vocabulary before any syntax — physical keys vs
   output items and key intents (input positions are never identified
   with output codes), events, claims and derived reports, time/durations,
   declared shared state (layers are built on it, not core), keymaps,
   activations. There is no core notion of "action": what a key does is a
   behavior.
4. Hardware layer: declarations, scan methods and their validity rules,
   encoders, split, the layer-boundary contract (§4.2)
5. Behavior semantics (dynamic semantics): processes, `await`, pending vs
   committed, the single composition mechanism (delivery, buffering, commit,
   cancellation among concurrent behaviors), time boundaries, lowering to
   state machines with finitely many control states and the restrictions
   that guarantee it. Starts with a
   gentle primer on reading small-step rules. Effects are used informally
   here and pinned down in ch. 6.
6. Effects: catalog (emit, wait/await, buffer, repeat, layer changes, …) and
   how they appear in types (e.g. a notation like `~tx -> unit` from the
   owner's notes is one direction)
7. Types, core language and static analysis: primitive types (output
   items and key intents, `duration`, `event`, `scanner`, `int`, `bool`, …),
   output items and state values that keep their full identity everywhere
   (no width limits),
   functions, enums,
   records, pattern matching, behaviors as values, name resolution,
   compile-time evaluation (§4.6); plus static checks beyond types (conflicts,
   timing consistency, reachability) and their error / warning /
   resolved-by-rule classification
8. Keymaps and layers
9. Standard library, written in Jobo: tap-hold resolution policies
   (Permissive Hold etc.), Key Override, Combo, Tap Dance, One-shot, Leader
   and Auto Shift equivalents, plus the Backspace example
10. Program structure and modules (including how multiple keyboards share code
   without generated headers)
11. Concrete syntax (grammar)
- ~~MVP subset summary (hardware profile; core and stretch)~~ Dropped:
    the order of implementation is planned in
    `docs/implementation/order.md`.

Abstract syntax and semantics come before concrete syntax; syntax in early
chapters is illustrative.

## 7. Process

Chapters are drafted one at a time, each preceded by a discussion with the
owner of the open questions it touches (§8). The owner approves each chapter.
Suggested order: 1 (principles) → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11 → 2 (notation and reading guide). (The MVP-subset chapter, once planned after the concrete syntax, was dropped after the standard library was drafted; see §2.)

Three principles drive the order: **write what is referred to before what
refers to it**, **settle meaning before spelling**, and **settle what the
program does before what the type system rules out**.

| Step | Chapter | Why here |
|---|---|---|
| 0 | 1 Introduction: purpose and design principles | Fixed first so every later chapter can be checked against them (owner's request). Changing a principle later is an explicit, owner-approved revision of ch. 1, never a silent deviation. |
| 1 | 3 Domain model | The vocabulary (keys, events, time, keycodes, layers) used by every other chapter. Involves no syntax, so it is the easiest for the owner (strong in keyboards, new to language implementation) to discuss. Deciding what a keycode is (e.g. is `+` a key of its own, or Shift with `=`?) shapes the type design in ch. 7. |
| 2 | 4 Hardware layer | Pure data, the simplest part, expressible with ch. 3's vocabulary alone. A low-stakes place to try out the format of rules and test vectors. Also fixes the layer-boundary contract (timestamp precision, latency) that ch. 5 relies on, and contains much of the MVP core. |
| 3 | 5 Behavior semantics | The heart of the language and what represents the domain. Discussed through concrete timelines and test vectors ("press, another key 150 ms later, release — what is sent?"), which is keyboard territory where the owner is strong. Effects are used informally. |
| 4 | 6 Effects | Pins down the catalog of what behaviors did in ch. 5 (emit, wait, buffer, …) and how it shows in types. |
| 5 | 7 Types, core language, static analysis | The most programming-language-heavy chapter; easier once it is clear what the types must protect. Classifies static findings into error / warning / resolved by rule. |
| 6 | 8 Keymaps and layers | A keymap assigns behaviors to physical positions, and layer changes interact with pending behaviors, so it sits on top of ch. 5–7. |
| 7 | 9 Standard library | Writes Permissive Hold, Key Override, Combo, Tap Dance, One-shot, Leader, Auto Shift equivalents in Jobo itself. Doubles as the **expressiveness check of ch. 5–8**: anything that cannot be written sends us back to fix earlier chapters. |
| 8 | ~~MVP summary~~ (dropped) | Selects the MVP subset once the semantic chapters (3–9) exist. Placed before the program-structure and concrete-syntax chapters so those can prioritize what the MVP needs. This placement is the least strongly motivated; putting it after ch. 11 would also work. |
| 9 | 10 Program structure and modules | How programs are organized across files and keyboards. Can only be designed once the kinds of declarations are known (hardware, behaviors, keymaps, libraries). Not part of the semantic core, so it can wait. |
| 10 | 11 Concrete syntax | Spelling is decided after every construct exists (see §4.5). |
| 11 | 2 Notation and reading guide | Completed last, once every notation used in the spec is known. First drafted as part of ch. 1. |

The order is the order of **first drafts**, not a one-way pipeline. Going
back and forth is expected, especially among ch. 5–7 (semantics, effects,
types) and when ch. 9 reveals gaps in earlier chapters.

The owner's earlier notes proposed a separate final "formal specification"
step. This is **not** adopted: vague rules hide contradictions, so each
chapter is precise when drafted (§4.8).

## 8. Open questions (to be settled with the owner while drafting)

Questions whose answer changes the spec, grouped by the chapter that settles
them:

- ~~**Domain model (ch. 3):** what exactly a "keycode" is; the structure
  and scope of state and how layers relate to it; how actions relate to
  effects; units, precision and comparison rules of durations.~~ Settled
  in `docs/spec/03-domain-model.md` (key intents with added and
  suppressed modifiers; per-activation claims and derived reports; layers as declared
  state; no core actions; microsecond semantic time with durations only).
- ~~**Hardware layer (ch. 4):** exact timestamp-precision / latency
  contract; how encoder steps are modeled as events; how extra switches
  and simple LEDs in the MVP profile are treated.~~ Settled in
  `docs/spec/04-hardware-layer.md` (keys identified by name only;
  timestamps of the physical movement, independent of debounce; compiler-
  reported precision and delivery bounds; same-timestamp order; ordered,
  unmerged report delivery; indicators bound to state).
- ~~**Behavior semantics (ch. 5):** event delivery order and priority when
  several behaviors are waiting (e.g. two tap-hold keys pressed together,
  rolls); what happens to buffered events when a decision is made; buffer size
  bounds and what happens on overflow; ordering of events with the same
  timestamp; time-boundary cases (from the owner's notes): when timing
  starts, whether a hold is established exactly at the timeout, what a
  release exactly at the timeout means, what release after an established
  hold does (e.g. to a layer), and whether other keys affect the decision.~~
  Settled in `docs/spec/05-behavior-semantics.md` (one activation queue
  ordered by start; take, defer or pass; replay with original
  timestamps; declared deferral capacity with `full`; one activation
  per input source; events before timers at one timestamp; `become` as of
  the key's press).
- ~~**Effects (ch. 6):** the full effect catalog; whether user-defined effects
  exist.~~ Settled in `docs/spec/06-effects.md` (six kinds: `await`,
  `claim`, `reads`, `writes`, `host`, `system`; no user-defined effects;
  types show kinds, not variables; behavior parameters named in effect
  lists; scoped writes; no clock values; `bootloader` and `reset`).
- ~~**Types and static analysis (ch. 7):** the form of the type system and the
  scope of type inference; which conflict, timing and state-transition
  properties are guaranteed statically, which are warnings, and how
  properties that depend on runtime input are treated.~~ Settled in
  `docs/spec/07-types-and-static-analysis.md` (value semantics; nominal
  types, no subtyping, a fixed table of coercions; inference with
  written signatures on exported declarations; one saturating `Int`;
  durations up to 2⁶³ − 1 µs, clamped; `Set` and `Option`, no lists;
  function values known at compile time, no closures; an analysis
  catalog with named warnings, `expect` annotations and promotion).
- ~~**Layers (ch. 8):** layer model (stack vs set, momentary/toggle/default),
  interaction of layer changes with pending behaviors.~~ Settled in
  `docs/spec/08-keymaps-and-layers.md` (a set of layers held by scoped
  adds; priority by position in a layer chain; layer blocks as
  exhaustive `match`es with `none` for transparency; a fixed base; no
  conditional layers or combo declarations yet; layer behaviors as user
  code; grids in the shape of a layout; layer changes act only through
  the keymap at press time).
- ~~**Timing tuning (ch. 5–9):** how timeouts like `TAPPING_TERM` are expressed
  so they are easier to understand and tune (per key, per policy, units via
  `duration`).~~ Settled in `docs/spec/09-standard-library.md` (every
  duration is an argument; no defaults; constants, functions and grids
  share values; the meaning of a term is one `after` in `tap_or_hold`).
- ~~**Combos (ch. 5, 9):** how they interact with tap-hold buffering (they are
  in the full vision as a standard-library behavior). Ch. 5 settles the
  interaction: a combo is a behavior nested around the key's own
  behavior; the library behavior is ch. 9's. Ch. 8 has no combo
  declaration in this revision: combos are written as behaviors.~~
  Settled in `docs/spec/09-standard-library.md`: a combo is a check of
  expressiveness in the Examples, not a library behavior; its result
  ends when any member is released; for three or more keys its window
  applies between consecutive presses (a timeout from the key's press is
  an open question).
- ~~**Key Overrides (ch. 5, 9):** how they fit the behavior model. Unlike
  tap-hold they depend mainly on *which other keys/modifiers are currently
  held* rather than on timing, so the model must let a behavior observe
  that state (and decide what happens to the overridden modifier in the
  output). Ch. 5 settles the mechanism: output mappings rewrite the claims
  before reports are computed (Rule 5.16).~~ Settled in
  `docs/spec/09-standard-library.md`: judged continuously, written with
  the helper `override`, which suppresses the triggering modifiers; Rule
  5.16 is revised so that a replacement that differs from its claim
  moves to the end of the list, so the triggering modifiers stay
  suppressed even when pressed after the key.
- **Runtime errors (ch. 5–7):** a *language* question, because whether a
  program can fail at runtime and what is then observable are part of its
  meaning. Claude's recommendation: aim for no runtime errors in user code
  (bounded buffers, compile-time keymaps and defined arithmetic make most
  failure sources static); environmental happenings (USB disconnect,
  suspend) are input events, not errors. Any failure that remains is an
  effect, so it is visible in types. The implementation only chooses the
  recovery mechanism within what the spec allows (e.g. reset vs. halt).
  Settled in ch. 7: user code has no run-time errors (saturating
  arithmetic, compile-time divisors, no indexing); hardware faults end
  the run, as power loss does.
- **Language vs implementation boundary (ch. 6–7):** the user-visible part
  of each of these is decided in the spec; the mechanism is left to the
  implementation.
  - *Type inference:* the spec defines which programs are well-typed and
    where annotations are required. The algorithm (HM-based, bidirectional,
    …) is the implementation's; with no generics, local or bidirectional
    inference is likely enough. The owner wants room to add generics later,
    so the type system should not preclude extending to HM-style inference.
    Settled in ch. 7 (Rule 7.6): types are inferred except on exported
    declarations; a type the body does not determine is an error, which
    generics can later relax.
  - *Memory management:* the spec fixes a memory bound known at compile
    time (ch. 1, Principle 1.11); no program the compiler accepts runs out
    of memory. Value semantics (§4.6) is the starting point, not yet
    settled. How memory is managed within that bound
    (static allocation, shared pools, reference counting such as
    Perceus, …) is the implementation's. Whether aliasing or mutation is
    visible is a spec decision. The owner wants to weigh the pros and
    cons of copy semantics carefully when ch. 7 is drafted, and wants to
    keep open the option of relaxing the compile-time bound in favor of
    a microcontroller-friendly garbage collector or reference counting;
    that would require defining running out of memory as an observable
    run-time effect. Settled in ch. 7 (Rule 7.5): value semantics, no
    references, copies may be elided; relaxing the bound later means
    adding values sized at run time.
  - *Effects:* whether users can write effect handlers (algebraic effects
    with handlers) or only annotate effects is a language feature, decided in
    ch. 6 (settled: annotations only, no handlers). Handlers would also let tests replace time and output (see
    "Toolchain"). How effects are compiled is the implementation's.
- **Toolchain (ch. 5, 6, 10, 11):** test runner, formatter and LSP are
  *implemented* after the MVP, but some language decisions must anticipate
  them:
  - *Test:* whether tests are a language construct (e.g. a `test` block of
    timed inputs and expected outputs, the same shape as the spec's test
    vectors), needing simulated time and replaceable output. Settled in
    ch. 6 (Rule 6.12): test blocks, not in the MVP.
  - *Format:* the grammar should admit one canonical layout and keep
    comments attached to syntax nodes (ch. 11). Settled in ch. 11
    (Rules 11.3, 11.7, and the formatting guide in `docs/style/`): comments attach to
    tokens and declarations by rule, line breaks mean nothing, and the
    canonical layout is a guide, not a language rule.
  - *LSP:* the module system must let tools resolve every name without
    build-time generation (ch. 10; settled in Rules 10.1–10.5: a file is a
    module, every import is written in the module that uses it, and the
    package description holds no settings); the grammar should allow
    error recovery for editing (ch. 11; settled in Rule 11.22: every
    item ends with `;` and every group is closed by a bracket).
- ~~**Grammar formalism (ch. 11):** EBNF, PEG, or another method, weighed
  against ambiguity, readability for the owner, and fit with parser and
  editor tooling.~~ Settled in `docs/spec/11-concrete-syntax.md` (W3C-style
  EBNF with a reading per group of productions; braces and semicolons,
  no meaning in line breaks; case distinguishes values from variables;
  `#{…}` sets; `involves` effect lists).
- ~~**Modules (ch. 10):** how keyboards, keymaps and shared libraries are
  organized.~~ Settled in `docs/spec/10-program-structure.md` (a file is
  a module; explicit imports and exports, no glob imports, no cycles; an
  entry module declares `main`, a description of the firmware naming
  hardware, board, keymap and settings; keysets separate what the
  behavior layer sees from wiring, and extend one base; explicit keyset
  types with narrowing; residents in any module, in dependency order;
  the standard library imported like any package; one language version
  until stable; tests anywhere, scenarios on a keyset).
- **Build artifact format:** remains open; spec must stay independent of it.
- **Host state beyond HID LEDs (later revision):** the standard HID LED
  report does not carry some host state a keymap may depend on, such as
  whether the host's input method (IME) is in Japanese input. A
  companion program on the host could send such state in a
  vendor-defined report; the question is whether the language receives
  it as host events, so that behaviors react to it exactly as they react
  to LED events. Motivating case: a key that types the long-vowel mark
  only while Japanese input is on, which today needs a host-side daemon
  or a remapping in the IME. When the keyboard itself switches the input
  method with keys that set it absolutely (rather than toggle it), the
  keyboard can track the state without help from the host, using the
  mechanisms planned for ch. 5 (observing what is output, and a mapping
  from outputs to reports); only changes made on the host need the new
  host events.
- **Escape hatch to Rust/C:** none for now (§4.7); revisit if built-in
  vocabulary proves insufficient.

## 9. Left to the builder (spec writer)

- Exact formal notation (e.g. inference rules vs tables; small-step
  operational semantics is the first candidate for ch. 5), as long as each
  rule has its consequences, and each rule in formal notation a
  plain-English reading.
- Illustrative syntax in examples before ch. 11 settles the grammar.
- Chapter file names and internal organization.
