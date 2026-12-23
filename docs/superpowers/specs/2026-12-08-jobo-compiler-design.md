# Jobo Compiler — Design of the First Implementation

Date: 2026-12-08
Status: approved; updated 2026-12-15 to describe the compiler as built
through milestone 3 (§12). Where a decision was later superseded, the
text says so and keeps the original.

This document designs the first implementation of Jobo: a compiler and a
runtime, and the conformance suite that checks them against the
specification in `docs/spec/`. It follows the language specification
project ([its design](2026-11-24-jobo-language-spec-design.md)), whose
eleven chapters are approved, and the order of work in
[`docs/implementation/order.md`](../../implementation/order.md).

## 1. Intent and why

The specification is complete enough to build on. Implementing it now
does two things:

- it moves Jobo toward its purpose, firmware for the owner's keyboards
  (first target: an nRF52840-class board over USB, `order.md`);
- it tests the specification. Every test vector becomes an executable
  check, so a rule that cannot be implemented as written, or two rules
  that disagree, shows up as a failing case rather than in a reader's
  head.

The owner reads Rust syntax but does not judge Rust design or idioms.
Reviews therefore look at behavior and decisions (which test vectors
pass, which rule a piece of code implements, what was chosen and why),
and Rust quality is held up by tooling and by an independent code
review (§7).

## 2. Goals, non-goals, anti-goals

### Goals

- **Milestone 1:** on a development machine, the conformance cases of
  step 1 of `order.md` (§6) pass: the front end gives the verdicts of
  the static vectors, and the dynamic vectors' timelines produce the
  expected outputs.
- One implementation of the semantics of chapters 3–5 (the activation
  queue, deferring and replay, semantic time and timers, claims and
  reports), used unchanged on the development machine and on the
  keyboard.
- A conformance suite that states every test vector completely and stays
  in step with the specification automatically.

Milestones 1 (step 1), 2 (layers and tap-hold, steps 2–3) and 3, plans
1–2 (test blocks and host-layout constants) are done (§12). The device
work comes next.

### Non-goals (for milestone 1; history)

Most of these were milestone 1's only. Still true as of milestone 3: no
device back end, no input boundary or delivery components, no LSP,
formatter or package manager, and no simulation below the layer
boundary. Steps 2 and 3, test blocks and the host-layout constants are
implemented. Not yet: milestone 3's warnings and warning control
(plans 3a and 3b: Rules 6.6, 7.21–7.25, 8.10, 8.11; the warnings
`constant_saturation`, `unreachable`, `defer_without_timeout` and
`on_board_part` exist already), residents, output mappings and several
user modules.

- Running on a keyboard. The device back end, its artifact format and
  the Embassy integration come after milestone 1.
- Steps 2 and later of `order.md` (layers, tap-hold, warnings, modules,
  test blocks, …). Programs that use them are rejected as Rule 7.26
  allows.
- Editor support (LSP), a formatter, a package manager.
- Simulating the hardware below the layer boundary (§6.3).
- The input boundary and delivery components (§5.3): waiting for the
  delivery bound and re-stamping late events (Rule 4.13), and delivering
  reports to the host (Rules 4.20–4.23). Milestone 1 checks committed
  outputs; the vectors about delivery are skipped until these components
  exist. They are implemented before the firmware is used on a
  keyboard, since Rule 7.26 lets an implementation leave neither out.

### Anti-goals

- **Two implementations of the semantics.** A host-only interpreter of
  ch. 5 next to a separate device runtime would let the two drift, and
  a passing test vector would no longer say anything about the device.
- **A runtime whose order of reactions depends on a general-purpose
  scheduler.** Rules 5.4, 5.5 and 5.8 fix the order of every reaction;
  an executor that runs ready tasks in an unspecified order cannot give
  it (§4.2).
- **Rewriting the specification's test vectors for machines.** They stay
  written for readers, showing only what matters (ch. 2).
- **Clever Rust.** Heavy generics, macros and lifetime puzzles make the
  code hard for the owner to follow; plain code is preferred where it
  costs little.

## 3. Constraints

- **Language and toolchain:** Rust, stable, edition 2024. The workspace
  pins the toolchain in `rust-toolchain.toml` (1.100 at the time of
  writing).
- **Runtime:** `no_std`, no heap allocation, so that the same crate runs
  on the device. Its memory is sized from bounds the compiler computes
  (Rule 7.27).
- **Device foundation (later):** Embassy (owner's decision). Embassy
  provides input/output (scanning, debouncing, USB) and waiting until the
  next input or a given time; it does not schedule Jobo's activations.
- **Targets (later):** nRF52840-class and RP2040-class MCUs.
- **Specification:** the implementation follows `docs/spec/`. Where the
  two disagree, or a rule cannot be implemented as written, the
  implementation does not decide silently: the question goes to the
  owner and is settled by a change to the specification or to the code
  (§8).
- **Repository conventions:** documents and commit messages in English;
  branches named `type/kebab-summary`; the owner merges pull requests;
  every pull request has a review guide (must read / skim / may skip).

## 4. Approaches and decisions

### 4.1 Foundation

| Considered | Why not chosen |
|---|---|
| **Embassy** (chosen by the owner) | — |
| RTIC | Its static analysis targets preemptive, priority-based concurrency, which Jobo does not have; USB and BLE need more glue. |
| RMK as a base | It has its own keymap and behavior processing, which Jobo's semantics replace; using only its lower layers would depend on its internals. |
| Zephyr | The runtime would be written in C; a thread-based RTOS makes determinism extra work. |

Embassy fits Jobo's surface: a behavior is sequential code that awaits
events and timeouts, as a Rust `async fn` is, and a later code generator
may compile behaviors to Rust futures.

### 4.2 Who orders reactions

Activations are **not** Embassy tasks. The runtime contains its own small
executor that advances activations in the order the specification fixes:
events walk the queue front to back (Rule 5.5), a step ends only when
every activation waits or has finished (Rule 5.4), deferred events are
replayed from just behind the deferring activation (Rule 5.7), and
behavior timers run on semantic time, firing during replays at the
places Rule 5.8 gives. None of this can be expressed with wall-clock
timers or an executor's choice of the next ready task. The runtime has
no clock of its own: it consumes timestamped inputs, so it behaves the
same on the development machine and on the device.

### 4.3 Language of the compiler

| Considered | Why not chosen |
|---|---|
| **Rust** (chosen by the owner) | — |
| OCaml, Haskell | Well suited to compilers, but running the vectors on the host would need either a second implementation of the semantics (an anti-goal) or a foreign-function boundary to the Rust runtime. |
| Go | No sum types or exhaustive matching, which a compiler leans on everywhere; calling the Rust runtime goes through cgo. |
| Zig, MoonBit | Not yet 1.0; building a young language on a young language doubles the churn. |

### 4.4 Executing behaviors before a device back end

The compiler lowers each behavior to an intermediate representation (IR)
in which waits, guards, `become`, taps and finishing are explicit. For
milestone 1 an **IR interpreter** executes it on top of the runtime. A
device back end (generated Rust, an interpreter on the device, or WASM)
is chosen after milestone 1; whichever it is, it drives the same runtime.

Imported modules, the standard library's included, are checked with the
entry module's passes, each module once. The IR holds the entry module's
functions and behaviors, then the library's that the program reaches, so
an unused library declaration costs nothing. A construct the lowering
cannot handle is an error (Rule 7.26), so a program that is accepted
always runs; a problem inside a library declaration is reported where
the program uses it (Rule 9.1).

*As built (milestone 2, plan 3d, and #69/#70):* each imported module is
a **unit**, checked once, in Rule 10.13's module order, before the
modules that import it. A module **mirrors** each imported type it
reaches, so a type reached two ways is one type, and the lowering
numbers types program-wide. Compile-time evaluation runs a call in the
callee's own module, translating values at the module boundary.

*As built (milestone 3, plan 1):* test blocks are rewritten, before
naming, into **hidden declarations** (an assertion into a function
returning `Bool`, a keymap written in place into a keymap declaration),
so every check applies to them. They are lowered apart from the
program, into `Analysis::tests`, so a test is never part of a firmware.

### 4.5 Test vectors as data

| Considered | Why not chosen |
|---|---|
| Run the Markdown vectors directly | 139 vectors state their setup in prose against chapter defaults, 17 elide code with `…`, and the 209 static vectors give their verdict's reason in words. A runner would have to interpret prose. |
| Make the Markdown machine-readable | Every vector would carry a complete program and rigid expectations, against ch. 2's rule that a setup shows only what matters. |
| Write the suite as Jobo test blocks (Rule 6.12) | The runner of test blocks would be checked with test blocks; test blocks are also a later item of `order.md`. (Test blocks are implemented since milestone 3; the reason about checking the runner with itself stands. #77 discusses the case files' format.) |
| **A separate conformance suite with a drift check** (chosen by the owner) | — |

## 5. Architecture

### 5.1 Workspace

A Cargo workspace at the repository root. Crate boundaries (Claude's
call; names may change):

| Crate | Role | `no_std` |
|---|---|---|
| `jobo-diag` | The diagnostic envelope shared by the phases (span, severity, code) and text helpers; each phase keeps its own diagnostic kinds (structured diagnostics design, 2026-12-09) | no |
| `jobo-syntax` | Lexer and hand-written recursive-descent parser for ch. 11's grammar; syntax tree with source spans; diagnostics for syntax errors | no |
| `jobo-sema` | Name resolution (Rules 7.17, 10.5), types and coercions (ch. 7), effects (ch. 6), the static checks, compile-time evaluation (Rule 7.10), test blocks, and the lowering to the IR (§12) | no |
| `jobo-ir` | The lowered program: hardware summary (keys, encoders, indicators, halves), keymap, indicator bindings, behaviors as state machines, and the bounds the runtime is sized from (not yet: Rule 7.27 comes with the device work); scenarios and tests | no |
| `jobo-runtime` | The semantics of chapters 3–5 at the layer boundary (§5.2) | **yes** |
| `jobo-boundary` (after milestone 1) | The input side of the layer-boundary contract: processing order under the delivery bound, re-stamping late events (Rule 4.13) | **yes** |
| `jobo-delivery` (after milestone 1) | Committed report changes to delivered ones: host connection and suspension, report capacity, output backlog (Rules 4.20–4.23) | **yes** |
| `jobo-interp` | Implements the runtime's behavior interface by interpreting IR; the scenario driver for `jobo run` and the conformance runner, and the test runner | no (may become `no_std` if the device back end is an interpreter) |
| `jobo-conformance` | Loads the suite, runs cases, and the drift check (§6) | no |
| `jobo-cli` | `jobo check <file>` (verdict and diagnostics), `jobo run <file> <inputs\|->` (scenario lines in, outputs out), `jobo test <file>` (test blocks), `jobo conformance <drift\|list-vectors\|run>` | no |

### 5.2 Runtime

In this document, the **runtime** is a Rust library that implements the
core of the semantics; it is not a separate program or virtual machine.
Whatever the device artifact turns out to be (§4.4), the library is
built into it:

| Artifact (open) | Where the runtime goes |
|---|---|
| A single native binary from generated Rust | Linked with the generated code into the firmware |
| An interpreter on the device plus the program as data | Built into the firmware with the interpreter |
| WASM on WAMR | Native on the device, or compiled into the WASM module (Rust targets `wasm32`) |

The runtime owns, for one run:

- the activation queue and each activation's place (Rule 5.2), the at
  most one activation per input source (Rule 5.14);
- deferred events per activation and the deferral capacity (Rules 5.6,
  5.7, 5.13);
- semantic time: steps in timestamp order, ties ordered by Rules 4.14
  and 5.4 (the caller gives the input events of one timestamp as a
  batch, in the order they arrived, and the runtime orders them), timers
  that are due and not due (Rule 5.8), event time and step time (Rule
  5.9);
- the claims list and the reports derived from it (Rules 3.13–3.16),
  report changes, and later output mappings (Rule 5.16);
- shared state and host state.

It is parameterized by a **behavior interface** that the IR interpreter
(and later the device back end) implements. Its contract, whose exact
Rust shape is the builder's:

- start a behavior for an activation, given the press that started it;
- offer an event (or a timer expiry, or `full`) to an activation, and
  learn whether it was waiting for the event (its outcomes and guards
  are the behavior side's to match, Rule 5.3) and, if so, its
  **reaction**: the claim changes and shared-state writes it made, in
  order, and how it ended: waiting again (with which timeout, deferring
  or not), took the event, became another behavior, tapped one, entered
  the bootloader, reset, or finished;
- apply the keymap to a press (Rule 3.9) and evaluate indicator bindings
  (Rule 4.25).

The runtime decides everything about order; the behavior side never sees
other activations. Its storage is fixed-size, from the IR's bounds.

*As built:* the interpreter's scenario driver stands for the hardware
around the runtime on the development machine. It feeds a scenario's
lines in timestamp order. After `reset` it either starts a new run, as a
keyboard does, with keys held through it ignored until released (Rules
6.9, 4.16; `jobo run` and the conformance runner), or stops, as a test
block's scenario does (Rule 6.12). The runtime's storage is sized
generously there; sizing it from Rule 7.27's bounds comes with the
device work.

### 5.3 Inputs and outputs: three components in a row

The layer-boundary contract of ch. 4 and the semantics of chapters 3–5
are split into three components, each with one input stream and one
output stream, all `no_std` and shared by the host and the device:

```
input boundary  ──▶  runtime  ──▶  delivery
(Rule 4.13)          (ch. 3–5)     (Rules 4.20–4.23)
arrivals → ordered   events →      committed report changes →
timestamped events   committed     delivered report changes
                     outputs
```

The runtime's inputs are timestamped input events (presses, releases,
encoder steps and host events, already debounced), in timestamp order;
the runtime orders those with one timestamp itself (Rule 4.14), so the
input boundary's part is Rule 4.13. The runtime's outputs are
committed report changes, indicator changes, and
bootloader and reset events, each with its timestamp. It never sees
arrival times or the host connection, and has one output.

Milestone 1 builds the runtime only, and so do milestones 2 and 3. The
input boundary and delivery come with the device work (§2): the device needs them, and keeping them out of the
Embassy glue keeps them testable on the host. When delivery is built,
the specification needs an input event for the host choosing the boot
protocol (Rule 4.22 refers to that choice, but ch. 2's notation has no
event for it); that gap goes to the owner under §8.

Hardware declarations are checked by the front end (for example TV 4.1)
and summarized in the IR, but scanning, debouncing and links are not
simulated (§6.3).

### 5.4 An MCU for the host

Rule 10.10 has an implementation provide MCU descriptions in the module
`intrinsic.mcu`, for the MCUs it can generate code for, and requires
every implementation to provide `Virtual` (P0–P29, P24 and P25 reserved
for USB), which the specification's examples and test vectors use. The
host interpreter runs programs whose board names `Virtual`. The
compiler builds `intrinsic.mcu` itself; it is not loaded through the
`Loader`, so the compiler depends on no library. Boards are ordinary
declarations; the conformance files declare the boards they use.
Descriptions of real MCUs come with the device back end.

## 6. Conformance suite

### 6.1 Cases

Directory `conformance/`, one KDL file per test vector, written as the
steps of `order.md` are implemented (not all at once), named by its
number (`conformance/ch05/tv-5-06.kdl`), with the vector's program in
the `.jobo` file of the same name. A case holds what the vector leaves
to its chapter; the vector's timelines stay in the specification. Each
case holds:

- `id` (`"5.6"`), `kind` (`static`, `dynamic` or `test-block`), and
  `follows_from` (the rule numbers of the vector's Follows-from line);
- the program: the vector's code as a **module** without `main`, or as a
  **complete** program, with the chapter's defaults and the vector's
  setup expanded (hardware, keyset, keymap entries not shown, library
  imports). A module that is not an entry module is checked with the
  checks of Rule 7.20 whose scope is a module or smaller (Rule 10.11),
  so a vector about such a check needs no setup; a vector that runs, or
  whose check or code involves the program (its keymap, hardware,
  bindings, keys or the program's types), is a complete program. The
  suite's README states which form a case takes;
- for a static vector, the expected `verdict` (`accepted`, `warning` or
  `error`), the names of expected warnings, and, where the vector states
  it, the number of findings;
- for a dynamic vector, no runs: the runner reads the vector's
  timelines, its ` ```kdl ` blocks, from the specification, one run
  per block, in order, and runs each on the case's program as a
  scenario's timeline (Rule 11.21), so that the parser of that syntax is
  shared. Nothing is kept in step by hand;
- for a test-block vector, whether the test passes.

*As built:* a case also lists `needs`, the rules its program relies on
beyond the Follows-from line, and may say `waits_for` a component not
built yet (the input boundary, delivery), which skips it with that
reason. A dynamic vector whose timeline uses the vector notation of
ch. 2 (physical events, delivered reports) waits for one; a case that
runs such a timeline fails with the syntax error. A dynamic vector that
states its outputs in words and has no timeline (TV 8.38) says
`outputs_in_words`, and runs nothing. A test-block case's program holds
exactly one test block. The suite's README is the reference for the
files' form (#77 moved them from TOML to KDL).
Claude writes the files from the specification, expanding defaults by
hand; the owner reviews them as part of the pull requests that add them.

### 6.2 Selecting cases

`conformance/implemented.toml` lists the rules implemented so far,
mirroring `order.md`. A case runs when every rule on its `follows_from`
line, and every rule in its `needs`, is implemented. A case whose program the compiler rejects because
it uses a feature not yet implemented (Rule 7.26) is reported as
**skipped**, not failed. The runner prints passed, failed and skipped
counts per chapter.

### 6.3 Cases outside the layer boundary

Some vectors of ch. 4 describe behavior below the layer boundary:
physical switch timing, debouncing, the delivery bound *L*, links
between halves. Milestone 1 runs the parts of them stated at the
boundary; the rest needs a model of the hardware layer and waits for it.
Their files are written with a `boundary_only` marker or deferred
(Claude's call, made per vector and listed in the pull request).

### 6.4 Drift check

A check run in CI compares the suite with `docs/spec/`:

- every test vector in the specification has a file or is on the list
  of vectors still waiting for one (`conformance/pending.toml`), and
  every file names a vector that exists. The list shrinks as steps are
  implemented; a vector both listed and present is an error;
- `kind` and `follows_from` agree with the vector's heading and
  Follows-from line;
- for a dynamic vector with a case, the specification gives at least
  one timeline, unless the case says that the vector states its outputs
  in words (`outputs_in_words`); and a case that says so is for a vector
  without one.

The cases hold no runs, so there are no rows to compare and no allowlist
of tables the check cannot read: the runner takes every run from the
specification.

It does not compare programs: a vector's setup is a fragment, and the
file's program is reviewed by people.

## 7. Engineering practice

- **Tests:** unit tests next to the code; the conformance suite as the
  main end-to-end test; the `order.md` step-1 timeline as one more case.
- **CI (GitHub Actions):** `cargo fmt --check`, `cargo clippy` with
  warnings as errors, `cargo test`, the conformance run, the drift
  check, and a `no_std` build of `jobo-runtime` for a Cortex-M target,
  so the runtime cannot come to depend on `std`.
- **Dependencies:** few and common (`toml`, `serde`, and a diagnostics
  renderer if one is used); the runtime has none beyond `core`.
- **Reviews:** each pull request's review guide tells the owner what now
  works (cases newly passing, with counts), which rules the code
  implements and where, and any decision taken. Rust quality is covered
  by the CI checks and by an independent review of the diff before the
  pull request is opened.
- **Pull requests:** small, each with a working state: for example the
  workspace and CI; the parser; name resolution and types; the runtime;
  the interpreter; conformance files chapter by chapter.

## 8. When the implementation finds a problem in the specification

A rule that cannot be implemented as written, two rules that disagree, or
a test vector whose expected output does not follow, is reported to the
owner with options and a recommendation, as in the specification
project. The fix goes to `docs/spec/` (and to the conformance file) in
its own pull request; the code does not work around the specification.

## 9. References for the implementation

- **Synchronous languages** for compiling behaviors to step functions
  over fixed memory: Esterel and Céu for lowering sequential code with
  waits to state machines; Lustre and its compilers (Heptagon, Vélus)
  for the step-function and static-memory scheme. Rust's own lowering of
  `async fn` to state machines is the same idea.
- **Mojo** (register-passable types) and **Hylo** (mutable value
  semantics) for value representation: every Jobo value is small and
  bounded, so enumerations as small integers, sets as bit sets, options
  using spare bit patterns, and every generated type `Copy`.
- **KMonad** for test material: its tap-hold variants are good cases to
  express with Jobo's decision functions.

## 10. Decisions

*Decided with the owner (December 2026):*

- The four foundations of the specification stay as they are: the
  activation queue with deferring and replay; outputs derived from
  claims; semantic time; everything finite and known at compile time. Its
  cost, no swapping behaviors at run time (as a host-side keymap editor
  would) and no recording macros of unbounded length, is accepted.
- Milestone 1 is passing the step-1 vectors on a development machine,
  not running on the keyboard first.
- Embassy is the device foundation; the runtime is Rust, `no_std`.
- The compiler is written in Rust.
- Test vectors become a separate conformance suite, with a drift check
  against the specification.

*Claude's calls:*

- The runtime has its own executor and no clock; Embassy does input,
  output and waiting (§4.2).
- An IR interpreter first; the device artifact format is chosen after
  milestone 1 (§4.4).
- The crate split of §5.1, a hand-written parser, and the suite layout
  of §6.
- Case selection by implemented rules, with left-out features reported
  as skipped (§6.2).
- Vectors below the layer boundary are run only at the boundary in
  milestone 1 (§6.3).
- Conformance files are written step by step, with a pending list for
  the rest (§6.1, §6.4).

*Decided with the owner after the builder check:*

- The input boundary (Rule 4.13) and delivery (Rules 4.20–4.23) are not
  part of milestone 1. With the runtime, they form three components in
  a row, each with one output, so the runtime never has two output
  streams (§5.3).
- The host interpreter runs on the MCU `Virtual` of `intrinsic.mcu`
  (§5.4; Rule 10.10).

## 11. Left to the builder

- The Rust shape of the behavior interface, the IR and the syntax tree.
- How diagnostics are rendered and which spans they carry.
- The TOML schema's exact keys, within §6.1.
- The order of pull requests, within the slicing of §7.

## 12. The compiler as built (2026-12-15)

**Milestones.**
- Milestone 1 (step 1), PRs up to #51.
- Milestone 2, steps 2 and 3:
  - output-item taps (#53);
  - layers (#54, #55);
  - `become` (#60), deferring and replay (#65), function values (#66);
  - the library's tap-hold across modules (#71, #72);
  - the remaining cases and a reset's new run (#73–#75).
- Milestone 3 stopped after its plans 1 and 2: test blocks (#76) and the host-layout constants `us` and `jis` (#79). Its warnings (plans 3a and 3b) come after the device work.
- Conformance: 261 passed, 0 failed, 19 skipped.

**Where each check lives.** `jobo_sema::check` runs, in order:

1. `test_blocks::rewrite`: test blocks to hidden declarations;
2. `units::load`: imported modules, each checked once;
3. naming (`names`), declared types (`types`) and inference (`infer`), which also apply the gate of left-out features (`features`, Rule 7.26);
4. `closures`: captures, and `self` outside a behavior;
5. `effects`: Rules 6.1–6.5;
6. `eval`: compile-time evaluation, Rule 7.10;
7. `hardware` and `assembly`: ch. 4, `main` and the program;
8. `patterns`: exhaustiveness, keymaps;
9. `control`: loops, claims across iterations, Rule 5.17;
10. `defer`: Rule 5.13;
11. `activation`: Rule 5.14;
12. `lower`: the program's IR, without test blocks;
13. `lower_tests`: the tests' IR.

The lowering runs only on a module without errors, and so does the second.
