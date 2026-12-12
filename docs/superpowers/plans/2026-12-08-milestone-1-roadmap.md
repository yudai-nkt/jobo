# Milestone 1 Roadmap

**Spec:** [docs/superpowers/specs/2026-12-08-jobo-compiler-design.md](../specs/2026-12-08-jobo-compiler-design.md)

Milestone 1: on a development machine, the conformance cases of step 1
of `docs/implementation/order.md` pass (without the input boundary and
delivery, design §5.3). Counted from the specification's Follows-from
lines, 184 test vectors fall in that set: 146 static, 32 dynamic, 6 test
blocks. The test-block vectors stay skipped, since test blocks are a
later item.

The milestone is too large for one plan. It is split into plans,
each ending in working, tested software and one or more pull requests.
Each later plan is written when the one before it is merged, so it can
build on the code as it is.

| Plan | Delivers | Conformance cases it adds and makes pass |
|---|---|---|
| 1. Workspace and conformance infrastructure | Cargo workspace, CI, the case format, the reader of the specification's vectors, the drift check, `jobo conformance drift` | none run yet; every vector is on the pending list |
| 2. Syntax | Lexer, parser and syntax tree for ch. 11 (constructs of step 1), syntax diagnostics, `jobo check` for syntax, the case runner | ch. 11 static vectors that are about syntax |
| 3a. Names and types | `jobo-sema`: the standard library's modules, names, the program's keyset types, types with inference and coercions, the feature gate (Rule 7.26) | static vectors of ch. 3, 7, 10 and 11 about names and types |
| 3b. Effects and static checks | Effects (ch. 6), compile-time evaluation and saturation, key intents, function declarations, exhaustiveness and termination, the static rules of ch. 5 | the rest of ch. 3, 5, 6 and 7 in step 1 |
| 3c. Hardware and keymaps | Hardware (ch. 4), keymaps and grids (ch. 8), keymap totality, program assembly (Rules 10.8–10.13), `intrinsic.mcu` with `Virtual` (Rule 10.10) | ch. 4, 8 and 10 in step 1 |
| 4. Runtime | `jobo-runtime` (`no_std`): queue, steps and timers, deferring and replay, claims and reports, with a test double for behaviors | none directly; unit tests derived from chapters 3 and 5 |
| 5. IR and interpreter | Lowering to IR, `jobo-interp`, `jobo run`, the dynamic case runner | the dynamic vectors of step 1; the `order.md` timeline |

Plan 4 depends only on plan 1, so it may be done before plan 3. Plan 3 was
split into three parts when it was planned (118 static vectors outside
ch. 11), each written after the one before is merged.

**Status (2026-12-12): done.** Plan 4 was carried out as 4a only (its
step-3 parts went to milestone 2), plan 5 as 5a and 5b, and plan 6
(library lowering, interpreter faults, failure messages on stderr)
closed what plans 4a and 5 left open. Milestone 2 continues in
[2026-12-12-milestone-2-roadmap.md](2026-12-12-milestone-2-roadmap.md).
