# Milestone 1 Roadmap

**Spec:** [docs/superpowers/specs/2026-12-08-jobo-compiler-design.md](../specs/2026-12-08-jobo-compiler-design.md)

Milestone 1: on a development machine, the conformance cases of step 1
of `docs/implementation/order.md` pass (without the input boundary and
delivery, design §5.3). Counted from the specification's Follows-from
lines, 184 test vectors fall in that set: 146 static, 32 dynamic, 6 test
blocks. The test-block vectors stay skipped, since test blocks are a
later item.

The milestone is too large for one plan. It is split into five plans,
each ending in working, tested software and one or more pull requests.
Each later plan is written when the one before it is merged, so it can
build on the code as it is.

| Plan | Delivers | Conformance cases it adds and makes pass |
|---|---|---|
| 1. Workspace and conformance infrastructure | Cargo workspace, CI, the case format, the reader of the specification's vectors, the drift check, `jobo conformance drift` | none run yet; every vector is on the pending list |
| 2. Syntax | Lexer, parser and syntax tree for ch. 11 (constructs of step 1), syntax diagnostics, `jobo check` for syntax, the case runner | ch. 11 static vectors that are about syntax |
| 3. Semantic analysis | Names, types and coercions, effects, compile-time evaluation, the step-1 static checks of chapters 4, 6, 7, 8 and 10, the simulated MCU in `std.mcu` | the remaining static vectors of step 1 |
| 4. Runtime | `jobo-runtime` (`no_std`): queue, steps and timers, deferring and replay, claims and reports, with a test double for behaviors | none directly; unit tests derived from chapters 3 and 5 |
| 5. IR and interpreter | Lowering to IR, `jobo-interp`, `jobo run`, the dynamic case runner | the dynamic vectors of step 1; the `order.md` timeline |

Plan 4 depends only on plan 1, so it may be done before plan 3.
