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

  It is the same for every program. It is built from the `engine/`
  workspace (plan 6b).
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
| 2 | the descriptor's format version, 1 |
| 3 | the MCU (`jobo_bytecode::target`) |
| 4 | the bootloader |
| 5 | the application's address: where the engine binary's first byte is flashed |
| 6 | the bytecode region's address |
| 7 | the bytecode region's length in bytes |
| 8–18 | the capacity of each pool, in the order of `jobo_device::Capacity`'s fields |
| 19 | the nesting levels the engine's stack holds (`Capacity::depth`) |

The descriptor is 20 words (`jobo_device::DESCRIPTOR_WORDS`).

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
96 KiB stack, and `depth` starts at 128, to be measured at bring-up.
An interpreter that does not recurse on the native stack is #118.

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
