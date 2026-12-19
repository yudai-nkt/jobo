# Timelines in KDL — design

Issue #77. Written 2026-12-19; implemented after the device is assembled
(2026-12-28).

## Intent

A timeline of input events and expected outputs is written today in
three syntaxes, in four places:

| place | today |
|---|---|
| the specification's dynamic test vectors | Markdown tables (`t (ms) \| input \| expected output`) |
| the conformance cases | TOML rows (`[[runs.rows]]`, `t = "200"`) |
| test blocks with a scenario | Rule 11.21's lines (`200ms release K0 expect kb{A}, kb{};`) |
| `jobo run`'s input and output | Rule 11.21's lines |

The three are kept in step by hand and by a drift check that parses
Markdown tables, with an allowlist for the tables it cannot read. The
TOML rows are hard to review.

The owner chose one syntax for all four: a subset of KDL v2, with times
as bare milliseconds. A timeline then reads like the table it replaces,
is structured data that any KDL tool can read, and has one parser.

## Goals

- One syntax, the **timeline**, for every place in the table above.
- The specification is the only source of every dynamic vector's
  timelines. The conformance runner reads them from the specification;
  case files hold no rows, and nothing is kept in step by hand.
- Every dynamic vector of the specification is machine-readable,
  including ch. 4's vectors with physical times, delivered reports and
  link events, whether or not it has a case yet. The drift allowlist
  disappears.
- `test` and `scenario` are separate blocks in Jobo programs.
- `jobo run` reads a timeline and writes one back with its outputs
  filled in.
- Every timeline, in any of the four places, is valid KDL v2, checked in
  CI with an independent KDL parser.

## Non-goals

- No change to what a scenario means (Rule 6.12's run, its pass
  condition, its static errors). Only its syntax changes.
- No change to static vectors and test-block vectors of assertions:
  they stay prose and code.
- No timeline syntax for programs' durations: `200ms` in code stays.
- **Running the vector nodes** (owner, 2026-12-20). Vectors that use
  them are written, checked as KDL and parsed, but their cases stay
  skipped with `waits_for`, as today. Driving the input boundary and
  delivery from `physical`, `delivered`, `either` and the link nodes,
  with a model of physical time, is a separate issue. No case that runs
  today stops running.
- No KDL elsewhere in the language.

## Anti-goals

- **Two scenario syntaxes at once.** Rule 11.21's scenario lines are
  removed, not kept beside the timeline.
- **A KDL dialect.** Nothing that a conforming KDL v2 parser rejects,
  or reads differently, is accepted; the CI check enforces it.
- **A second parser of timelines**, or a KDL dependency in the
  compiler's crates (the browser build, CLAUDE.md).

## Constraints

- The compiler's crates: no formatting macros, `&mut dyn FnMut` helpers,
  few dependencies, wasm32 (CLAUDE.md). The tooling crates
  (`jobo-conformance`, `jobo-cli`) are exempt.
- New dependencies pass `cargo-deny` (MIT or Apache-2.0).
- Specification edits are committed before the code that implements
  them.
- About 287 case files (114 dynamic) and about 170 tables are converted
  by a script, reviewed through samples and the conformance run, not
  line by line.

## Approaches

Decided with the owner on 2026-12-19, after the discussion on #77.

**The format.** TOML with inline tables, YAML, KDL v2, SOML and the
Caddyfile were compared on #77. KDL reads best for ordered rows, has a
stable specification and parsers in several languages, and shares
enough lexical ground with Jobo (`{ }`, `;`, `//`, identifiers,
numbers) to be embedded in `.jobo` files without a second lexical
grammar. The Caddyfile has native durations but is line-based, has no
specification apart from Caddy, and would need a newline-sensitive
lexer. SOML is a draft.

**Times.** Bare milliseconds (`at 200`, `at 25.001`), chosen by the
owner: a timeline's time is a point on the run's clock, not a Jobo
`Duration`, and the specification's tables already write it so.
Allowing `200ms` would make the files invalid KDL.

**The source of the vectors** (owner's choice A over B):
- **A, chosen:** the specification's tables become timelines; case
  files keep only what a vector leaves to its chapter (program, `needs`,
  verdicts). Costs: tables were easier to scan in the rendered chapter.
- B: the specification keeps tables, only the cases, scenarios and
  `jobo run` use KDL. Rejected: the double bookkeeping and the drift
  check stay, and the specification keeps a syntax of its own.

**Vectors a scenario cannot state** (owner's choice A1 over A2):
- **A1, chosen:** the specification's timelines may use a few nodes
  that scenarios may not (physical events, delivered reports, the
  boundary's arrival times, alternatives). Every vector becomes
  machine-readable. Cost: two levels of the grammar.
- A2: about ten ch. 4 vectors stay tables on the allowlist. Rejected:
  two notations stay in the specification.

**The parser** (owner's choice 1 over 2):
- **1, chosen:** one parser, in `jobo-syntax`, on Jobo's own lexer,
  used for all four places. The tooling checks with the `kdl` crate
  that what it accepts is KDL.
- 2: the `kdl` crate for files, `jobo-syntax` for embedded scenarios.
  Rejected: two readings of one syntax, which can disagree in behavior
  and in diagnostics.
- Reading everything with the `kdl` crate was set aside: it puts a
  dependency into the compiler's crates.

## The timeline

### Shape

A timeline is a sequence of `at` nodes. Each gives a time, and as
children the input events at that time, in order, then the expected
outputs at that time, in order, inside one `expect`:

```kdl
at 0 { press K0 }
at 200 { expect { kb LCtrl } }
at 201 {
    release K0
    expect { kb }
}
```

- **Times** are milliseconds of semantic time since the start of the
  run: a non-negative decimal number with at most three digits after the
  point (the runtime's resolution is 1 µs). `at` times are strictly
  increasing: everything at one time is in one node.
- **An `at` node** has at least one child. Its inputs come first, in the
  order they are processed (Rule 4.14 constrains it, Rule 6.12 makes a
  wrong order a static error); `expect`, if present, comes last and
  holds at least one output.
- **The empty timeline** runs to the end of timestamp 0 and expects
  nothing (TV 6.38).
- Nodes end at a newline, `;` or `}`, as in KDL. Comments are `//` and
  `/* */`. KDL's other forms (strings, properties, type annotations,
  `/-`, `#true`, raw strings) are not part of the scenario subset.

### Nodes

| node | means | today |
|---|---|---|
| `press K0`, `release K0` | a key press or release | `press K0` |
| `step E0 cw`, `step E0 ccw` | an encoder step | `step(E0, cw)` |
| `led Caps on`, `led Caps off` | a host LED change | `led(Caps, on)` |
| `suspend`, `resume` | the host suspends or resumes the link | same |
| `kb LShift A` | the keyboard report changes to these modifiers and keys | `kb{LShift, A}` |
| `kb` | the keyboard report changes to an empty one | `kb{}` |
| `cc VolumeUp`, `cc` | the consumer report likewise | `cc{VolumeUp}`, `cc{}` |
| `ind CapsInd on` | an indicator turns on (or `off`) | `ind(CapsInd, on)` |
| `bootloader`, `bootloader RightHalf`, `reset` | Rules 6.9 and 6.10 | same |

Arguments are Jobo names (input sources, keys, indicators, halves), or
the words `cw`, `ccw`, `on`, `off`. A name may be a path (`std.A`)
where Rule 11.21 allows one today. No vector, case or program uses an
expression inside `kb{…}` or `cc{…}` today (checked 2026-12-19), so
names lose nothing.

TV 5.3's two runs:

```kdl
at 0 { press K0 }
at 200 {
    release K0
    expect { kb A; kb }
}
```

```kdl
at 0 { press K0 }
at 200 { expect { kb LCtrl } }
at 201 {
    release K0
    expect { kb }
}
```

### Vector nodes

Only the specification's timelines may use these. They state what ch. 4's extra
columns state today. A scenario that uses one is a syntax error that
says so.

- **`physical <time> { … }`**: hardware changes at a physical time, with
  children `closes K0`, `opens K0`, `detent E0 cw` (one detent, fully
  read), `skips E0` (phases jump two positions between scans), `link
  <ms>` after a change (the link delays it by that much). In a timeline
  with `physical` nodes, the `at` nodes' inputs are not given to the run:
  they are what the boundary must produce from the physical events
  (TVs 4.18, 4.20, 4.23, 4.38).
- **`arrives=<time>`** on an input: the time the boundary hands the
  event over, when it differs from its timestamp (TV 4.18's "(at 5)").
  Properties appear only on vector nodes and on inputs in a vector
  timeline; the scenario subset has none.
- **`delivered { … }`** in an `at` node, after `expect`: the reports
  delivered to the host at that time, when they differ from the
  committed ones (TVs 4.27–4.29, 4.41). With a window, `delivered
  from=<ms> to=<ms> { … }`, the reports are delivered within it,
  measured from the `at` time.
- **`either { outcome { … }; outcome { … } }`**: two or more
  timelines, each an `outcome` node holding a sequence of `at` nodes, of
  which the run must match one (TV 4.38, where a late event's timestamp
  depends on timing the contract does not fix). A KDL node has one
  children block, so each alternative is a child node.

The list above covers the ch. 4 vectors on the drift allowlist. The
pending ch. 4 vectors (4.24–4.26, 4.37, 4.39, 4.40, 4.43, 4.44) need
more, and get it (owner, 2026-12-20, over keeping parts of them as
prose):

- link events between halves: a stall, recovery, loss detected, the
  link restored, the last message received;
- the host connecting, and `protocol boot` / `protocol report` as
  inputs;
- a state at the start of the run (a key already closed);
- an arrival that the boundary discards;
- delivery windows measured from an earlier delivery, for windows given
  in terms of an unknown *d* (TV 4.27).

Repeated or rate-based events ("again every 0.5 ms", "one per
millisecond") are written out as the events they stand for, as ranges
are. The exact node and property names are settled vector by vector
when ch. 4 is converted; the spec pull request lists every vector node
in its review guide under *must read*, since they add vocabulary to the
specification. Words that say more than a timeline can (the setup, why
the outcome follows) stay prose.

The vector nodes are notation for reading the specification, not part
of the language: they are defined in ch. 2, beside the rest of the
vectors' notation, and Rule 11.21 does not mention them. A compiler
needs only the scenario subset. Jobo's parser has the vector mode for
the tooling; in a `scenario` block, a vector node is a syntax error
whose message names it as vector notation (*Claude's call*).

### Grammar (to be written into Rule 11.21)

```ebnf
Timeline   ::= AtNode*
AtNode     ::= "at" Time "{" (Input End)* ("expect" "{" (Output End)+ "}" End)? "}" End?
Time       ::= IntLit ("." Digit Digit? Digit?)?    /* no trivia inside */
Input      ::= ("press" | "release") ValuePath
             | "step" ValuePath ("cw" | "ccw")
             | "led" ValuePath ("on" | "off")
             | "suspend" | "resume"
Output     ::= ("kb" | "cc") ValuePath*
             | "ind" ValuePath ("on" | "off")
             | "bootloader" ValuePath? | "reset"
End        ::= ";" | /* a newline */ | /* before "}" */
```

The words `at`, `expect`, `press` and so on stay contextual keywords
(Rule 11.5), as they are in Rule 11.21 today. `IntLit` without `_`
separators, since KDL reads `1_000` but the specification never writes
it.

## The four places

### In programs: `scenario`

```
scenario hold {
    keymap { K1 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms); };
    at 0 { press K1 }
    at 200 { expect { kb LCtrl } }
    at 300 {
        release K1
        expect { kb }
    }
}
```

- A `scenario` block has a name (unique among the module's tests and
  scenarios) and, first, Rule 6.12's optional parts as Jobo items ending
  with `;`: `keymap`, `deferral_capacity`, `keyset`. The rest of the
  block, up to its `}`, is a timeline. That stretch of text is valid KDL
  on its own and is what `jobo run` reads.
- `test` holds assertions only. Rule 6.12 splits into a rule for
  assertions and one for scenarios; their meaning does not change.
- `scenario` becomes a keyword at the start of a module item, as `test`
  is.

### In the specification

- A dynamic vector's table becomes a ` ```kdl ` code block holding one
  timeline. A vector with several runs ("Then, separately:") has one
  block per run, in order, as it has one table per run today. The
  vector's id is its heading's, as the drift check reads it today; the
  info string is only `kdl`.
- Words in parentheses become `//` comments. A range of times (`0–50`)
  becomes the events it stands for. An output with its own time
  (`kb{LShift} at 200`) moves to that time's `at` node.
- Ch. 2's notation for vectors (the table of output forms, "a row is
  written in the syntax of a test block line") is rewritten for
  timelines. Prose that names outputs (`kb{A}` then `kb{}`) uses the
  node form (`kb A` then `kb`), so that the specification has one
  notation. *Claude's call; costs a pass over every chapter's prose.*
- Test-block vectors with scenarios (TVs 6.36–6.38, 6.40, 6.41, 10.27,
  10.30, …) become `scenario` blocks.

### Conformance cases

- A case file becomes KDL (`tv-5-06.kdl`), read with the `kdl` crate in
  `jobo-conformance`:

  ```kdl
  id "5.6"
  kind dynamic
  follows_from "5.5" "5.6" "5.7" "5.10"
  needs "9.6"
  ```

  Static cases keep `static verdict=warning { warnings on_board_part }`,
  or the equivalent of today's `[static]`, `[test_block]`, `waits_for`
  and `boundary_only` fields, one node each. *Claude's call: with the
  rows gone, TOML would also do; KDL keeps the suite in one format,
  which #77 asked for.*
- A dynamic case has no runs. The runner takes the vector's timelines
  from the specification (`jobo-conformance`'s spec reader), parses them
  with `jobo-syntax` in vector mode, and runs them on the case's
  program.
- Vectors with vector nodes keep `waits_for`, and the runner skips
  them, as today (see Non-goals). The conformance runner rejects a
  vector node in a case it would run, so one cannot be silently
  ignored.
- The drift check keeps: every vector has a case or is pending; `kind`
  and `follows_from` agree with the heading. It drops the comparison of
  rows, and the allowlist.

### `jobo run`

- Input: a timeline (a file or `-`), in the scenario subset.
- Output: the same timeline with every `expect` replaced by what the run
  output, and `at` nodes added for outputs at times with no input (a
  timer). With no `expect` in the input, this is a record of the run.
- Exit 1 if the input stated an `expect` that the run did not match,
  as today.
- Its output is valid as a `scenario` body, so a recorded run can be
  pasted into a program; the expectations are then what the
  implementation did, and still have to be checked by hand.

## The parser

- In `jobo-syntax`: `parse_timeline(src, mode) -> (Option<Timeline>,
  Vec<Diagnostic>)` with `mode` `Scenario` or `Vector`, and the
  `scenario` item's parser calling the same code on the tokens after its
  header. The AST type `Timeline` replaces the scenario lines of today's
  `TestKind`; sema lowers it to `jobo_ir`'s `Expected` and inputs as
  today.
- On Jobo's lexer. Two things it does not tell apart today are decided
  from token spans: whether a newline lies between two tokens (a node's
  end), and whether `IntLit "." IntLit` has no trivia inside (a time).
- Diagnostics are data in `jobo-diag`, rendered by the phase's renderer,
  as every syntax error.
- In `jobo-conformance`, a test reads every timeline the suite has (the
  specification's blocks, the `.jobo` files' scenario bodies, the case
  files, and the standard library's scenarios) with the `kdl` crate and
  requires that it parses. A second test compares the two parsers'
  node trees on every timeline, so that the subset cannot drift from
  KDL's reading unnoticed.

## Work, in order

1. **Specification** (its own commits, before the code): Rule 6.12
   split, Rule 11.21 rewritten with the grammar above, ch. 2's notation,
   every dynamic vector's tables converted by a script, the test-block
   vectors with scenarios, prose names of outputs. Ch. 4's vectors with
   vector nodes by hand.
2. **Parser and sema**: `parse_timeline`, `scenario`, the removal of
   scenario lines from `test`.
3. **Conformance**: case files to KDL by a script, the runner reading
   the specification's timelines, the drift check reduced, the KDL
   check.
4. **`jobo run`**: timeline in, timeline out.
5. **Programs**: the standard library's and the conformance programs'
   scenarios, the CLI's test programs.

The conformance counts (passed, failed, skipped) must be the same before
and after.

## Left to the builder

- The script that converts tables and case files, and whether it is
  committed (it runs once).
- The exact node and property names of the vector nodes, within the
  shape above, settled per ch. 4 vector and shown to the owner in the
  spec pull request's review guide.
- How `jobo-conformance`'s spec reader finds a vector's blocks (by
  heading, as it finds tables today).
- The diagnostics' wording.
- The `kdl` crate's version.
