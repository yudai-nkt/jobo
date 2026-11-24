# Jobo Language Specification — Design of the Spec Project

Date: 2026-11-24
Status: Draft for owner review

This document designs the *specification* of Jobo, not its compiler. The
deliverable of the project it describes is a written language specification
(domain model, type system, effects, semantics). No compiler code is in scope
yet.

## 1. Intent and why

Jobo is a statically typed programming language specialised for building
keyboard firmware. The owner wants it because:

- They are drawn to languages that bake a domain's concepts into the language
  so that mistakes become static errors (prior art they cite: SATySFi for
  typesetting, Numbat for physical units, Flow's `hook` declarations and
  render types for React).
- QMK, which they like and know reasonably well, has concrete pain points:
  - **Lossy keycode encoding.** Keycodes are 16-bit integers with packed
    fields. `MT(MOD_LCTL, KC_PLUS)` silently taps `=` because `MT` masks the
    tap keycode with `0xFF`; `LM(17, MOD_RALT)` silently activates layer 1
    because `LM` masks the layer with `0xF`. These must be static errors.
  - **Tap-hold is a zoo of flags.** Permissive Hold, Chordal Hold, Flow Tap,
    Quick Tap, `TAPPING_TERM` etc. are separate knobs. The owner wants one
    unified formulation with tap/hold at the core, and easier-to-understand
    timing tuning.
  - **Per-key policies require hand-written C.** Example the owner wants to
    write declaratively: a Backspace on a tap-hold key should auto-repeat when
    held alone, while other keys resolve to their hold action.
  - **Key Overrides are yet another separate mechanism.** (e.g. Shift +
    Backspace → Delete.) The owner wants them handled uniformly with tap-hold
    and the other behaviours. The concrete abstraction is not drawn yet.
  - **Generated-header black magic.** `QMK_KEYBOARD_H` is generated per
    keyboard, so tooling (LSP) cannot work across multiple keyboards.
  - **This list is not exhaustive.** More pain points may be added at any
    time.
- The owner is new to language implementation (but knows keyboard firmware
  frameworks somewhat) and develops with coding agents.

The specification is therefore also a learning artefact for the owner: it must
be readable by them, not only by language experts.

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
- An explicitly marked **MVP subset**: enough to build firmware with basic
  input for a **small macropad**. The concrete MVP board is not fixed, so the
  spec describes the MVP by a hardware profile instead of a product. If the
  board finally chosen falls outside this profile, the profile is adjusted.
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

### Anti-goals (would make this a failure even if technically complete)

- Re-creating QMK's flag zoo: a fixed menu of tap-hold modes that grows a new
  flag for each use case.
- Semantics that cannot guarantee bounded memory on an MCU.
- A spec that depends on the build artefact format (native binary vs WASM on
  WAMR vs other).
- A spec the owner cannot follow.

## 3. Constraints

- Targets: RP2040, nRF52840 class MCUs.
- Builds on existing low-level foundations (e.g. Rust's Embassy/RMK are
  candidates); Jobo does not re-implement them. Which foundation is chosen is
  an implementation question and must not leak into the spec.
- Build artefact format is an **open question** (single native binary, WASM
  on WAMR, or something else). The spec defines only observable behaviour.
- Documentation committed to the repo is written in English.

## 4. Decisions made with the owner

### 4.1 Two-layer program structure

A Jobo program has two layers with different natures:

1. **Hardware layer: typed declarations, pure data.** No computation, time, or
   effects. Describes MCU, scan method and pins, debounce, physical layout,
   encoders, split halves. The compiler *checks* it and *hands the values to*
   the existing runtime's implementation. `scanner` is a type of declared
   value, not something users program.
2. **Behaviour layer: the only part with program semantics.** Keymaps, layers,
   tap-hold, combos, macros. Types, effects, and time live here.

The compiler is responsible for: checking the hardware layer, defining and
checking the behaviour layer, checking consistency between them (e.g. keymap
arity matches layout), and generating firmware. It is not responsible for scan
algorithms, HID stacks, or drivers.

Placement of borderline features (proposed by Claude, not objected to by the
owner):

| Feature | Placement |
|---|---|
| Debounce | Hardware-layer parameter |
| Rotary encoder | Declared in hardware layer; rotation arrives as events in the behaviour layer |
| Split-keyboard link | Declared in hardware layer; behaviour layer sees one keyboard |
| RGB / OLED | Out of scope initially |

### 4.2 Scan methods

Scanning is chosen from a fixed set of methods with parameters. The required
set: **direct pin** (one key per pin; required by the MVP hardware profile),
ordinary diode matrix, "二乗マトリクス" (round-robin style matrix using
n pins for up to n(n−1) keys; includes a low-power variant), and
Charlieplexing. Each method has static validity rules in the spec (e.g. key
count bound by pin count, diode requirements, no pin used twice, pins exist on
the MCU).

Low-power scanning may pause or thin out scanning. Therefore the spec must
state a **layer-boundary contract**: what the behaviour layer may assume about
event timestamps (precision) and delivery latency. Tap-hold timing semantics
depend on this.

Implementing scanners that the chosen foundation lacks is runtime-library
work, outside the spec.

### 4.3 Observable semantics

The meaning of a program is the timed sequence of HID reports (and other
externally observable outputs) produced in response to a timed sequence of
physical input events (key press/release, encoder steps). How a backend
realises this is free.

*Claude's calls on the vocabulary:*

- Outputs: keyboard reports and consumer (media) reports are in scope;
  pointer reports are in the full vision but not the MVP.
- 6KRO vs NKRO is a backend choice, not a language concern.
- Host-to-device inputs (Caps Lock/LED state, USB suspend/resume, later BLE
  connection changes) are modelled as input events too.

### 4.4 Behaviour model: a key's behaviour is a process, not a value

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
    resolution (as QMK does internally);
  - *committed*: output already sent. HID output cannot be retracted. "Changing
    a decision" means changing future behaviour only.

Reference behaviour for the Backspace key (hold = Shift):

```
press ─┬─ release (short)                       → tap Backspace once
       ├─ another key pressed while held        → act as Shift
       └─ no other key within timeout           → commit to auto-repeat Backspace
                └─ another key pressed later    → stop repeat, act as Shift
other tap-hold keys:
press ─┬─ release (short)                       → tap keycode
       └─ otherwise                             → hold keycode
```

### 4.5 Surface style: sequential code with `await`, lowered to finite state machines

Users write behaviours as sequential code that awaits events and timeouts;
waiting, emitting, and buffering are effects visible in types. The language is
restricted (e.g. no unbounded recursion, bounded buffering) so that every
behaviour lowers to a finite state machine. The spec defines the meaning of
the sequential surface in terms of that state-machine semantics. (Analogy: Rust
`async fn` lowered to state machines.)

Illustrative only. Concrete syntax (spelling, keywords, punctuation) is
deliberately *not* decided at this stage; it is settled last, in ch. 10,
after the structure and meaning of programs are fixed:

```
behavior bspc_shift(k) {
  match await first_of(release(k), other_press(), after(200ms)) {
    release     => emit tap(Bspc)
    other_press => hold(LShift) until release(k)
    timeout     => match await first_of(release(k), other_press()) while repeat(Bspc) {
                     other_press => hold(LShift) until release(k)
                     release     => ()
                   }
  }
}
```

### 4.6 Size of the core language

Jobo is a small core, not a general-purpose language and not a closed DSL:

- **In:** user-defined functions with parameters; enums and records;
  behaviours as values (so policies can take tap/hold keycodes, timeouts, or
  other behaviours as arguments); **pattern matching with exhaustiveness
  checking** (owner proposed, Claude agreed). Pattern matching is how a
  behaviour branches on which awaited event arrived and how enums and records
  are taken apart; exhaustiveness checking makes "an event case was
  forgotten" a static error.
- **Out (owner agreed):** generics; closures (functions capturing variables
  from their surroundings); unbounded loops; unbounded recursion.
- All configuration a policy needs is passed as explicit arguments, e.g.
  `key(0) = tap_or_hold(tap: Bspc, hold: LShift, term: 200ms)`. Because
  keymaps are fixed at compile time, every behaviour value and its arguments
  are known at compile time, so no dynamic allocation is needed. This
  supports the bounded-memory guarantee.

### 4.7 No foreign-function escape hatch (for now) — Claude's call

User programs cannot call Rust/C. Foundation-dependent features (bootloader
jump, reset, later BLE profile switching) are defined as built-in vocabulary
with declared effects. Whether an escape hatch is ever needed stays open
(§8).

### 4.8 Rigour of the specification — Claude's call

Each chapter has prose rules with plain-English readings, examples, negative
examples, and **conformance test vectors**: tables of timed input events and
the expected timed outputs (or the expected static error). These double as
future compiler tests. No proof assistant or model checker.

## 5. Approaches considered for the behaviour model

| Approach | Trade-off | Outcome |
|---|---|---|
| A. Declared state machines | Easiest to check statically (exhaustiveness, bounded memory) and to formalise; but sequential logic is fragmented across states, and states multiply when combined with layers/combos | Kept as the **semantic foundation** |
| B. Sequential coroutines with effects (`await`) | Reads like the timeline; matches the effect-system and async-runtime goals; but requires precise rules for how events are delivered to multiple concurrently waiting behaviours | **Chosen by the owner** as the surface |
| C. Stream / FRP combinators | Declarative and compositional; but pending vs committed is awkward to express and bounded memory is hard to guarantee | Rejected |

## 6. Proposed structure of the specification (Claude's call)

Location: `docs/spec/` in this repository, Markdown, one file per chapter.
Each chapter contains: informal explanation for the owner, precise rules
(typing rules / semantics in semi-formal notation with plain-English
reading), examples, and **negative examples** (programs that must be
rejected, including the QMK pitfalls from §1). Chapters mark which parts are
in the MVP subset.

1. Introduction, design principles, notation guide (how to read the rules)
2. Domain model: keys, positions, events, time, keycodes, layers, reports —
   the vocabulary before any syntax
3. Hardware layer: declarations, scan methods and their validity rules,
   encoders, split, the layer-boundary contract (§4.2)
4. Types and core language: primitive types (`keycode`, `duration`,
   `event`, `layer`, `scanner`, `int`, `bool`, …), keycode typing that makes
   `MT`/`LM`-style truncation impossible, functions, enums, records,
   behaviours as values, name resolution, compile-time evaluation (§4.6)
5. Effects: catalogue (emit, wait/await, buffer, repeat, layer changes, …) and
   how they appear in types
6. Behaviour layer semantics: processes, `await`, pending vs committed,
   buffering, event delivery among concurrent behaviours, lowering to finite
   state machines and the restrictions that guarantee it
7. Keymaps and layers
8. Standard library of resolution policies, written in Jobo (Permissive Hold
   etc., Key Override equivalents), plus the Backspace example
9. Program structure and modules (including how multiple keyboards share code
   without generated headers)
10. Concrete syntax (grammar)
11. MVP subset summary (hardware profile; core and stretch)

Abstract syntax and semantics come before concrete syntax; syntax in early
chapters is illustrative.

## 7. Process

Chapters are drafted one at a time, each preceded by a discussion with the
owner of the open questions it touches (§8). The owner approves each chapter.
Suggested order: 2 → 3 → 4 → 5 → 6 → 7 → 8 → 11 → 9 → 10 → 1.

Two principles drive the order: **write what is referred to before what
refers to it**, and **settle meaning before spelling**.

| Step | Chapter | Why here |
|---|---|---|
| 1 | 2 Domain model | The vocabulary (keys, events, time, keycodes, layers) used by every other chapter. Involves no syntax, so it is the easiest for the owner (strong in keyboards, new to language implementation) to discuss. Deciding what a keycode is (e.g. is `KC_PLUS` Shift+`=`?) shapes the type design in ch. 4. |
| 2 | 3 Hardware layer | Pure data, the simplest part, expressible with ch. 2's vocabulary alone. A low-stakes place to try out the format of rules and test vectors. Also fixes the layer-boundary contract (timestamp precision, latency) that ch. 6 relies on, and contains much of the MVP core. |
| 3 | 4 Types and core language | Turns ch. 2's concepts into types. Effects and behaviours are expressed in types, so this precedes ch. 5 and 6. |
| 4 | 5 Effects | The catalogue of what a behaviour can do (emit, wait, buffer, …). Ch. 6 defines how these act over time, so the catalogue comes first. |
| 5 | 6 Behaviour semantics | The hardest chapter and the heart of the language; tackled once vocabulary, types and effects exist. |
| 6 | 7 Keymaps and layers | A keymap assigns behaviours to physical positions, and layer changes interact with pending behaviours, so it sits on top of ch. 6. |
| 7 | 8 Standard library | Writes Permissive Hold, Key Override equivalents, etc. in Jobo itself. Doubles as the **expressiveness check of ch. 4–7**: anything that cannot be written sends us back to fix earlier chapters. |
| 8 | 11 MVP summary | Selects the MVP subset once the semantic chapters (3–8) exist. Placed before 9 and 10 so those can prioritise what the MVP needs. This placement is the least strongly motivated; putting it after ch. 10 would also work. |
| 9 | 9 Program structure and modules | How programs are organised across files and keyboards. Can only be designed once the kinds of declarations are known (hardware, behaviours, keymaps, libraries). Not part of the semantic core, so it can wait. |
| 10 | 10 Concrete syntax | Spelling is decided after every construct exists (see §4.5). |
| 11 | 1 Introduction | Written last as the summary. |

The order is the order of **first drafts**, not a one-way pipeline. Going
back and forth is expected, especially among ch. 4–6 (types, effects,
semantics) and when ch. 8 reveals gaps in earlier chapters.

## 8. Open questions (to be settled with the owner while drafting)

Questions whose answer changes the spec, grouped by the chapter that settles
them:

- **Domain model (ch. 2):** what exactly a "keycode" is. Note `KC_PLUS` is
  really Shift+`=`; whether shifted characters are distinct values, a
  combination type, or something else determines keycode typing.
- **Hardware layer (ch. 3):** exact timestamp-precision / latency contract;
  how encoder steps are modelled as events; how extra switches and simple
  LEDs in the MVP profile are treated (LEDs may need a minimal output
  vocabulary even though RGB is out of scope).
- **Effects (ch. 5):** the full effect catalogue; whether user-defined effects
  exist.
- **Behaviour semantics (ch. 6):** event delivery order and priority when
  several behaviours are waiting (e.g. two tap-hold keys pressed together,
  rolls); what happens to buffered events when a decision is made; buffer size
  bounds and what happens on overflow.
- **Layers (ch. 7):** layer model (stack vs set, momentary/toggle/default),
  interaction of layer changes with pending behaviours.
- **Timing tuning (ch. 5–8):** how timeouts like `TAPPING_TERM` are expressed
  so they are easier to understand and tune (per key, per policy, units via
  `duration`).
- **Combos (ch. 6–8):** in or out of the full vision; how they interact with
  tap-hold buffering.
- **Key Overrides (ch. 6–8):** how they fit the behaviour model. Unlike
  tap-hold they depend mainly on *which other keys/modifiers are currently
  held* rather than on timing, so the model must let a behaviour observe
  that state (and decide what happens to the overridden modifier in the
  output).
- **Errors (ch. 4–6):** whether runtime failures (panics) exist at all, or
  every failure is static.
- **Modules (ch. 9):** how keyboards, keymaps and shared libraries are
  organised.
- **Build artefact format:** remains open; spec must stay independent of it.
- **Escape hatch to Rust/C:** none for now (§4.7); revisit if built-in
  vocabulary proves insufficient.

## 9. Left to the builder (spec writer)

- Exact formal notation (e.g. inference rules vs tables), as long as each rule
  has a plain-English reading.
- Illustrative syntax in examples before ch. 10 settles the grammar.
- Chapter file names and internal organisation.
