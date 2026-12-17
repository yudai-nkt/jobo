# Milestone 4, Plan 5b: Delivery — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a `no_std` crate takes the report changes a run commits and decides which reports reach the host and when (Rules 4.20–4.23, 6.9). Its backlog is sized by the burst that plan 5a writes into the bytecode.

**Architecture:**
- **The host connection's settings reach the bytecode.** Sema already reads `usb(remote_wakeup:, capacity:)`. The Hardware section gains two words for them, and `Bytecode::host` reads them back.
- **A new crate, `jobo-delivery`,** linked into every firmware: `#![no_std]`, no allocator, never panics. The caller gives it the backlog as a slice. The firmware (plan 6) tells it four things, and asks it three:
  - it tells: the host's state (connect, disconnect, suspend, resume, protocol); every output the runtime commits; the end of each timestamp's processing; each chance to send a report;
  - it asks: the next report to send, whether to ask the host to wake up, and whether a `bootloader` or `reset` may take effect.
- **Tested through the runtime.** Chapter 4's delivery vectors run as Rust tests in `jobo-scenario`, as plan 4's boundary vectors do. A test drives the runtime, then delivery, then a simulated host that reads one report per millisecond.

**Tech Stack:** Rust; `jobo-sema`, `jobo-ir`, `jobo-bytecode`, `jobo-runtime`, new `jobo-delivery`, `jobo-scenario` (tests).

**Spec:**
- [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md) §5.4 and §6.3, cited as "design §n".
- `docs/spec/`: Rules 3.15, 3.16, 4.20–4.23, 4.25 and 6.9; TVs 4.27–4.30, 4.41, 4.43 and 4.44.
- `docs/implementation/bytecode-format.md` §12.

## Decisions made while planning (for the owner's review)

All are Claude's calls; the specification does not change.

- **The user's program cannot set the minimum interval; Jobo's prebuilt firmware fixes it.**
  - The image flashed to the board is the prebuilt firmware Jobo ships for its MCU and bootloader, plus the program's bytecode (design §5).
  - The capacity and remote wakeup are written in the program, as `usb(capacity:, remote_wakeup:)`, and come from the bytecode (Task 1).
  - Rule 4.20 lets "the host connection" declare a minimum interval, but `usb()` has no option for it. USB paces delivery by the host polling the endpoint at the interval the device's descriptor declares, which the prebuilt firmware's USB code sets.
  - So `Settings::min_interval` is passed by that code: 0 for USB, the same for every program. The tests set 10 ms for TV 4.27.
  - Whether a program should be able to declare one (for hosts that miss very short taps, as Rule 4.20's Consequences say) is #108. If it is added, the value comes from the bytecode instead.
- **The boot protocol makes the capacity six for both reports.** Rule 4.22 says the capacity "becomes six host keys". A boot keyboard has no consumer report, and limiting consumer controls the same way keeps one capacity in force.
- **Entry order.**
  - Delivery keeps the order in which items entered the committed reports, updated at each commit, whether or not the host is connected. A capacity change (a protocol switch) can therefore pick the earliest items at any time.
  - Items that enter in one commit enter in ascending code. One claim change adds at most one key, so the tie only arises in hand-built reports.
- **"Current" reports are computed when the timestamp ends.** Connecting, resuming, a protocol change and an overflow each mark a *restart*. `settle(t)` performs it after the runtime has processed everything at `t`:
  - the queue is cleared;
  - the current keyboard report and then the current consumer report are queued, both under the capacity in force, even if empty.

  Commits made at `t` after the mark are not queued.
- **Suspension clears the queue.** Reports not yet sent when the host suspends are never delivered: resuming restarts delivery with the current reports (Rule 4.21).
- **`bootloader` and `reset` wait for the reports queued before them (Rule 6.9).** They take effect at once when nothing can be delivered: not connected, or suspended.
- **The backlog holds whole reports, one per committed change.**
  - Each slot holds a `(Time, Report)` pair of 56 bytes: the keyboard report is 40, the variant's tag and alignment add 8, and the time 8.
  - Nape's burst (≈ 350) takes about 20 KB, and a 36-key keyboard's (≈ 900) about 50 KB, of the nRF52840's 256 KB.
  - Storing changes as deltas would be smaller, but the number of items one change flips has no small bound (an activation ending releases all its claims at once), so the slot count would no longer follow from the burst.
  - The length is `backlog_len(burst) = max(burst, 2)`, since a restart queues two reports.
  - *Revised in the final review (2026-12-17):* `backlog_len(burst) = burst + 2`. A burst committed right after a restart, with the restart's reports still queued, would otherwise overflow and be lost whole.
  - Plan 6 decides what the firmware does when this does not fit its RAM.
- **The conformance suite is unchanged.** The vectors' "delivered" column has no place in a case file. TVs 4.27–4.30 and 4.41 stay skipped there, and 4.43 and 4.44 stay pending; all seven run as Rust tests (design §7 allows this).

## Global Constraints

- **`jobo-delivery`:**
  - `#![no_std]`, no allocator, never panics, whatever it is told;
  - builds for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`;
  - depends only on `jobo-runtime` and `jobo-bytecode`.
- **The compiler crates** (`jobo-sema`, `jobo-ir`, `jobo-scenario`):
  - no `format!`, `write!`, print macros or `to_string` outside tests;
  - no code-generating macros.
- **The bytecode's `VERSION` stays 0.**
- **Conformance** stays 268 passed, 0 failed, 19 skipped; drift 0.
- **After every task, these pass:**
  - `cargo test --workspace`;
  - `cargo clippy --workspace --all-targets -- -D warnings`, and CI's wasm32 and thumbv7em clippy steps (with `jobo-delivery` added in Task 2);
  - `cargo fmt --check`;
  - `cargo run -q -p jobo-cli -- conformance drift` and `… conformance run`.
- **No `grep`, `rg` or similar:** use the LSP, `sg` or Python.

## Review Focus

1. **An overflow whose timestamp commits more after it.** The restart must deliver the state at the end of the timestamp, not the one at the overflow. Task 3, test `an_overflow_delivers_the_end_of_its_timestamp`.
2. **A `bootloader` committed while reports are queued, then the host disconnects.** The action must not wait forever. Task 3, test `an_action_takes_effect_when_nothing_can_be_delivered`.
3. **A protocol switch while suspended.** No restart then; resuming delivers the current reports under the new capacity. Task 3, test `a_protocol_change_while_suspended_applies_on_resume`.
4. **Changes committed at the resume's timestamp.** They reach the host once, inside the current reports, never also as queued changes. Task 3, test `commits_at_the_resume_are_delivered_once`.
5. **A tap made while over capacity.** It never reaches the host, and the held items keep their places. Task 4, TV 4.29.

---

### Task 1: The host connection in the bytecode

**Files:**
- Modify: `crates/jobo-bytecode/src/format.rs` (`HostSetting`, `Bytecode::host`, the Hardware section's length check), `crates/jobo-bytecode/src/lib.rs`
- Modify: `crates/jobo-ir/src/lib.rs` (`Hardware::host`), `crates/jobo-ir/src/bytecode.rs` (write and read the two words)
- Modify: `crates/jobo-sema/src/hardware/wiring.rs` (`boundary` fills `host`; `Host` loses its `expect(dead_code)`)
- Modify: `docs/implementation/bytecode-format.md` §12
- Test: `crates/jobo-bytecode/tests/hardware.rs`, `crates/jobo-ir/tests/bytecode.rs`, `crates/jobo-sema/tests/` (the file that tests `boundary`'s timing)

**Interfaces:**
- Produces:
  - `jobo_bytecode::HostSetting { remote_wakeup: bool, capacity: Option<u16> }`, `Default` = no wakeup, unlimited;
  - `Bytecode::host(&self) -> Option<HostSetting>`;
  - `jobo_ir::Hardware { host: HostSetting, .. }`.
- Format: after the encoders, two words, `remote_wakeup` (0 or 1) and `capacity` (0 for unlimited, else 1–65535). The section reads only if its length matches; `host` gives `None` for a word out of range.

- [ ] **Step 1: Write the failing tests.**
  - `hardware.rs`:
    - the existing crafted section gains `[1, 6]`;
    - `code.host() == Some(HostSetting { remote_wakeup: true, capacity: Some(6) })`;
    - `[0, 0]` reads as `(false, None)`;
    - `[2, 0]` reads as `None`.
  - `bytecode.rs`: a program with `host = HostSetting { remote_wakeup: true, capacity: Some(6) }` round-trips.
  - sema: `host: usb(remote_wakeup: true, capacity: 6);` gives `ir.hardware.host` as above, and `host: usb();` gives the default.
- [ ] **Step 2: Run them; they fail.** Expected: no `HostSetting`, no `host` field.
- [ ] **Step 3: Implement as the Interfaces say.** Update the crafted Hardware sections in other tests to the new length, and the §12 table.
- [ ] **Step 4: Run** everything. Expected: pass; 268 / 0 / 19; drift 0.
- [ ] **Step 5: Commit** `feat: the host connection's settings in the bytecode`.

### Task 2: The `jobo-delivery` crate: the queue, capacity and pacing

**Files:**
- Create: `crates/jobo-delivery/Cargo.toml`, `crates/jobo-delivery/src/lib.rs`, `crates/jobo-delivery/src/order.rs`, `crates/jobo-delivery/src/delivery.rs`
- Modify: `Cargo.toml` (workspace member and dependency), `.github/workflows/ci.yml` (both clippy steps), `CLAUDE.md` (the list of crates linked into every firmware)
- Test: `crates/jobo-delivery/tests/capacity.rs`, `crates/jobo-delivery/tests/queue.rs`

**Interfaces:**
- Consumes: `jobo_runtime::{Output, KeyboardReport, ConsumerReport, Time}`, `jobo_bytecode::{Bytecode, HostSetting}` (Task 1).
- Produces:
  - `pub enum Report { Keyboard(KeyboardReport), Consumer(ConsumerReport) }`: `Copy`, `PartialEq`, `Debug`, and `Default` (an empty consumer report, for filling storage);
  - `pub enum Protocol { Report, Boot }`, `pub enum Action { Bootloader, Reset }`;
  - `pub struct Settings { pub capacity: Option<u16>, pub remote_wakeup: bool, pub min_interval: Time }`;
  - `pub fn backlog_len(burst: u32) -> usize`;
  - `Delivery<'s>`:
    - `new(settings, queue: &'s mut [(Time, Report)])`;
    - `from_bytecode(code, min_interval, queue) -> Option<Self>`, which is `None` if Info or the host does not read, or `queue` is shorter than `backlog_len(info.burst)`;
    - `commit(&mut self, at: Time, out: Output)`, `settle(&mut self, at: Time)`, `poll(&mut self, now: Time) -> Option<Report>`, `connect(&mut self, at: Time)`.

  Task 3 adds the rest.
- `Delivery` starts disconnected, in the report protocol.

- [ ] **Step 1: Write the failing tests.**
  - `capacity.rs`, through `commit` and `poll` on a connected delivery with `capacity: Some(2)`:
    - `the_earliest_items_are_delivered`: commit `kb{A}`, `kb{A,B}`, `kb{A,B,C}`, `kb{B,C}` → polled `kb{A}`, `kb{A,B}`, `kb{B,C}`. The third commit delivers nothing, since it would not differ.
    - `an_item_added_back_enters_again`: `kb{A,B}`, `kb{B}`, `kb{A,B}`, then `C` enters, then `B` leaves → the last delivered is `kb{A,C}`.
    - `modifiers_are_not_limited`: `LShift + LCtrl` with three keys and capacity 2 → both modifiers delivered.
    - `consumer_controls_are_limited`: the same as the first test, on consumer reports.
  - `queue.rs`:
    - `reports_wait_for_their_timestamp`: committed at 5, polled at 4 → `None`; polled at 5 → the report.
    - `the_minimum_interval_spaces_reports`: `min_interval` 10 ms, two commits at 0 → the first at 0, the second not before 10 ms.
    - `nothing_is_delivered_before_connecting`: commits, then `connect(100)` and `settle(100)` → the current keyboard report, then `cc{}` (TV 4.28's shape).
    - `backlog_len_holds_a_restart`: `backlog_len(0) == 2`, `backlog_len(10) == 10`.
    - `from_bytecode_refuses_a_short_backlog`: a program from `jobo_ir` whose burst is *b*, with `b - 1` slots → `None`; with *b* → `Some`.
- [ ] **Step 2: Run them; they fail.** Expected: no crate `jobo_delivery`.
- [ ] **Step 3: Implement.**
  - `order.rs`:
    - `Order` holds the keys in entry order (`[u8; 256]` and a length), and the consumer controls the same way (`[u8; 64]`).
    - `enter_keyboard(&KeyboardReport)` / `enter_consumer(&ConsumerReport)`: items gone leave, new items enter at the end in ascending code.
    - `limit_keyboard(&KeyboardReport, Option<u16>) -> KeyboardReport` keeps the first *c* keys in order, and every modifier.
    - `limit_consumer` does the same for consumer controls.
  - `delivery.rs`: a ring buffer over `queue`.
    - `commit` updates the current reports and the order, then queues the limited report when connected, unless it equals the last report queued of its kind.
    - `poll` pops the front if its time ≤ `now` and `now` ≥ the last delivery + `min_interval`.
    - The capacity in force is `Some(6)` in the boot protocol, else `settings.capacity`.
- [ ] **Step 4: Run** everything, including the two clippy targets. Expected: pass.
- [ ] **Step 5: Commit** `feat: jobo-delivery, the reports that reach the host (Rules 4.20, 4.22)`.

### Task 3: Connection, suspension, protocol, overflow, wakeup and actions

**Files:**
- Modify: `crates/jobo-delivery/src/delivery.rs`
- Test: `crates/jobo-delivery/tests/host.rs`

**Interfaces:**
- Produces, on `Delivery`:
  - `disconnect(at)`, `suspend(at)`, `resume(at)`, `protocol(at, Protocol)`;
  - `wake(&mut self) -> bool`: whether to ask the host to resume; it clears the request;
  - `action(&self) -> Option<Action>`: `bootloader` or `reset`, once it may take effect.
- The caller's order at a timestamp:
  1. protocol events, then `suspend` / `resume`;
  2. the runtime's processing, each output given to `commit`;
  3. `settle(at)`.

  `poll` is called whenever the host can take a report.

- [ ] **Step 1: Write the failing tests** in `host.rs`:
  - `connecting_delivers_the_current_reports_once`;
  - `suspension_delivers_nothing_and_resume_restarts`: TV 4.41's shape;
  - `commits_at_the_resume_are_delivered_once` (Review Focus 4);
  - `remote_wakeup_asks_and_delivers_nothing`: with `remote_wakeup`, a commit while suspended → `wake()` is true once and nothing is queued; without it → false;
  - `a_protocol_change_restarts_under_the_new_capacity`: TV 4.43's shape at the delivery level;
  - `a_protocol_change_while_suspended_applies_on_resume` (Review Focus 3);
  - `connecting_starts_in_the_report_protocol`: boot, disconnect, connect → unlimited;
  - `an_overflow_discards_the_queue_and_restarts`: a backlog of 2 and three commits → only the current reports;
  - `an_overflow_delivers_the_end_of_its_timestamp` (Review Focus 1);
  - `an_action_waits_for_the_reports_before_it`: two reports queued, then `commit(Bootloader)` → `action()` is `None` until both are polled;
  - `an_action_takes_effect_when_nothing_can_be_delivered` (Review Focus 2);
  - `indicators_are_ignored`.
- [ ] **Step 2: Run them; they fail.**
- [ ] **Step 3: Implement as the decisions say.**
  - A restart is a flag set by `connect`, `resume`, a protocol change while connected and not suspended, and an overflow. While it is set, `commit` updates the current reports but queues nothing. `settle` performs it.
  - `suspend` and `disconnect` clear the queue. `connect` returns to the report protocol.
  - An action records how many queued reports precede it. `poll` counts them down, and clearing the queue sets the count to 0.
- [ ] **Step 4: Run** everything. Expected: pass.
- [ ] **Step 5: Commit** `feat: connection, suspension, protocol and overflow in delivery (Rules 4.21–4.23, 6.9)`.

### Task 4: Chapter 4's delivery vectors through the runtime

**Files:**
- Create: `crates/jobo-scenario/tests/common/host.rs`, `crates/jobo-scenario/tests/delivery.rs`
- Modify: `crates/jobo-scenario/tests/common/mod.rs`, `crates/jobo-scenario/Cargo.toml` (dev-dependency `jobo-delivery`)

**Interfaces:**
- Consumes: Tasks 2–3; `common::compile`; `jobo_scenario::Buffers`.
- Produces (test-only):
  - `pub enum Event { Input(Input), Connect, Disconnect, Suspend, Resume, Protocol(Protocol) }`;
  - `pub fn delivered(ir, events: &[(Time, Event)], connected_at_start: bool, min_interval: Time, until: Time) -> Vec<(Time, Report)>`.
- How `delivered` runs:
  - The backlog is `backlog_len(info.burst)` slots.
  - At each event time, the events go in the caller's order of Task 3; `Suspend` and `Resume` also go to the runtime as host events.
  - Each millisecond, the runtime's timers advance, `settle` runs, and the host polls once.

- [ ] **Step 1: Write the tests** in `delivery.rs`, one per vector, with the vector's table as the expected value:
  - `tv_4_27_a_tap_with_a_minimum_interval`;
  - `tv_4_28_unplugged_then_plugged_in`;
  - `tv_4_29_report_capacity` (Review Focus 5);
  - `tv_4_30_overflow_leaves_no_key_held`: assert TV 4.30's properties: the reports arrive in order, and the last keyboard report is `kb{}`;
  - `tv_4_41_resuming_delivers_the_current_reports`;
  - `tv_4_43_the_host_switches_protocol`;
  - `tv_4_44_a_burst_is_delivered_whole`: ten reports, one per millisecond, none lost, with the backlog exactly `backlog_len(burst)`.
- [ ] **Step 2: Run them.** Expected: they pass. Any failure is a defect of Tasks 2–3, and is fixed there, test first.
- [ ] **Step 3: Run** everything. Expected: pass; 268 / 0 / 19.
- [ ] **Step 4: Commit** `test: chapter 4's delivery vectors through the runtime`.

### Task 5: Documents

**Files:**
- Modify: `docs/superpowers/specs/2026-12-15-milestone-4-device-design.md`: a dated note under §5.4 on `jobo-delivery`'s interface, the caller's order, the backlog slots and the minimum interval.
- Modify: `docs/superpowers/plans/2026-12-15-milestone-4-roadmap.md`: row 5b done; a note that plan 6 must fit the backlog in RAM.

- [ ] **Step 1: Edit** both documents.
- [ ] **Step 2: Run** `conformance drift`. Expected: 0.
- [ ] **Step 3: Commit** `docs: delivery in the design and the roadmap`.
