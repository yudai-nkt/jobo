# Jobo Language Specification

This directory holds the specification of Jobo, a programming language for
keyboard firmware. It is written chapter by chapter; see
[the design of this specification](../superpowers/specs/2026-11-24-jobo-language-spec-design.md)
for its intent, scope and decisions.

## Chapters

Chapters are numbered in reading order. They are drafted in a different
order: ch. 1's purpose and design principles first, then
3 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11, and finally ch. 2, the notation
and reading guide. (Ch. 2 was first drafted as part of ch. 1; when it
became a chapter, the chapters after it were renumbered, so the pull
requests of chapters 2–10 hold today's chapters 3–11.) The status table
below tracks progress.

The design principles in ch. 1 are the yardstick for every other chapter.
A chapter that needs a principle changed does not deviate silently: the
change is made as a revision of ch. 1 and approved by the owner.

How programs are laid out is not part of the language. The layout the
official formatter produces is described in the non-normative
[formatting guide](../style/formatting.md).

| # | File | Topic | Status | PR |
|--:|------|-------|--------|----|
| 1 | `01-introduction.md` | Purpose, design principles | approved | [#3](https://github.com/yudai-nkt/jobo/pull/3) |
| 2 | `02-notation.md` | Normative parts, notation, reading guide, index of terms | approved | [#16](https://github.com/yudai-nkt/jobo/pull/16) |
| 3 | `03-domain-model.md` | Physical keys, output items and key intents, events, time, claims and reports, state, keymaps, activations | approved | [#4](https://github.com/yudai-nkt/jobo/pull/4) |
| 4 | `04-hardware-layer.md` | Hardware declarations, scan methods, layer-boundary contract | approved | [#5](https://github.com/yudai-nkt/jobo/pull/5) |
| 5 | `05-behavior-semantics.md` | Behaviors as processes, pending/committed, composition, time | approved | [#7](https://github.com/yudai-nkt/jobo/pull/7) |
| 6 | `06-effects.md` | Effect catalog and effects in types | approved | [#8](https://github.com/yudai-nkt/jobo/pull/8) |
| 7 | `07-types-and-static-analysis.md` | Types, core language, static checks | approved | [#9](https://github.com/yudai-nkt/jobo/pull/9) |
| 8 | `08-keymaps-and-layers.md` | Keymaps and layers | approved | [#10](https://github.com/yudai-nkt/jobo/pull/10) |
| 9 | `09-standard-library.md` | The standard library, written in Jobo (tap-hold policies, key overrides, …) | approved | [#11](https://github.com/yudai-nkt/jobo/pull/11) |
| 10 | `10-program-structure.md` | Modules and program organization | approved | [#14](https://github.com/yudai-nkt/jobo/pull/14) |
| 11 | `11-concrete-syntax.md` | Grammar | approved | [#15](https://github.com/yudai-nkt/jobo/pull/15) |

Status values: `not started`, `discussing`, `in PR`, `approved`.

The specification has no MVP subset. The order in which the language is
implemented is planned outside it, in
[`docs/implementation/order.md`](../implementation/order.md).

## Chapter template

Every chapter uses these sections, in this order. A section may say
"None." but is not omitted. A chapter may add chapter-specific sections
after the last one. Ch. 1 has principles instead of rules; ch. 2 has
its guides and index in place of Rules, Examples, Negative examples and
Test vectors.

1. **Overview** — what the chapter is about and why it matters, for the
   target reader: a fluent programmer who has not designed or implemented a
   programming language.
2. **Concepts** — the terms the chapter introduces, each with a short
   definition. Terms from earlier chapters are linked, not redefined.
3. **Rules** — the precise statements (format below and in ch. 2's Notation guide).
4. **Examples** — programs or timelines that show the rules at work.
5. **Negative examples** — programs that must be rejected, and why.
6. **Test vectors** — conformance cases (format in ch. 2's Notation guide).
7. **Decisions and Claude's calls** — what was decided with the owner, and
   what Claude decided alone (so the owner can check it).
8. **Open questions left** — what this chapter deliberately leaves open.

## Rules and test vectors

How rules and test vectors are read, and which parts of the
specification are normative, is explained to readers in ch. 2's
[Notation guide](02-notation.md#notation-guide). When writing a
chapter:

- Each rule or principle gets its own heading (`### Rule 5.3: Waits`),
  followed by its statement, its *Reading* if it has one, and its
  *Consequences*. A rule has a *Reading* wherever the target reader
  needs one, and always when it is stated in formal notation
  (Principle 1.13); a reading assumes programming knowledge but not
  programming-language theory. Ch. 1 states principles without readings.
- Test vectors are numbered `TV <chapter>.<n>`, each with its kind
  (*static*, *dynamic* or *test block*) and a **Follows from** line, in
  the form the Notation guide describes.
- Every chapter includes both vectors showing that **intended behavior
  works** and vectors showing that **wrong programs are rejected**.
- Outside ch. 9, new test vectors and examples do not use the standard
  library: one that needs a behavior such as a tap-hold declares its own.
  The library may leave the specification before the language is
  declared stable (#57), and every use outside ch. 9 would then be
  rewritten. Uses written before this rule stay until then.
- Notation used in more than one chapter is added to the Notation guide;
  notation that belongs to one chapter is explained in that chapter. A
  chapter's Test vectors section states the defaults its own vectors
  share.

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
- [ ] Examples and test vectors are written in the syntax of ch. 11.
- [ ] Every notation used is explained in ch. 2's Notation guide or in
      this chapter.
- [ ] Every term set in bold where this chapter defines it, in its
      Concepts or in a rule, is in ch. 2's Index of terms, with this
      chapter as its place.
