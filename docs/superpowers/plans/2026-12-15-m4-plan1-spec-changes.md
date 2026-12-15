# Milestone 4, Plan 1: Specification Changes — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the specification says what the device work of milestone 4 needs, as decided in the design: `become` cycles, deferred storage, protocol events, the `bootloader` setting, the burst, and a new run after reset.

**Architecture:** edits to `docs/spec/` only, plus `docs/implementation/order.md` and `conformance/pending.toml`. Each task is one commit: rule text, its test vectors, the chapter's *Decisions* bullet, and the pending entries of the new vectors. No code changes; the code that implements these rules comes in plans 3, 5 and 6.

**Tech Stack:** Markdown; the drift check (`jobo conformance drift`).

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md), §6 (cited as "design §n"); the specification's own conventions in `docs/spec/README.md`.

## Global Constraints

- Written in English, in the specification's style: each rule has its statement and *Consequences*; a *Reading* where the target reader needs one (`docs/spec/README.md`, "Rules and test vectors").
- No keyboard product, bootloader product or firmware framework names in `docs/spec/` ("No keyboard product names"; the owner's rule that the specification never names other frameworks). `adafruit_nrf52` is the implementation's name and appears only outside `docs/spec/`.
- New test vectors outside ch. 9 do not use the standard library; a vector that needs a behavior declares it.
- New vectors are written in ch. 11's syntax, numbered after the last vector of their chapter, and listed in `conformance/pending.toml` (sorted as the file is) until their case files exist.
- Every term set in bold where a rule defines it goes into ch. 2's Index of terms, with its chapter.
- Each changed chapter gets one bullet in its *Decisions and Claude's calls* section, starting `*Revised for the device work (milestone 4):*`, saying what was decided with the owner (2026-12-15) and what was Claude's call.
- `cargo run -q -p jobo-cli -- conformance drift` passes after every task.

## Review Focus

1. A `become` reached on one branch of an `if` without an `await`, while another branch waits: the cycle check must treat any path without an `await` as an edge (Task 1, TV 5.41's variant).
2. A cycle through `become tap` rather than `become`, and through the reaction to `full` (Rule 5.13's chain): both count (Task 1, rule text).
3. A protocol event at the same timestamp as presses: it applies before them, so the reports of that timestamp are delivered under the new capacity (Task 2, TV 4.43's first row).
4. A protocol event while the host is suspended or not connected: no report is delivered, as Rule 4.21 says (Task 2, rule text).
5. A burst that includes the replay of deferred events at one timestamp: it counts toward the burst (Task 3, rule text).

---

### Task 1: `become` cycles and deferred storage (#59, #61)

**Files:**
- Modify: `docs/spec/05-behavior-semantics.md` (Rule 5.17; Test vectors; Decisions)
- Modify: `docs/spec/07-types-and-static-analysis.md` (Rule 7.20's table; Rule 7.27; Decisions)
- Modify: `conformance/pending.toml`

**Interfaces:**
- Produces: TVs 5.41, 5.42, 5.43; Rule 7.20's row for `become` cycles (plan 3 implements the check against these).

- [ ] **Step 1: Rule 5.17.** Add a bullet after "a behavior does not call itself …":
  - Following `become` and `become tap` from a behavior's start along paths that pass no `await` never leads back to a behavior already passed. Any path counts, whichever branch of an `if` or `match` it takes; the reaction to `full` (Rule 5.13) counts as such a path.
  - A target given as a behavior value is followed through the arguments of each use. Rule 7.10 makes their structure known at compile time, so the check is exact. It is made on the whole program, as Rule 5.13's check of `full` is.
  - In *Consequences*, add that every reaction ends now includes `become`, and that the number of hand-overs within one reaction is bounded at compile time.

- [ ] **Step 2: Rule 7.20.** Add the row `| a cycle of \`become\` or \`become tap\` that passes no \`await\` | error | the program | 5.17 |`, after the row about loops without `await`.

- [ ] **Step 3: Rule 7.27.** In the bullet on deferred events and the output backlog, add: events let through and waiting for their replay (Rule 5.7) are bounded too, by the deferral capacity and by the `become tap` hand-overs one reaction can make, which Rule 5.17 bounds. The exact number of slots stays the implementation's ("How much memory a given program needs is the implementation's").

- [ ] **Step 4: Test vectors** in ch. 5, after TV 5.40:
  - **TV 5.41 — A cycle of `become` without a wait** *(static)*. `state hurry: Bool = true;`, `behavior ping() { if hurry { become pong(); } else { match await { release(self) => (); }; }; }`, `behavior pong() { become ping(); }`, `keymap keys { K0 => ping(); }`. Expected: **error**, the path through the `if`'s first branch passes no `await`, although the other branch waits (the condition is read at run time, so both branches count). Follows from: Rules 5.17, 7.20.
  - **TV 5.42 — A cycle through a behavior argument** *(static)*. `behavior hand_to(next: Behavior) involves next { become next; }`, `behavior again() { become hand_to(next: again()); }`, `keymap keys { K0 => again(); }`. Expected: **error**, `again` → `hand_to` → its argument `again`. Follows from: Rules 5.17, 7.10.
  - **TV 5.43 — A cycle that waits** *(static)*. `behavior tick() { match await { release(self) => become tock(); }; }`, `behavior tock() { become tick(); }`, `keymap keys { K0 => tick(); }`. Expected: **accepted**, every way round passes `tick`'s `await`. Follows from: Rule 5.17.
  - Add "5.41", "5.42", "5.43" to `conformance/pending.toml`.

- [ ] **Step 5: Decisions** bullets in ch. 5 and ch. 7: decided with the owner, a `become` cycle without a wait is an error (#59), which bounds the storage for events waiting for replay (#61). Remove any *Open questions left* entry in either chapter that these settle.

- [ ] **Step 6: Verify.** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: exit status 0, no output about 5.41–5.43.

- [ ] **Step 7: Commit.**

```bash
git add docs/spec/05-behavior-semantics.md docs/spec/07-types-and-static-analysis.md conformance/pending.toml
git commit -m "spec: a cycle of become without a wait is an error (#59, #61)"
```

### Task 2: Protocol events (Rule 4.22)

**Files:**
- Modify: `docs/spec/04-hardware-layer.md` (Concepts; Rule 4.21; Rule 4.22; Test vectors; Decisions)
- Modify: `docs/spec/02-notation.md` (Tables; Index of terms)
- Modify: `conformance/pending.toml`

**Interfaces:**
- Produces: the event spellings `protocol(boot)` and `protocol(report)` and TV 4.43 (plan 5 implements them in delivery).

- [ ] **Step 1: Rule 4.22.** Add to the statement:
  - The host chooses the protocol by **protocol events**, `protocol(boot)` and `protocol(report)`, with the timestamp at which the host half receives them (as Rule 4.12 gives host events).
  - They are not input events (Rule 3.4): no behavior receives them and no program reads the protocol, since it changes no committed output.
  - A connection starts in the report protocol (Rule 4.21).
  - Protocol events of a timestamp apply before the input events of that timestamp.
  - When the protocol changes while the host is connected and not suspended, the current keyboard report and then the current consumer report are delivered under the new capacity, as on connection (Rule 4.21). Otherwise nothing is delivered.
  - Replace "while the host has chosen the HID boot protocol" with "while the boot protocol is chosen".
  - In *Consequences*: a host that starts in the boot protocol before an operating system starts, and switches to the report protocol later, gets every held key once it switches.

- [ ] **Step 2: Concepts.** Under *Outputs at the boundary*, add a **Protocol** entry: the report format the host has chosen, the boot protocol or the report protocol, set by protocol events (Rule 4.22).

- [ ] **Step 3: ch. 2, Tables.** In the *input* item, add protocol events after host events: `protocol(boot)` or `protocol(report)`, which only ch. 4's delivery columns are affected by (Rule 4.22). In the paragraph on test block lines, add protocol events to what a test block cannot state. Add **protocol event** and **protocol** to the Index of terms, ch. 4.

- [ ] **Step 4: TV 4.43 — The host switches protocol** *(dynamic)*, after TV 4.42. Setup: keys `KA`…`KG` output `A`…`G`. Columns as TV 4.29.

| t (ms) | input | committed output | delivered |
|-------:|-------|------------------|-----------|
| 0      | protocol(boot) | — | — |
| 0–50   | press KA … KF (10 ms apart) | kb{A} … kb{A..F} | the same |
| 60     | press KG | kb{A..G} | — |
| 70     | protocol(report) | — | kb{A..G}, cc{} |

  Follows from: Rules 4.21, 4.22. (`G` waits while the capacity is six, and joins when the host switches.) Add "4.43" to `conformance/pending.toml`.

- [ ] **Step 5: Decisions** bullets in ch. 4 and ch. 2: decided with the owner, an event for the protocol, seen by delivery only; alternatives rejected (a run-wide setting, an argument of a connection event, always six keys), as in design §6.3.

- [ ] **Step 6: Verify.** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: exit status 0.

- [ ] **Step 7: Commit.**

```bash
git add docs/spec/04-hardware-layer.md docs/spec/02-notation.md conformance/pending.toml
git commit -m "spec: protocol events for the host's choice of protocol (Rule 4.22)"
```

### Task 3: The burst (Rules 7.23, 4.23)

**Files:**
- Modify: `docs/spec/07-types-and-static-analysis.md` (Rule 7.23; Decisions)
- Modify: `docs/spec/04-hardware-layer.md` (Rule 4.23's *Consequences*; Test vectors)
- Modify: `docs/spec/02-notation.md` (Index of terms)
- Modify: `conformance/pending.toml`

**Interfaces:**
- Produces: the definition of a burst (plan 3 computes its largest size); TV 4.44.

- [ ] **Step 1: Rule 7.23.** Replace "A burst — a bounded number of report changes — is never reported; it only sizes the output backlog (Rule 4.23)." with:
  - A **burst** is the report changes the program commits at one timestamp. That includes the reactions to every input event and timer of the timestamp, the replay of deferred events, `become` chains (Rule 5.17) and loops bounded at compile time.
  - The largest burst is bounded at compile time. The compiler computes it, and it sizes the output backlog (Rule 4.23). A burst is never reported.
  - In *Consequences*: a macro that taps a fixed sequence is one burst, whatever its length.
  - Add **burst** to ch. 2's Index of terms, ch. 7.

- [ ] **Step 2: Rule 4.23's *Consequences*.** Replace "a program accepted without such a finding never fills the queue" with what holds:
  - One timestamp's burst never fills the queue.
  - Report changes committed faster than *R* for long enough can fill it, whether paced by a timer (TV 4.30) or by input, such as a macro pressed again before its taps are delivered. Human typing alone stays far below the rate of a USB host connection.
  - Keep the rest as it is: intermediate taps may be lost, but no key is left stuck.

- [ ] **Step 3: TV 4.44 — A burst is delivered whole** *(dynamic)*, after TV 4.43. Setup: `behavior word() { tap H; tap E; tap L; tap L; tap O; }`, `K0 => word()`; the host connection delivers 1000 reports per second; *L_out* = 1 ms.

| t (ms) | input | committed output | delivered |
|-------:|-------|------------------|-----------|
| 0      | press K0 | kb{H}, kb{}, kb{E}, kb{}, kb{L}, kb{}, kb{L}, kb{}, kb{O}, kb{} | the same, in order, one per millisecond |
| 20     | release K0 | — | — |

  Follows from: Rules 4.20, 4.23, 7.23. (Ten report changes at one timestamp are one burst, so the queue holds them all.) Add "4.44" to `conformance/pending.toml`.

- [ ] **Step 4: Decisions** bullets in ch. 7 and ch. 4: decided with the owner, a burst is one timestamp's report changes, and the promise of Rule 4.23 is stated as what holds, with the rejected alternative (analyzing the input rate) as in design §6.6.

- [ ] **Step 5: Verify.** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: exit status 0.

- [ ] **Step 6: Commit.**

```bash
git add docs/spec/07-types-and-static-analysis.md docs/spec/04-hardware-layer.md docs/spec/02-notation.md conformance/pending.toml
git commit -m "spec: a burst is one timestamp's report changes (Rules 7.23, 4.23)"
```

### Task 4: The `bootloader` setting of a board (#37)

**Files:**
- Modify: `docs/spec/10-program-structure.md` (Rule 10.10; Test vectors; Decisions)
- Modify: `docs/spec/04-hardware-layer.md` (Concepts: *Board*)
- Modify: `docs/spec/11-concrete-syntax.md` (Rule 11.20's table)
- Modify: `conformance/pending.toml`

**Interfaces:**
- Produces: the setting `bootloader: bootloader.X;` and the module `intrinsic.bootloader` (plan 6 provides its first value and the check); TV 10.34.

- [ ] **Step 1: Rule 10.10.** Add a paragraph after the one on MCU descriptions:
  - A board may name its bootloader with the setting `bootloader:`. Its value is a declaration of the module `intrinsic.bootloader`, which the implementation provides for the bootloaders it can build firmware for. A program cannot declare one.
  - Every implementation provides the module, which may be empty.
  - Whether firmware can be built for a board, with or without a bootloader named, is the implementation's. It changes no verdict of the language (Rule 7.27: no verdict depends on the board).
  - In *Consequences*: a board's facts that change the firmware but not the program's meaning are words of a closed vocabulary the implementation provides; a new bootloader adds a word, not a change to the language.

- [ ] **Step 2: ch. 4 Concepts, *Board*.** Replace "gives the facts the firmware needs to run on it (clock, flash memory, power)" with: "may name facts the firmware needs to run on it, such as its bootloader (Rule 10.10)".

- [ ] **Step 3: Rule 11.20.** In the row "a board's MCU, printed names, connector positions and reserved pins", add `bootloader: bootloader.X;` to the forms. Its rules column already names 10.10.

- [ ] **Step 4: TV 10.34 — A bootloader the implementation does not provide** *(static)*, after TV 10.33. A board `import intrinsic.mcu; import intrinsic.bootloader; board PadBoard { mcu: mcu.Virtual; bootloader: bootloader.Absent; pins { D2 = P2; }; }`. Expected: **error**, `intrinsic.bootloader` declares no `Absent`; the same board without `bootloader:` is accepted. Follows from: Rules 10.3, 10.10. Add "10.34" to `conformance/pending.toml`.

- [ ] **Step 5: Decisions** bullets in ch. 10 and ch. 4: decided with the owner, only the bootloader gets a word now; clock, external flash and power get none until a board needs one (#37 stays open for them).

- [ ] **Step 6: Verify.** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: exit status 0.

- [ ] **Step 7: Commit.**

```bash
git add docs/spec/10-program-structure.md docs/spec/04-hardware-layer.md docs/spec/11-concrete-syntax.md conformance/pending.toml
git commit -m "spec: a board may name its bootloader (#37)"
```

### Task 5: A new run after reset (#83), and `order.md`

**Files:**
- Modify: `docs/spec/06-effects.md` (Rule 6.9's *Consequences*; Decisions)
- Modify: `docs/implementation/order.md` (the paragraph on fitting the device)

- [ ] **Step 1: Rule 6.9's *Consequences*.** Add one sentence:
  - A new run starts as at power-on: host state is false (Rule 4.24) and every indicator counts as off (Rule 4.25).
  - On a device, the host sees the keyboard reconnect and sends its LED state again; it arrives as host events of the new run.
  - No rule changes.

- [ ] **Step 2: Decisions** bullet in ch. 6: the owner confirmed that a new run after `reset` is indistinguishable from power-on except for keys still held (Rule 4.16); Rules 4.24, 4.25 and 6.9 already said so (#83).

- [ ] **Step 3: `order.md`.** Replace "Whether a program fits the device is found when the firmware is linked: code and constants too large for the flash, or data too large for the RAM, are reported by the linker." with: whether a program fits the device is found by `jobo build`, which adds the program's image to prebuilt firmware and checks the memory the program needs against what the firmware reserves (milestone 4 design, §5.3).

- [ ] **Step 4: Verify.** Run `cargo run -q -p jobo-cli -- conformance drift`. Expected: exit status 0.

- [ ] **Step 5: Commit.**

```bash
git add docs/spec/06-effects.md docs/implementation/order.md
git commit -m "spec: a new run after reset starts as at power-on (#83)"
```

## After the tasks

Open the pull request with a review guide (must read: the rule statements and the new vectors; skim: *Decisions* bullets, the index; may skip: `pending.toml`). Its body says `Closes #59`, `Closes #61`, `Closes #83`, and comments on #37 that the bootloader word is settled and clock, flash and power stay open.
