# Jobo Language Specification Writing Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Write the Jobo language specification in `docs/spec/`, one chapter at a time, each settled in discussion with the owner and approved by them.

**Architecture:** One Markdown file per chapter, numbered in reading order, drafted in the order 1 (principles) → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11 → 2 (notation and reading guide); the MVP-subset chapter was dropped after the standard library (see Task 9). Chapters are numbered as of 2026-12-07, when the notation and reading guide became ch. 2 and the chapters after it moved up by one. Every chapter follows one shared template (defined in Task 1) and carries its own "tests": conformance test vectors, negative examples, a checklist self-review, and a fresh-reader check. Each chapter is a branch and a pull request; the owner approves by merging.

**Tech Stack:** Markdown, git, GitHub (`gh`). No compiler code.

**Spec:** `docs/superpowers/specs/2026-11-24-jobo-language-spec-design.md`

## Global Constraints

- All committed documents are in English; all conversation with the owner is in Japanese.
- Location: `docs/spec/`, one file per chapter, file names `NN-kebab-name.md` (Task 1 fixes the names).
- Every precise rule has a plain-English reading next to it.
- Syntax before ch. 11 is illustrative and labeled as such.
- ~~The MVP is described by a hardware profile, never by a product name.~~ Revised: the MVP is planned outside the specification, and only keyboard product names are excluded.
- No compiler code, scaffolding, or dependencies.
- Decisions from the design doc §2 and §4 are settled; reopen one only if the owner raises it.
- Each chapter starts with a discussion of the open questions it touches (design doc §8), one question at a time, in plain language; the owner is new to language implementation.
- Branches: `docs/spec-chNN-<kebab-summary>` off `main`; one PR per chapter; Claude never merges.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; PR bodies end with `🤖 Generated with [Claude Code](https://claude.com/claude-code)`.
- Do not use `grep`/`rg` without the owner's permission (owner's CLAUDE.md).
- Committed documents never name an existing framework's pitfalls (QMK, ZMK, RMK, …); pain points are described generically. Naming them in discussion with the owner is fine.
- Both kinds of vectors are essential in every chapter: **intended behavior works** (e.g. keycode/layer width limits do not exist: any keycode as tap or hold, any layer anywhere) **and wrong programs are rejected** with a static error. Neither replaces the other.

## Chapter Procedure (every chapter task follows it)

1. **Branch:** `git switch main && git pull && git switch -c docs/spec-chNN-<summary>`.
2. **Survey, then discuss:** first research design- and architecture-level limits (not bugs, not missing features) of QMK, ZMK and RMK relevant to this chapter, and present them to the owner in conversation only (never committed by name). Then raise the chapter's open questions, one at a time, each with concrete options, trade-offs and a recommendation. Record each answer.
3. **Write vectors first:** before the rules, write the chapter's test vectors and negative examples from the agreed answers (the "failing test": rules that would satisfy them do not exist yet).
4. **Draft rules** so every vector and negative example follows from them.
5. **Self-review** against the checklist in `docs/spec/README.md` (Task 1). Fix inline.
6. **Fresh-reader check:** dispatch a fresh subagent: "You are a compiler engineer. Read `docs/spec/README.md`, the approved chapters, and `<this chapter>`. List only the places where you would have to guess to implement this chapter, ranked; check that every test vector follows from the rules." Fix minor findings yourself (mark them as Claude's call in the chapter); bring owner-only questions in one message.
7. **Update** `docs/spec/README.md` status table and, if open questions were settled, strike them in the design doc §8 with a pointer to the chapter.
8. **Commit, push, open PR** (`gh pr create`), and give the owner the PR link with a 5-line Japanese summary and the list of Claude's calls.
   The PR body carries a **review guide** that sorts the chapter's sections into *must read* (Claude's calls not discussed with the owner, revisions of earlier chapters, anything with a choice the owner has not seen), *skim* (agreed decisions written up as rules) and *may skip* (mechanical test vectors and examples already checked by the fresh-reader review). Chapters are long; the owner's review time goes to what only the owner can judge.
9. **Owner approval** = owner merges the PR. Address review comments before that.

---

### Task 0: Merge the design branch

- [ ] **Step 1:** Ask the owner to merge `docs/language-spec-design` into `main` (open a PR with `gh pr create --base main` if they want one). Later branches start from `main`.
- [ ] **Step 2:** Verify: `git switch main && git pull && git log --oneline | head -3` shows the design-doc commits.

### Task 1: Spec skeleton and conventions

**Files:**
- Create: `docs/spec/README.md`

**Interfaces:**
- Produces: chapter file names; the chapter template; the rule format; the test-vector format; the MVP marking; the self-review checklist; the status table. Every later task uses these verbatim.

- [ ] **Step 1: Discuss** with the owner (in Japanese): show one sample test vector and one sample rule with its plain-English reading in the proposed format; ask if it is readable on GitHub.
- [ ] **Step 2: Write `docs/spec/README.md`** containing:
  - Chapter list with file names: `01-introduction.md`, `03-domain-model.md`, `04-hardware-layer.md`, `05-behavior-semantics.md`, `06-effects.md`, `07-types-and-static-analysis.md`, `08-keymaps-and-layers.md`, `09-standard-library.md`, `10-program-structure.md`, `11-concrete-syntax.md`; `02-notation.md` was added later, and the planned `11-mvp-subset.md` was dropped.
  - Chapter template sections: *Overview (for the reader)*, *Concepts*, *Rules*, *Examples*, *Negative examples*, *Test vectors*, *MVP*, *Decisions and Claude's calls*, *Open questions left*.
  - Rule format: a heading `### Rule <ch>.<n>: <name>`, the precise statement, then `*Reading:* <plain English>` (not a blockquote).
  - Dynamic test-vector format:

    ```
    **TV <ch>.<n> — <title>**
    Setup: <declarations, illustrative syntax>
    | t (ms) | input          | output            |
    |-------:|----------------|-------------------|
    | 0      | press K0       | —                 |
    | 120    | release K0     | tap Bspc          |
    ```
  - Static test-vector format: `**TV <ch>.<n>** — program snippet — expected: error | warning | accepted, with reason`.
  - MVP marking: `[MVP core]`, `[MVP stretch]`, unmarked = full vision.
  - Self-review checklist: every rule has a reading; every rule is exercised by at least one test vector; every test vector follows from the rules; every term used is defined here or in an approved chapter; boundary cases covered (same timestamp, exactly at a timeout, empty input); relevant pain points are covered by examples or vectors without naming any framework; MVP marks present; no product names; syntax labeled illustrative.
  - Status table: chapter | status (not started / discussing / in PR / approved) | PR link.
- [ ] **Step 3: Verify** the README renders on GitHub (push branch, open the file URL) and the sample vector table renders as a table.
- [ ] **Step 4: Commit, push, PR** per Chapter Procedure steps 8–9 (branch `docs/spec-conventions`).

### Task 1b: Ch. 1 Introduction — purpose and design principles

**Files:** Create `docs/spec/01-introduction.md`; Modify `docs/spec/README.md`.

**Interfaces:**
- Produces: numbered design principles (`Principle 1.n`) that every later chapter is checked against (README checklist).

- [ ] **Step 1: Write** the chapter's Overview (purpose of Jobo, scope) and the design principles from design doc §2, each under a heading `### Principle 1.n: <name>` with a reading and one concrete consequence for the spec. Leave a placeholder section *Notation guide (completed last)*.
- [ ] **Step 2: Verify** every principle in design doc §2 appears, and nothing in the chapter contradicts design doc §4.
- [ ] **Steps 3–7:** Chapter Procedure 5–9 (branch `docs/spec-ch01-principles`).

### Task 2: Ch. 3 Domain model

**Files:** Create `docs/spec/03-domain-model.md`; Modify `docs/spec/README.md` (status).

**Interfaces:**
- Consumes: Task 1 conventions.
- Produces: the defined terms every later chapter uses: physical key (position), keycode, event, action, time/duration, state, layer, report (keyboard, consumer; pointer reserved), host input events.

- [ ] **Step 1: Discuss** design doc §8 "Domain model": what a keycode is (is `+` its own key or Shift with `=`? distinct value vs combination type); structure and scope of state; layer vs state; action vs effect; duration unit, precision, comparison.
- [ ] **Step 2: Write test vectors first**, at least: TV showing a physical key and a keycode are distinct (same key emits different codes on two layers); TV of a tap-hold key whose tap is `+` and hold is LCtrl: tapping outputs `+` (no width limit exists); TV of a layer-plus-modifier key on layer 17 activating layer 17; TV for host input (Caps Lock LED event arriving).
- [ ] **Step 3: Draft** Concepts and Rules so the vectors follow.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 3: Ch. 4 Hardware layer

**Files:** Create `docs/spec/04-hardware-layer.md`; Modify `docs/spec/README.md`.

**Interfaces:**
- Consumes: ch. 3 terms (physical key, event, time).
- Produces: hardware declaration kinds (MCU, scan method, pins, debounce, layout, encoder, split); the **layer-boundary contract** (timestamp precision, delivery latency, encoder step events) that ch. 5 cites.

- [ ] **Step 1: Discuss** §8 "Hardware layer": timestamp-precision/latency contract (incl. low-power scanning); encoder step events; extra switches and simple LEDs in the MVP profile.
- [ ] **Step 2: Write test vectors first**, static, at least: pin used twice → error; pin absent on the MCU → error; charlieplex with more keys than n(n−1) → error; round-robin matrix without diodes → error; layout not covering every scanned position → error; direct-pin declaration matching the MVP profile → accepted. Dynamic: encoder clockwise step yields one event.
- [ ] **Step 3: Draft** validity rules per scan method (direct pin `[MVP core]`, matrix, round-robin incl. low power, charlieplex) and the contract.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 4: Ch. 5 Behavior semantics

**Files:** Create `docs/spec/05-behavior-semantics.md`; Modify `docs/spec/README.md`.

**Interfaces:**
- Consumes: ch. 3 terms; ch. 4 contract.
- Produces: process/behavior, `await`, pending, committed, buffer, the single composition mechanism (delivery order, buffering, commit, cancellation), time-boundary rules, the finite-state lowering restrictions. Informal effect names used here are the list ch. 6 must formalize.

- [ ] **Step 1: Discuss** §8 "Behavior semantics": delivery order when several behaviors wait; fate of buffered events at resolution; buffer bound and overflow; same-timestamp ordering; each time-boundary case (start of timing, exactly at the timeout, release after hold, effect of other keys). Use timelines, not notation.
- [ ] **Step 2: Write test vectors first**, at least: the Backspace reference behavior (design doc §4.4), every branch including "repeat then another key → stop, act as Shift"; release exactly at the timeout; two tap-hold keys rolled; tap-hold on A + combo on A+S, both when the combo completes and when it does not; same-timestamp press of two keys; buffer overflow.
- [ ] **Step 3: Draft** a short primer on reading small-step rules, then the rules (first candidate: small-step operational semantics) and the lowering restrictions (no unbounded recursion/loops, bounded buffering).
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 5: Ch. 6 Effects

**Files:** Create `docs/spec/06-effects.md`; Modify `docs/spec/README.md`.

**Interfaces:**
- Consumes: informal effect names from ch. 5.
- Produces: effect catalog (at least emit, await/wait, buffer, repeat, layer change, built-ins such as bootloader jump) and the effect notation in types that ch. 7 uses.

- [ ] **Step 1: Discuss** §8 "Effects", "Language vs implementation boundary" (effects) and "Toolchain" (test): full catalog; user-defined effects or not; annotation-only vs algebraic effects with handlers; whether tests are a language construct with simulated time and replaceable output; notation direction (e.g. `~tx -> unit`).
- [ ] **Step 2: Write test vectors first**, static: a pure function that emits → error; a behavior whose type omits an effect it performs → error; a declared-but-unused effect → decide warning or accepted with the owner.
- [ ] **Step 3: Draft** the catalog, each effect's meaning by reference to ch. 5 rules, and how effects appear in types.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 6: Ch. 7 Types, core language, static analysis

**Files:** Create `docs/spec/07-types-and-static-analysis.md`; Modify `docs/spec/README.md`.

**Interfaces:**
- Consumes: ch. 3 terms, ch. 5 behaviors, ch. 6 effect notation.
- Produces: primitive types, functions, enums, records, pattern matching with exhaustiveness, behaviors as values, compile-time evaluation, name resolution; the static-analysis catalog with each finding classed error / warning / resolved by rule.

- [ ] **Step 1: Discuss** §8 "Types and static analysis", "Runtime errors" and "Language vs implementation boundary" (type inference, memory): type-system form, where annotations are required (keep the design extensible to HM-style inference in case generics are added later); value semantics — first walk the owner through the pros and cons of copying values in detail (owner's explicit request), then decide whether aliasing/mutation is visible; which conflict/timing/reachability properties are errors vs warnings; whether runtime failures exist and, if so, as which effect.
- [ ] **Step 2: Write test vectors first**, static, at least: any keycode accepted as tap or hold and any layer accepted anywhere (no width limits); non-exhaustive match on awaited events → error; closure capture → error; unbounded loop/recursion → error; unreachable branch → warning; tap-hold on A + combo on A+S → accepted (resolved by rule); conflicting declarations on the same key in the same layer → error.
- [ ] **Step 3: Draft** typing rules with readings and the analysis catalog.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 7: Ch. 8 Keymaps and layers

**Files:** Create `docs/spec/08-keymaps-and-layers.md`; Modify `docs/spec/README.md`.

**Interfaces:**
- Consumes: ch. 4 layout, ch. 5–7.
- Produces: keymap declaration (desugaring to behaviors), layer model, arity checks against the layout.

- [ ] **Step 1: Discuss** §8 "Layers": stack vs set; momentary/toggle/default; layer change while behaviors are pending.
- [ ] **Step 2: Write test vectors first**: keymap arity ≠ layout → error; momentary layer press/release timeline; layer released while a tap-hold on that layer is pending; encoder mapped to volume up/down `[MVP core]`.
- [ ] **Step 3: Draft** rules, including the desugaring of `layer Base { A -> B }`-style declarations.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 8: Ch. 9 Standard library

**Files:** Create `docs/spec/09-standard-library.md`; Modify `docs/spec/README.md`, and earlier chapters if gaps are found.

**Interfaces:**
- Consumes: ch. 5–8.
- Produces: library behaviors written in Jobo: tap-hold policies (Permissive Hold, Chordal Hold, Flow Tap equivalents), Key Override, Combo, Tap Dance, One-shot, Leader, Auto Shift, and the Backspace example.

- [ ] **Step 1: Discuss** §8 "Timing tuning", "Combos", "Key Overrides": how timeouts are expressed and tuned; the Key Override abstraction (observing held modifiers; fate of the overridden modifier).
- [ ] **Step 2: Write test vectors first**, one or more per library behavior, using existing frameworks' documented behavior as the expected output where the owner agrees (without naming the framework in the chapter).
- [ ] **Step 3: Write each behavior in illustrative Jobo.** Any behavior that cannot be written is a gap: stop, report it to the owner, and fix the earlier chapter in this same branch.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 9: MVP subset chapter — dropped

*Dropped (owner, 2026-12-03):* the MVP is a plan for where implementation starts, not part of the language. The MVP tags, sections and this chapter were removed from the specification; the order of implementation is planned in `docs/implementation/order.md`, and the language rules found in the discussion became Rules 7.26 and 7.27 (with the bound on claims that Rule 7.27 required). The original steps are kept below for the record.

**Files:** Create `docs/spec/11-mvp-subset.md`; Modify `docs/spec/README.md`.

- [ ] **Step 1: Discuss** whether the stretch items (layers, tap-hold) stay in the MVP.
- [ ] **Step 2: Write** the MVP hardware profile and a list of every `[MVP core]`/`[MVP stretch]` rule by chapter; one end-to-end TV: a small macropad program (direct pin, a few keys, encoder → volume) with a timeline.
- [ ] **Step 3: Verify** every rule the end-to-end TV depends on is marked MVP; every MVP-marked rule appears in the list.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 10: Ch. 10 Program structure and modules

**Files:** Create `docs/spec/10-program-structure.md`; Modify `docs/spec/README.md`.

- [ ] **Step 1: Discuss** §8 "Modules" and "Toolchain" (LSP, test): organizing keyboards, keymaps, shared libraries; sharing code across keyboards without generated headers; every name resolvable by tools without build-time generation; where tests live.
- [ ] **Step 2: Write test vectors first**: two keyboards importing one shared keymap module → accepted; name clash between modules → error; a keymap module referring to a hardware declaration it does not import → error.
- [ ] **Step 3: Draft** rules.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 11: Ch. 11 Concrete syntax

**Files:** Create `docs/spec/11-concrete-syntax.md`; Modify every chapter whose examples change; Modify `docs/spec/README.md`.

- [ ] **Step 1: Discuss** syntax direction with the owner, showing the same three programs (Backspace behavior, a keymap with a layer, a hardware declaration) in two or three candidate styles. Then discuss the grammar formalism (EBNF, PEG, or other) against ambiguity, readability, and fit with parser/editor tooling; and formatter/LSP friendliness (one canonical layout, comments attached to nodes, error recovery).
- [ ] **Step 2: Write** the grammar in the chosen formalism with a reading per production.
- [ ] **Step 3: Verify** every example and test vector in chapters 3–10 parses under the grammar (manual walk, chapter by chapter); rewrite them to the final syntax and drop the "illustrative" labels.
- [ ] **Steps 4–8:** Chapter Procedure 5–9.

### Task 12: Ch. 2 Notation and reading guide

**Files:** Create `docs/spec/02-notation.md` (first drafted inside `01-introduction.md`, then split off; chapters 2–10 were renumbered 3–11); modify `docs/spec/README.md`.

- [ ] **Step 1: Write** the notation guide covering every notation used in chapters 3–11, and a reading guide; re-check every principle still holds across the approved chapters.
- [ ] **Step 2: Verify** every notation used anywhere in the spec is explained in the guide.
- [ ] **Steps 3–7:** Chapter Procedure 5–9.

---

## Review Focus

- **Cross-chapter drift:** a term or rule redefined differently in a later chapter, or a chapter deviating from a ch. 1 principle. The fresh-reader check in every chapter is given all approved chapters; Task 8 and Task 11 explicitly reopen earlier chapters.
- **Vectors that contradict rules:** a test vector whose expected output does not follow from the rules. Checklist item and fresh-reader prompt both require checking each vector.
- **Happy-path-only timing:** rules silent on same-timestamp events, events exactly at a timeout, or no input at all. Checklist item "boundary cases"; Task 4 Step 2 names them.
- ~~**MVP subset referencing non-MVP rules:** the MVP cannot be built because a required rule is unmarked. Task 9 Step 3.~~ (The MVP is planned outside the specification.)
- **Owner cannot follow a chapter:** rules without readings or jargon left unexplained. Checklist item "every rule has a reading"; owner approval per PR.
