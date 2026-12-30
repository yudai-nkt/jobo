# The engine

## Terms

- The **engine** is the prebuilt Rust executable for one pair of MCU and
  bootloader. It holds everything that runs a program on a keyboard:
  - start-up;
  - pin setup and scanning;
  - USB;
  - the input boundary (`jobo-boundary`);
  - the runtime (`jobo-runtime`);
  - the interpreter (`jobo-interp`);
  - delivery (`jobo-delivery`);
  - the glue between them (`jobo-device`, `jobo-usb`).

  It is the same for every program. It is built from the
  `crates/engine/` workspace (plan 6b).
- The **bytecode** is one program, as `jobo build` writes it
  (`bytecode-format.md`).
- A **firmware** is what is flashed: the engine plus one program's
  bytecode, written as one UF2 file by `jobo build`.
- The **interpreter** is `jobo-interp` alone, the part of the engine
  that executes the bytecode's behaviors.

An engine and a bytecode must come from the same build of Jobo. The
bytecode format's version stays 0 until the first release, so nothing
checks this (`bytecode-format.md`). The bring-up procedure therefore
rebuilds the engine before running `jobo build`.

## The descriptor

The engine tells `jobo build` what it is through a descriptor: a run of
little-endian words somewhere in the engine binary, at an offset that is
a multiple of 4. `jobo build` searches the binary for the magic and
requires exactly one. The engine holds the descriptor as a `#[used]`
static made by `jobo_device::Descriptor::to_words`.

| word | content |
|---|---|
| 0–1 | the magic, the bytes `JOBO-EN1` |
| 2 | the descriptor's format version, 0 (see below) |
| 3 | the MCU (`jobo_bytecode::target`) |
| 4 | the bootloader |
| 5 | the application's address: where the engine binary's first byte is flashed |
| 6 | the bytecode region's address |
| 7 | the bytecode region's length in bytes |
| 8–18 | the capacity of each pool, in the order of `jobo_device::Capacity`'s fields |
| 19 | the nesting levels the engine's stack holds (`Capacity::depth`) |

The descriptor is 20 words (`jobo_device::DESCRIPTOR_WORDS`).
`jobo build` reads the version before the rest, and refuses another
version's descriptor by its version, whatever its length.

The version follows the bytecode's (`bytecode-format.md`): it stays 0
until Jobo's first release, and until then the descriptor changes
without a new version, so `jobo build` and the engine must come from
the same build of Jobo. From the first release on, a release takes a
new version when the descriptor's layout or the meaning of a word
changed since the previous release. Engines built before this rule
carry version 1, a 19-word layout without `depth`
([#121](https://github.com/yudai-nkt/jobo/issues/121)), and are refused.

## Storage

The engine's storage is a set of pools, chosen by the owner in plan 6a
(2026-12-17):
- one static array per kind of slot: activations, claims, deferred
  events, scoped writes, the interpreter's activation slots, type
  layouts, key states, encoder states, held timestamps, held inputs
  and the output backlog;
- one array of `u32`, from which every slice of words is split: frames,
  the value stack, shared state, its initial and base values, and its
  offsets.

A pool's capacity is a count, not a size in bytes, so it means the same
on the development machine and on the MCU. `jobo_device::need` gives
what a program needs of each pool, which is exactly what
`jobo_device::Keyboard::new` takes. `jobo build` compares that with the
descriptor's capacities, and the engine compares it again at start-up.
Either way, a pool that is too small is named, with its need and its
capacity. No `unsafe` is needed, and one pool cannot lend to another.

The interpreter evaluates each nesting level of an expression with a
native call, so the engine's stack bounds how deep a program may nest.
The format allows 1024 levels, which may not fit in the RAM. The
descriptor therefore states `depth`, the levels the engine's stack
holds, and it is compared with the program's `Info.depth` like any
pool; its shortfall is named "nesting levels". The engine reserves a
96 KiB stack, and `depth` is 491, measured at bring-up (`bring-up.md`,
check 5).
An interpreter that does not recurse on the native stack is
[#118](https://github.com/yudai-nkt/jobo/issues/118).

## Flash layout (`adafruit_nrf52`)

The Adafruit nRF52 bootloader keeps the SoftDevice S140 (v7) that the
board ships with. It starts the application after it.

| from | to | what |
|---|---|---|
| `0x00000` | `0x27000` | the MBR and the SoftDevice, kept |
| `0x27000` | `0xDD000` | the engine |
| `0xDD000` | `0xED000` | the bytecode region, 64 KB |
| `0xED000` | `0xF4000` | the bootloader's user data, left alone |
| `0xF4000` | end | the bootloader |

These addresses are to be confirmed against the board's `INFO_UF2.TXT`
at bring-up (design §8). The engine's descriptor states them, so
`jobo build` hard-codes none.

The engine opens the bytecode with `Bytecode::in_region`: the region's
first words are the bytecode's header, whose length word says how much
of the region is the bytecode. The rest of the region is ignored. That
can be erased flash, or what an earlier, longer bytecode left behind.

## The UF2 file

`jobo build` writes blocks of 512 bytes, following Microsoft's UF2
specification:
- first the engine binary's blocks, from the application's address;
- then the bytecode's blocks, from the bytecode region's address.

Each block carries 256 bytes of payload and has the family flag set,
with the nRF52840's family ID `0xADA52840`. A UF2 bootloader of another
chip family therefore refuses the file.

## Building

The engine is a Cargo workspace of its own, `crates/engine/`, so that
the compiler's `cargo test` does not build Embassy; the root manifest
excludes it. `crates/engine/build.sh` builds it and writes the flat binary that `jobo build` reads,
`crates/engine/target/thumbv7em-none-eabihf/release/jobo-engine.bin`. Then:

```sh
crates/engine/build.sh
cargo run -p jobo-cli -- build <program>.jobo -o <program>.uf2
```

`jobo build` takes that engine by default; `--engine PATH` names
another. CI does the same with the owner's Nape, and runs clippy and
`cargo-deny` on the engine's workspace.

`unsafe` is allowed only in `crates/engine/src/flash.rs` (the bytecode
region as a slice) and `crates/engine/src/stack.rs` (reading the painted
stack).

## Start-up

1. Clocks: the crystal for USB, the RC oscillator for the low-frequency
   clock. The UICR is left alone: the bootloader's settings live there.
2. If the last run panicked, nothing else starts (see Panics).
3. The bytecode region is opened (`jobo_device::open`). The bytecode
   must be one this engine reads, for this engine's MCU and bootloader,
   with every key on a direct pin and every pin one the MCU has, used
   once. Sema checks the same; the engine checks again for bytecode
   that was damaged or not built by `jobo build`.
4. The pins are set up: keys as inputs, pulled to the level they do not
   read when pressed; encoder phases as inputs pulled up; indicators as
   outputs, unlit.
5. `jobo_device::Keyboard::new` takes the pools; a pool too small is
   named.
6. USB starts: the keyboard (with the boot protocol), consumer control,
   and the diagnostics serial port. It starts even when no program
   runs, so the diagnostics can say why.

Then the main loop runs every scan period (the bytecode's, 1 ms on the
nRF52840): read the keys and encoders, give the USB events that arrived
since the last scan, step, hand reports to USB.

## Diagnostics

The engine has a USB serial port (CDC-ACM) in every build. While a
terminal holds it open, the engine writes three lines every second,
except while the host sleeps: nothing is written to a suspended bus,
neither diagnostics nor reports (`jobo_device::Bus`).

```text
jobo engine 0.1.0
running
stack: 3412 of 123936 bytes used at most
```

The first line is the engine's version. The second is its status (the
table below). The third is how deep the stack has gone since the start,
which is how `depth` is sized at bring-up. The stack is all the RAM
the statics leave, at least 96 KiB (`crates/engine/memory.x` checks it).

On macOS: `ls /dev/tty.usbmodem*`, then `screen /dev/tty.usbmodem…
115200`. To quit `screen`, press `Ctrl-a`, then `k`, then `y`.

## Panics

A panic marks a bug of Jobo itself, never a defect of the firmware
([#114](https://github.com/yudai-nkt/jobo/issues/114), CLAUDE.md): a
program that is wrong or does not fit the engine is a compile error or
a start-up status. The runtime panics when something Jobo guarantees
fails, such as a pool overflowing because the compiler computed its
bound wrong (Rule 7.27). The engine then writes the marker `0xA5` to
`GPREGRET2` and resets. The next start finds the marker, clears it, and
runs nothing: the keys do nothing and the status is "the last run
panicked". A panic that recurs at once therefore cannot make the
keyboard reset in a loop. The keyboard starts normally the time after
that: unplug it and plug it in again, or press reset once. The status
does not yet say which check failed
([#143](https://github.com/yudai-nkt/jobo/issues/143)).

## `reset` and `bootloader`

Delivery gives `reset` or `bootloader` once every report before it has
gone (Rule 6.9). The engine then waits until USB has written each of
them, for at most 100 ms, and:
- on `reset`, resets the MCU;
- on `bootloader`, writes `0x57` to `GPREGRET` and resets. The
  bootloader then shows its USB drive.

## Status lines

What the second line of the diagnostics can say, what it means, and
what to do.

| status | meaning | what to do |
|---|---|---|
| `running` | The program runs. | Nothing. |
| ``cannot start: no bytecode in flash (<reason>); build the program with `jobo build` and copy it to the keyboard`` | The bytecode region holds no bytecode this engine reads. The reason is one of: too short, no bytecode magic, another format version, a length past the region, a bad checksum, a bad section table. Erased flash gives "no bytecode magic". | Build the program with `jobo build` and copy the UF2 to the keyboard. If it persists, the engine and the bytecode come from different builds of Jobo: rebuild both. |
| `cannot start: the engine is for <MCU> with <bootloader>, the program for <MCU> with <bootloader>` | The program was built for another board. | Check the program's `board`, and build again. |
| `cannot start: the program needs <n> <pool>, the engine has <m>` | A pool of the engine is too small for the program. `jobo build` checks the same, so the engine and the bytecode come from different builds. | Rebuild the engine, then the firmware. If `jobo build` then refuses the program, the program is too large for this engine. |
| `cannot start: the program's wiring does not read` | The Hardware section, or the counts that locate the wiring, are ill-formed. | Rebuild the engine, then the firmware. If it persists, open an issue with the program. |
| `cannot start: a key of the program is on no direct pin, the only scan method the engine has` | A key is on another scan method than a direct pin. `jobo build` checks the same, so the bytecode did not come from it. | As above. |
| `cannot start: the program uses pin <pin>, which the MCU does not have` | A pin number past the MCU's pins. The pin is named as `intrinsic.mcu` names the MCU's pins (`P0_09` on the nRF52840). | As above. |
| `cannot start: the program uses pin <pin>, which the engine reserves` | A pin the MCU reserves: on the nRF52840 `P0_09` and `P0_10` (NFC) and `P0_18` (reset), which the engine cannot use as GPIO without changing the UICR. The compiler refuses such a program (Rule 4.3), so the bytecode did not come from it. | As above. |
| `cannot start: the program uses pin <pin> twice` | Two uses of the program, such as two keys or a key and an indicator, name one pin. | As above. |
| `cannot start: the bytecode does not read` | The bytecode is ill-formed where its header could not show it, for example in its timing or its host setting. | Rebuild the engine, then the firmware. If it persists, open an issue with the program. |
| `cannot start: the interpreter refused the bytecode (<fault>)` | The interpreter found the bytecode ill-formed before it ran. | As above. |
| `stopped: the interpreter found the bytecode ill-formed (<fault>)` | The interpreter found the bytecode ill-formed while running; the keys may do nothing. | As above. |
| `the last run panicked; unplug the keyboard to start again` | The last run panicked (see Panics), and nothing runs. | Unplug the keyboard and plug it in again. If it happens again, open an issue with the program and what was pressed. |
