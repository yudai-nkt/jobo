# Milestone 2 Roadmap

**Spec:** [docs/superpowers/specs/2026-12-08-jobo-compiler-design.md](../specs/2026-12-08-jobo-compiler-design.md),
[docs/implementation/order.md](../../implementation/order.md)

Milestone 2: on a development machine, the conformance cases of steps
1–3 of `order.md` pass: layers (step 2) and tap-hold (step 3), on top of
milestone 1's fixed keymap. Counted from the specification's Follows-from
lines, steps 2 and 3 add about 78 test vectors (63 dynamic, 15 static).

## Why

The owner has the first target's parts but will not assemble the device
yet (2026-12-12). So this milestone widens the language rather than
moving to the device. With layers and tap-hold, most keymaps people use
day to day can be written and run in `jobo run`.

## Goals and non-goals

- **Goal:** every case of steps 1–3 runs and passes, except those that
  also need something listed below.
- **Not in this milestone:**
  - the device work: the input boundary, delivery, Rule 7.27's bounds,
    the back end;
  - the "later, not yet ordered" items of `order.md`: test blocks,
    warnings, the `us` constants, resident behaviors, output mappings,
    claim-change events, and several modules.

  Their cases stay skipped. A milestone after this one may take the
  cheap and useful ones (test blocks, `us`, warnings) together.
- **As in milestone 1:**
  - The milestone ends with working software: the conformance runner
    decides it, not a checklist.
  - A plan is cut by feature, not by layer of the compiler. It goes
    through the front end, the IR, the interpreter and the runtime, as
    far as its feature needs.

## Plans

Each plan is written once the one before it is merged, so it can build
on the code as it is.

| Plan | Delivers | Decided at its start |
|---|---|---|
| 1. Tapping an output item | `tap x` for output items and key intents (Rules 3.15, 5.11, first paragraph); claims, taps and takes in the functions a behavior calls. Tapping a behavior is checked but reported as left out. | — |
| 2a. Shared state | Shared state (Rule 3.6) and scoped writes (Rule 6.7), owned by the runtime | Owner: the runtime (decided 2026-12-12, as design §5.2 says) |
| 2b. Layers (step 2) | Layer blocks, chains, scoped adds (Rules 8.6–8.10, without the `unused_layer` warning) | — |
| — | Issue #52 settled, as a specification PR: whether tapping a behavior is a form of `become` | — |
| 3+. Tap-hold (step 3) | Deferring and replay (Rules 5.6–5.8, 5.13); `become` and tapping a behavior (Rules 5.10, 5.11); function types and values (Rule 7.13); the library's tap-hold behaviors (Rules 9.4–9.7); user types across modules | How to split it: likely two or three plans (the runtime's deferring and `become`; function values; the library) |

`order.md` lets steps 2 and 3 come in either order. Layers come first
here because they are smaller and touch the runtime less. The cases that
need both (a layer-tap key) are checked when the last plan merges.
