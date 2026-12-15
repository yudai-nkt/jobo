# Milestone 3 Roadmap

**Spec:** [docs/superpowers/specs/2026-12-08-jobo-compiler-design.md](../specs/2026-12-08-jobo-compiler-design.md),
[docs/implementation/order.md](../../implementation/order.md)

Milestone 3: on a development machine, three of `order.md`'s "later,
not yet ordered" items pass their conformance cases:
- test blocks (Rule 6.12);
- the host-layout constants, `us` and `jis` (Rule 9.3);
- warnings, the build report and warning control (Rules 6.6, 7.21–7.25, the `shadowed_builtin` warning of 7.17, the `unused_layer` warning of 8.10, and 8.11).

Counted from `pending.toml` and the Follows-from lines, they add about 35
test vectors.

## Why

Milestone 2 ended with steps 1–3 passing (2026-12-14). The owner chose
these items next, over the device work, the remaining keymap features
(residents, claim-change events, output mappings) and the open issues.
The milestone 2 roadmap had named them as the cheap and useful ones:
- test blocks let a program, and the standard library, carry their own tests;
- `us` lets a keymap write characters (`us.Colon`) instead of a host key and Shift;
- warnings find mistakes that are not errors, such as a layer with no way back.

## Goals and non-goals

- **Goal:** every pending vector whose missing rules are among the ones
  above runs and passes, except those that also need something listed
  below.
- **Not in this milestone:**
  - scenarios in modules other than the entry module (Rule 10.15,
    TVs 10.27–10.30): they need keysets declared apart from hardware
    and several user modules. Assertions there are in plan 1
    (owner's choice, 2026-12-15);
  - the device work, residents and flow tap, claim-change events,
    output mappings and key overrides, as before.

  Their cases stay pending or skipped.
- **As before:**
  - The milestone ends with working software: the conformance runner
    decides it.
  - A plan is cut by feature, not by layer of the compiler.
  - Each plan is written once the one before it is merged.

## Plans

| Plan | Delivers | Vectors |
|---|---|---|
| 1. Test blocks | `test` blocks: assertions in any checked module, scenarios in the entry module, their static checks, and a run that stops at the end of the run (Rule 6.12). The parser has them already; sema reports them as left out today. How the CLI runs them is decided in the plan. | TVs 6.36–6.42, 7.7, 7.10, 7.11, 7.15, 7.44, 7.48 |
| 2. Host-layout constants | The `us` and `jis` modules' characters, with and without Shift (Rule 9.3). `jis` is in after all: it passes unchanged (plan 2) | TVs 9.3, 9.4, 9.5, 7.57 |
| 3a. Warning control and simple warnings | `@expect` and promotion to errors (Rule 7.25), the build report (Rule 7.24), unused effects (Rule 6.6), `shadowed_builtin` (Rule 7.17), `unused_layer` (Rule 8.10) | TVs 6.11, 6.12, 7.19, 7.36, 7.37, 7.46, 7.56, 8.14, 8.15 |
| 3b. Warnings by analysis | Unreachable code, ineffective mappings and unused variables (Rule 7.21), stuck states (Rule 7.22), sustained report overproduction (Rule 7.23), stuck elements of a set (Rule 8.11) | TVs 7.29–7.35, 7.58, 8.18, 8.36, 8.37, 8.44 |

The order is the owner's (2026-12-14). Test blocks come first because
they run the most vectors and let later plans write tests in Jobo. Plan
3b may split again when it starts: Rules 7.22 and 8.11 analyse the
whole program.

Plan 1 settles what PR #75 left open: a test block's run stops at the
end of the run (Rule 6.12), while `jobo run` simulates the keyboard and
goes on after `reset`.
