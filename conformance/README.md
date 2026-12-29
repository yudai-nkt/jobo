# Conformance suite

The specification's test vectors (`docs/spec/`) are written for readers:
a vector shows only what matters, against defaults its chapter states in
prose. This directory restates them for machines, one file per vector,
each self-contained. See the
[compiler design, §6](../docs/superpowers/specs/2026-12-08-jobo-compiler-design.md)
for why.

## Layout

```
conformance/
  chNN/tv-N-MM.kdl       one case per vector (TV 5.6 → ch05/tv-5-06.kdl)
  chNN/tv-N-MM.jobo      the case's program: a module, or a complete program
  pending.toml           vectors that have no case file yet
  implemented.toml       rules implemented so far, mirroring docs/implementation/order.md
```

Case files are added step by step, as the steps of `order.md` are
implemented. A vector's id leaves `pending.toml` when its file is added.

Some vectors stay pending although their rules are implemented, until
what their case needs exists:

- **Several user modules** (TVs 7.61, 10.2, 10.3, 10.4, 10.5, 10.7,
  10.8, 10.10, 10.11, 10.13, 10.14, 10.15, 10.22, 10.23): step 1 has one
  entry module with standard-library imports, and a case holds one
  program.
- **TV 9.38**: its timeline has a release held back ahead of the activation
  that owns it, against Rule 5.5's delivery order (#68).
- **Keysets** (TV 10.16): a hardware declaration that implements a
  keyset needs keyset declarations (Rule 10.6), a later step.
- **`unused_layer`** (TVs 8.14, 8.15): Rule 8.10's warning and
  `@expect` are not reported yet.
- **Rule 8.11** (TVs 8.18, 8.36, 8.37, 8.44): a later step.

Ch. 8's dynamic program gives `K8` a tap-hold; its cases write
`K8 => I` instead, with a comment, since no case run here presses `K8`.
The Examples' tri-layer and base switching (TVs 8.19, 8.22) stand the
hold of their layer-tap in for it, for the same reason. TV 8.38 has no
timeline, so its case says `outputs_in_words` and runs nothing; the
interpreter's tests check it.

Ch. 10's vectors about `main` (TVs 10.20, 10.21, 10.24) assume hardware
that implements the keyset `Ortho` of another module; their cases give
the hardware its own keys instead, which the checks of `main` do not
depend on.

## Case files

A case file is KDL (v2). It holds what the vector leaves to its chapter,
one node each; the vector's timelines stay in the specification.

```kdl
id "5.6"
kind dynamic                                  // static | dynamic | test-block
follows_from "5.5" "5.6" "5.7" "5.10"         // the vector's Follows-from line
needs "9.6"                                   // optional: see below
```

- Rule and vector numbers are strings (`"5.10"`): as a KDL number,
  `5.10` would be `5.1`. `follows_from` with no arguments is an empty
  line.
- The program is in the `.jobo` file of the same name. It takes one of
  two forms, both checked as the specification means them (Rule 10.11):
  - **A module**, without `main`: the vector's code with its library
    imports written out. A module that is not an entry module is checked
    on its own, with the checks of Rule 7.20 whose scope is a module or
    smaller, so its verdict is the vector's.
  - **A complete program**, with `main`: the chapter's test-vector
    defaults and the vector's setup are expanded (hardware, keymap
    entries the vector does not show, library imports).

  A case is a module unless the vector needs a program to mean what it
  says:
  - the vector is dynamic, or a test block with a scenario, which runs
    on hardware and a keymap; a test block of assertions runs in a
    module (Rule 10.15);
  - its code has a keymap, a base or layer block, a binding, a hardware
    declaration, a scenario or `main`;
  - its check is one whose scope is the program or the keymap, such as
    the behaviors the keymap can start (Rule 5.14);
  - it names keys, or uses the program's types `PhysicalKey`,
    `InputSource` or `Half`, directly or through an outcome that binds
    an input source. In a module these need a keyset declaration or
    Rule 10.8, which step 1 does not have yet, so such cases are
    complete programs until then.
- **Expected errors are marked in the program**, with a comment
  `//~ error` at the end of each line on which an error is expected:

  ```
  const D2 = 200m;  //~ error
  ```

  The first diagnostic must be on the first marked line, and every marked
  line must have one, so that a mistake elsewhere in the expanded program
  cannot pass for the error the vector is about. A case whose verdict is
  `error` marks at least one line; any other case marks none. The marker
  is a comment, so the program means what the vector's code means.
- A **static** case has a `static` node: the property `verdict`
  (`accepted`, `warning` or `error`), the property `findings` (the
  number of findings, where the vector states it), and a child
  `warnings` whose arguments name the expected warnings:

  ```kdl
  static verdict=warning {
      warnings shadowed_builtin
  }
  ```
- TV 11.1 ("the examples parse") has `spec_examples` and no `.jobo`
  file: its program is every code block of chapters 3–11, as the
  vector says. Its children `exclude "11.3" "reason"` name the vectors
  whose verdict is a syntax error, each with a reason.
- A **dynamic** case has no runs. The runner reads the vector's
  timelines from the specification: each ` ```kdl ` block in the
  vector's section is one run, in order (a few vectors have a second,
  independent run after "Then, separately:"). A `run` node in a case
  file is an error.
- `outputs_in_words` marks a dynamic vector that states its outputs in
  words and has no timeline (TV 8.38). The case runs nothing.
- A **test-block** case has `test_block passes=#true` (or `#false`):
  whether the program's one test block passes.
- `boundary_only` marks a ch. 4 vector run only at the layer boundary
  (design §6.3).
- `waits_for "input boundary"` or `"delivery"` marks a dynamic vector
  that needs a component milestone 1 leaves out (design §2, §5.3):
  debouncing and Rule 4.13's re-stamping, or Rules 4.20–4.23's delivery
  (capacity, backlog, connection, suspend). The runner skips it with
  that reason; the drift check ignores the field. A vector whose
  timeline uses the vector notation of ch. 2 (`physical`, `delivered`,
  `either`, `arrives=`) waits for one of them: a run takes only the
  scenario subset, so a case that runs such a timeline fails.
- A node the format does not have, a node given twice, or an argument
  or property a node does not take is an error naming its line.

## Running the cases

```sh
cargo run -q -p jobo-cli -- conformance run
```

A case runs when every rule on its `follows_from` line, and every rule in
its `needs`, is listed in `implemented.toml`. `needs` lists the rules the
case's program relies on beyond the vector's Follows-from line: a
vector about coercions whose keymap calls `tap_or_hold` needs Rule 9.6,
one that declares `state` needs Rule 3.6. The drift check does not
compare `needs`. It is **skipped**, with the reason printed, when a
rule is missing, when it `waits_for` a component milestone 1 leaves out,
when it states `findings`, or when its program
is accepted but the interpreter does not run it yet. A static case that
runs **passes** when the verdict, the warnings and the marked error lines
match. A dynamic case runs each of its vector's timelines, read from the
specification: the timeline is read as a scenario's (Rule 11.21), the
program runs on the runtime, and it **passes** when the whole sequence
of outputs equals the timeline's `expect` nodes, in order (inside `kb`
and `cc` the order does not matter). A failure names the timeline's
first line in the chapter and the first output that differs; vector
notation in the timeline fails the case with the syntax error. A
dynamic case without a timeline fails, unless it says
`outputs_in_words`. A
test-block case runs its program's one test block, which **passes** when
the test passes or fails as `passes` says. The command
prints each failure and skip, then the counts per chapter, and exits with
1 if any case failed. CI runs it.

Until semantic analysis exists, a program's verdict is the parser's:
accepted when it has no syntax error.

## Drift check

```sh
cargo run -q -p jobo-cli -- conformance drift
```

It compares two texts: the specification's vectors and the suite's
files. It does not run anything; a program whose output differs from a
case's expectations is a failing test, reported by the case runner, not
a drift. It prints one line per drift and a count, and CI fails on any
drift:

| Drift (`drift.rs`) | Message | Meaning | Usual fix |
|---|---|---|---|
| `MissingCase` | `TV 5.6: no case file and not pending` | The specification has the vector, but the suite has neither its file nor a pending entry | Add the case file, or list the id in `pending.toml` |
| `UnknownVector` | `TV 5.99: ch05/tv-5-99.kdl names a vector the specification does not have` | A case file for a vector that does not exist (removed or renumbered) | Delete or rename the file |
| `PendingButPresent` | `TV 5.6: pending, but its case file exists` | The id is still pending although its file was added | Remove the id from `pending.toml` |
| `PendingUnknown` | `TV 5.99: pending, but the specification does not have it` | A pending entry for a vector that does not exist | Remove the id from `pending.toml` |
| `KindMismatch` | `TV 5.6: kind is Dynamic in the specification, Static in the case` | The case's `kind` disagrees with the vector's heading | Fix `kind` |
| `FollowsFromMismatch` | `TV 5.6: follows from [5.5, 5.6] in the specification, [5.5] in the case` | The case's `follows_from` disagrees with the vector's Follows-from line | Copy the line again |
| `NoTimeline` | ``TV 5.6: no timeline in the specification, and the case does not say `outputs_in_words` `` | A dynamic vector with a case has no ` ```kdl ` block, so its case would run nothing | Write the vector's timeline in the specification, or, if the vector states its outputs in words, add `outputs_in_words` to the case |
| `TimelineInSpec` | ``TV 5.6: the case says `outputs_in_words`, but the specification gives a timeline`` | The vector has a timeline now | Remove `outputs_in_words` |

The cases hold no runs, so the check compares no rows and needs no
allowlist: the runner takes every run from the specification.

It does not compare programs: the specification shows fragments, so a
case's program is checked by review.

## KDL check

```sh
cargo test -p jobo-conformance --test kdl
```

Rule 11.21 says that every timeline is a valid KDL document, and that
KDL reads it as the same nodes as Jobo does. Timelines are KDL so that
any KDL tool can read them. This test checks both statements against a
reference KDL v2 parser, the `kdl` crate. That crate is a
dev-dependency of `jobo-conformance` only. Jobo's own parser
(`jobo_syntax::parse_timeline`) does not use it.

It reads these timelines:
- the spec's ` ```kdl ` blocks;
- the timelines of the `scenario` blocks in the spec's other code
  blocks;
- the ` ```kdl ` blocks of `docs/implementation`;
- the scenarios of the `.jobo` files under `conformance/` and `std/`;
- the scenarios of the `.jobo` files directly in
  `crates/tools/jobo-cli/tests/programs/`.

It runs two checks:

1. **The `kdl` crate parses it.** Case files (`conformance/**/*.kdl`)
   take this check too. They hold strings, which timelines do not.
2. **Both parsers read the same structure.** Jobo's parser must read
   the timeline without a diagnostic, in vector mode (which accepts more
   than scenario mode). For `docs/implementation`, it reads it in
   scenario mode. Then both results are mapped to one plain form, and
   the two forms must be equal:

   ```text
   node  = name, arguments [value], properties [(name, value)], children: none | [node]
   value = word (text) | number (milliseconds)
   ```

   The two forms must agree on:
   - every node's name;
   - its arguments, in order;
   - its properties, names and values, in order;
   - whether it has a block of children, and, recursively, the children.

   A KDL identifier or string and a Jobo word or value path (`std.A`)
   are both a word. A KDL integer or decimal and a Jobo time are both a
   number of milliseconds: Jobo's `25.001` (25 001 µs) equals KDL's
   `25.001`.

   This catches text that is KDL but means something else to Jobo. For
   example, KDL reads `at 0 { press K0 release K1 }` as one node `press`
   with three arguments. Jobo refuses it (Rule 11.21: two nodes on one
   line need `;`). Were Jobo to read it as two inputs, check 1 would
   pass, and a KDL tool and Jobo would disagree about the timeline.

The check does not constrain Jobo's parser beyond that structure. It
does not compare:
- Jobo's syntax tree (times in µs, value paths as expressions);
- spans, diagnostics or error recovery;
- the distinctions KDL makes that the plain form drops: integer and
  decimal, identifier and string. KDL's type annotations, which
  timelines do not use, are not compared either.

It goes one way, and only over the files listed above. Jobo accepts a
subset of KDL: it refuses strings, keywords and type annotations, among
others (Rule 11.21). So `kdl` may read text that Jobo refuses. The test
does not check that the two parsers agree on every input. It checks
that, for every timeline in the repository, they agree.

Guards keep the test from passing on an empty walk. The number of
` ```kdl ` blocks must equal a separate count of fence lines. The number
of `scenario` blocks read in each module must equal a plain line count.
