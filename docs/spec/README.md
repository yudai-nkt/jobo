# Jobo Language Specification

This directory holds the specification of Jobo, a programming language for
keyboard firmware. It is written chapter by chapter; see
[the design of this specification](../superpowers/specs/2026-11-24-jobo-language-spec-design.md)
for its intent, scope and decisions.

## Chapters

Chapters are numbered in reading order. They are drafted in a different
order: ch. 1's purpose and design principles first, then
2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10, and finally ch. 1's notation and
reading guides. The status table below tracks progress.

The design principles in ch. 1 are the yardstick for every other chapter.
A chapter that needs a principle changed does not deviate silently: the
change is made as a revision of ch. 1 and approved by the owner.

How programs are laid out is not part of the language. The layout the
official formatter produces is described in the non-normative
[formatting guide](../style/formatting.md).

| # | File | Topic | Status | PR |
|--:|------|-------|--------|----|
| 1 | `01-introduction.md` | Purpose, design principles, notation guide | approved (principles; notation guide comes last) | [#3](https://github.com/yudai-nkt/jobo/pull/3) |
| 2 | `02-domain-model.md` | Physical keys, output items and key intents, events, time, claims and reports, state, keymaps, activations | approved | [#4](https://github.com/yudai-nkt/jobo/pull/4) |
| 3 | `03-hardware-layer.md` | Hardware declarations, scan methods, layer-boundary contract | approved | [#5](https://github.com/yudai-nkt/jobo/pull/5) |
| 4 | `04-behavior-semantics.md` | Behaviors as processes, pending/committed, composition, time | approved | [#7](https://github.com/yudai-nkt/jobo/pull/7) |
| 5 | `05-effects.md` | Effect catalog and effects in types | approved | [#8](https://github.com/yudai-nkt/jobo/pull/8) |
| 6 | `06-types-and-static-analysis.md` | Types, core language, static checks | approved | [#9](https://github.com/yudai-nkt/jobo/pull/9) |
| 7 | `07-keymaps-and-layers.md` | Keymaps and layers | approved | [#10](https://github.com/yudai-nkt/jobo/pull/10) |
| 8 | `08-standard-library.md` | Behaviors written in Jobo (tap-hold policies, combos, …) | approved | [#11](https://github.com/yudai-nkt/jobo/pull/11) |
| 9 | `09-program-structure.md` | Modules and program organization | in PR | [#14](https://github.com/yudai-nkt/jobo/pull/14) |
| 10 | `10-concrete-syntax.md` | Grammar | in PR | [#15](https://github.com/yudai-nkt/jobo/pull/15) |

Status values: `not started`, `discussing`, `in PR`, `approved`.

The specification has no MVP subset. The order in which the language is
implemented is planned outside it, in
[`docs/implementation/order.md`](../implementation/order.md).

## Chapter template

Every chapter uses these sections, in this order. A section may say
"None." but is not omitted. A chapter may add chapter-specific sections
after the last one (e.g. ch. 1's notation guide).

1. **Overview** — what the chapter is about and why it matters, for the
   target reader: a fluent programmer who has not designed or implemented a
   programming language.
2. **Concepts** — the terms the chapter introduces, each with a short
   definition. Terms from earlier chapters are linked, not redefined.
3. **Rules** — the precise statements (format below).
4. **Examples** — programs or timelines that show the rules at work.
5. **Negative examples** — programs that must be rejected, and why.
6. **Test vectors** — conformance cases (format below).
7. **Decisions and Claude's calls** — what was decided with the owner, and
   what Claude decided alone (so the owner can check it).
8. **Open questions left** — what this chapter deliberately leaves open.

## Rule format

Each rule has a number, a name, a precise statement, and a
*Consequences* paragraph: what follows from the rule for programs and for
later chapters. A rule also has a plain-English *Reading* wherever the
target reader needs one, and always when it is stated in formal notation
(Principle 1.13); a reading assumes programming knowledge but not
programming-language theory. (Ch. 1 states principles, each with its
consequences, without readings.)

> **Rule 4.3 (Release before timeout).** If a behavior is awaiting
> `first_of(release(k), after(d))`, and `release(k)` arrives at time
> *t* ≤ *t₀* + *d*, where *t₀* is when the wait began, then the `release(k)`
> branch is taken at time *t*.
>
> *Reading:* If you let go of the key before the time limit, the behavior
> treats it as a release, at the moment you let go.
>
> *Consequences:* a tap is recognized as soon as the key is released;
> nothing waits for the timeout to expire.

(Illustrative only; the real rule is decided in ch. 4.)

The samples in this README are shown as quotations. In chapters, rules and
test vectors are ordinary content, not quotations: each rule or principle
gets its own heading (e.g. `### Rule 4.3: Release before timeout`)
followed by its statement, its *Reading* if it has one, and its
*Consequences*.

## Test vector format

Test vectors are numbered `TV <chapter>.<n>`. Each states its kind.

### Dynamic test vectors

A setup, then a table of timed inputs and the expected outputs. Times are in
milliseconds from the first event. `—` means no output.

> **TV 4.1 — Tap-hold key tapped quickly** *(dynamic)*
>
> Setup:
> `K0 => tap_or_hold(tap: Backspace, hold: LShift, term: 200ms)`
>
> | t (ms) | input      | expected output |
> |-------:|------------|-----------------|
> | 0      | press K0   | —               |
> | 120    | release K0 | tap `Backspace` |
>
> Follows from: Rule 4.3.

### Static test vectors

A program and the verdict the compiler must reach: **error**, **warning**,
or **accepted**, with the reason. **Accepted** assumes an implementation
that leaves out no feature the program uses (Rule 6.26).

> **TV 6.1 — Same key declared twice in one layer** *(static)*
>
> ```
> layer nav_keys {
>   K0 => A;
>   K0 => B;
> }
> ```
>
> Expected: **error** — `K0` has two conflicting entries in `nav_keys`.
>
> Follows from: Rule 6.x.

### Test-block test vectors

A Jobo `test` block (ch. 5) and whether the test passes or fails. Used
where the test runner itself is specified.

Every chapter includes both vectors showing that **intended behavior
works** and vectors showing that **wrong programs are rejected**.

## Self-review checklist

Before a chapter goes to review, check:

- [ ] Nothing in the chapter deviates from the design principles in ch. 1
      (or a revision of ch. 1 is proposed alongside).
- [ ] Every rule has *Consequences*; every rule in formal notation, and
      every other rule the target reader needs explained, has a *Reading*
      pitched at a fluent programmer (not a beginner).
- [ ] Every rule is exercised by at least one test vector.
- [ ] Every test vector follows from the rules (its "Follows from" line is
      correct).
- [ ] Both kinds of vectors exist: intended behavior works, wrong programs
      are rejected.
- [ ] Every term used is defined in this chapter or in an approved chapter.
- [ ] Boundary cases are covered: events with the same timestamp, events
      exactly at a timeout, no input at all.
- [ ] Relevant pain points of existing firmware are covered by examples or
      vectors, without naming any framework.
- [ ] No keyboard product names.
- [ ] Examples and test vectors are written in the syntax of ch. 10.
