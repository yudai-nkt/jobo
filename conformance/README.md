# Conformance suite

The specification's test vectors (`docs/spec/`) are written for readers:
a vector shows only what matters, against defaults its chapter states in
prose. This directory restates them for machines, one file per vector,
each complete. See the
[compiler design, §6](../docs/superpowers/specs/2026-12-08-jobo-compiler-design.md)
for why.

## Layout

```
conformance/
  chNN/tv-N-MM.toml      one case per vector (TV 5.6 → ch05/tv-5-06.toml)
  pending.toml           vectors that have no case file yet
  drift-allowlist.toml   dynamic vectors whose table the drift check cannot read
  implemented.toml       rules implemented so far, mirroring docs/implementation/order.md
```

Case files are added step by step, as the steps of `order.md` are
implemented. A vector's id leaves `pending.toml` when its file is added.

## Case files

```toml
id = "5.6"
kind = "dynamic"                              # static | dynamic | test-block
follows_from = ["5.5", "5.6", "5.7", "5.10"]  # the vector's Follows-from line
program = """
…complete program…
"""

[[runs]]                                      # one run per table of the vector
[[runs.rows]]
t = "0"
input = "press K0"

[[runs.rows]]
t = "70"
input = "release K1"
outputs = ["kb{LShift}", "kb{LShift, B}", "kb{LShift}"]
```

- `program` is **complete**: the chapter's test-vector defaults and the
  vector's setup are expanded (hardware, keyset, keymap entries the vector
  does not show, library imports).
- A **static** case has a `[static]` table: `verdict` (`accepted`,
  `warning` or `error`), `warnings` (names of the expected warnings), and
  `findings` (the number of findings, where the vector states it).
- A **dynamic** case has `runs`, one for each table of the vector, in
  order (a few vectors have a second, independent run after "Then,
  separately:"). Each run has `rows`: `t` in milliseconds of semantic time
  (fractions allowed), `input` (left out for a timer or a moment with no
  input), and `outputs` (left out for none). Inputs and outputs use the
  syntax of a test-block line (Rule 11.21), as the specification's tables
  do. A row the specification states only in words (a range of times,
  ch. 4's extra columns) is written out as the events it stands for.
- A **test-block** case has a `[test_block]` table with `passes`.
- `boundary_only = true` marks a ch. 4 vector run only at the layer
  boundary (design §6.3).

## Drift check

```sh
cargo run -q -p jobo-cli -- conformance drift
```

It reports, and CI fails on:

- a vector with neither a case file nor a pending entry, a case or pending
  entry for a vector the specification does not have, and a vector both
  pending and present;
- a case whose `kind` or `follows_from` differs from the vector's heading
  or Follows-from line;
- a dynamic case whose number of runs differs from the vector's number of
  tables, or whose rows differ from the table's (words in parentheses
  removed); and a table the check cannot read (time ranges, extra
  columns, inputs or outputs stated in words) that is not on the
  allowlist, or an allowlist entry no longer needed.

It does not compare programs: the specification shows fragments, so a
case's complete program is checked by review.
