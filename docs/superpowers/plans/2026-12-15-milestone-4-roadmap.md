# Milestone 4 Roadmap

**Spec:** [docs/superpowers/specs/2026-12-15-milestone-4-device-design.md](../specs/2026-12-15-milestone-4-device-design.md)
(cited as "design §n")

Milestone 4: a program accepted by the compiler runs on the owner's
device (Nape, on a Seeed XIAO nRF52840), built by `jobo build` into a
UF2 file without a Rust toolchain on the user's machine. The device is
assembled on **2026-12-28**.

## Goals and non-goals

As in design §2. In short:
- **In:** the `no_std` interpreter on encoded bytecode, memory bounds
  (Rule 7.27), the input boundary and delivery, the prebuilt firmware,
  `jobo build`, and the specification changes of design §6.
- **Out:** matrices, split keyboards, power settings, boot keys, BLE,
  RP2040, the build report, milestone 3's warnings (except the burst),
  mouse buttons. After the MVP: kani (#91), the boundary's and
  delivery's conformance coverage, measuring the interpreter (#94).
- **As before:** a plan is written once the one before it is merged;
  specification edits are committed before the code that uses them.

## Plans

| Plan | Delivers | Design | Days |
|---|---|---|---|
| 1. Specification changes | `become` cycles (#59), deferred storage (#61), protocol events (Rule 4.22), the `bootloader` setting (#37), the burst (Rules 4.23, 7.23), reset (#83); `order.md` | §6 | 1 |
| 2a. Types in the IR | Finite behavior values (a specification change: a value never ends up inside one made at the same place), IR types and layouts, typed expressions, explicit coercions for equality, the bound on a behavior value's data | §5.1 | 1 |
| 2b. The bytecode | The bytecode format, its `no_std` reader and the encoder; every IR construct round-trips | §5.2 | 1 |
| 2c. The `no_std` interpreter | Shared state in words, the interpreter on the bytecode with caller-given storage, behavior structures, the scenario driver and test runner moved to a host crate; all conformance cases run encoded bytecode | §4.3, §5.1, §5.8 | 1–2 |
| 3. Memory bounds | The `become`-cycle check, every storage size of §5.3 in the bytecode header; host runs sized from them | §5.3, §6.1, §6.2 | 1 |
| 4. Input boundary | Debounce, encoder decoding, *L* and re-stamping, keys held at the start of a run | §5.4 | 1 |
| 5a. The burst | Loops that cannot go round with no time passing (#101), the longest hand-over chain and the burst in the bytecode, catch-up in the burst (#104) | §6.6 | 1 |
| 5b. Delivery | Capacity and protocol, the backlog the burst sizes, connect and suspend, remote wakeup, `bootloader`/`reset` timing | §5.4, §6.3 | 1 |
| 6a. The device back end, host side | The `nRF52840` MCU description and pin names, `intrinsic.boot`, imported boards and the XIAO board, pins and the target in the bytecode, the back end's limits, `jobo-usb` and `jobo-device`, `jobo build` and UF2 | §5.3, §5.6, §5.7, §5.10, §6.4 | 1–2 |
| 6b. The engine | The Embassy engine workspace: start-up checks, pins, the scan loop, USB HID (keyboard with boot protocol, consumer on its own interface), `bootloader` and `reset`, CI | §5.5, §5.9 | 1 |
| 7. Bring-up | The checklist of design §8 on the bare board, then on Nape | §8 | 1 |

Plan 2 was split into 2a–2c when it was planned (2026-12-15), to keep each review small; the total stays about three days.

The burst moved from plan 3 to plan 5 when plan 3 was planned (2026-12-16): only the output backlog uses it, and a loop that waits only for a zero timeout makes it unbounded, which #101 must settle first.

Plan 5 was split into 5a (the compiler's side: the zero-timeout error, the burst) and 5b (delivery) when it was planned (2026-12-16), after the owner settled #101 and #104; the total stays about two days.

Plan 5b (2026-12-17) made delivery the `no_std` crate `jobo-delivery`. Its backlog holds `backlog_len(burst)` whole reports of 56 bytes each, so plan 6 must fit it in the firmware's RAM beside the other slices, and decide what `jobo build` does when it does not fit.

The bytecode's Hardware section is split between plans 4 and 6 (decided when plan 4 was planned, 2026-12-16): plan 4 writes the timing the input boundary reads (the scan period, *L*, each key's debounce and each encoder's resolution and reversal); plan 6 adds pins and indicators with the `nRF52840` description. Plan 4 also changed the specification's definition of deferred debounce (ch. 4, Concepts): the switch is read once, a debounce duration after its first change, which the least *L* of Rule 4.13 requires.

Plan 6 was split into 6a and 6b when it was planned (2026-12-17): 6a holds everything that can be built and tested on the development machine, so that 6b only writes the Embassy code around it, and can be planned against 6a's merged interfaces. The prebuilt executable is called the **engine** (owner, 2026-12-17); a firmware is the engine plus one program's bytecode.

If late, cut in design §9's order. Encoders and indicators on the
device come last within plan 6.
