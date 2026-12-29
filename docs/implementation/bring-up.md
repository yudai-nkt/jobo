# Bring-up on the bare XIAO nRF52840

Checks on hardware before the keyboard is assembled (milestone 4
design, §8). The owner has no debug probe, so every check reads the
engine's diagnostics serial port over USB (`engine.md`, Diagnostics).

Do the checks in order: each one relies on the ones before it. Record
each result at its end.

## Before each check

Rebuild the engine, then the firmware. An engine and a bytecode must
come from the same build of Jobo (`engine.md`).

```sh
crates/engine/build.sh
cargo run -p jobo-cli -- build crates/tools/jobo-cli/tests/programs/nape.jobo -o crates/engine/target/nape.uf2
```

To flash a UF2: connect the XIAO and double-tap its reset button. A
USB drive appears. Copy the UF2 to it; the drive disappears when the
copy is done.

Flashing cannot brick the board. A double tap on reset always returns
to the bootloader. To restore the firmware the board had before, copy
its UF2 the same way.

To read the diagnostics: run `ls /dev/tty.usbmodem*`, then open the
port it shows with `screen /dev/tty.usbmodem… 115200`. To quit
`screen`, press `Ctrl-a`, then `k`, then `y`.

The keys are tested without switches: a key is pressed while its pin
is connected to GND with a wire (the Nape's keys are active low).

## 1. The bootloader

Double-tap reset and read `INFO_UF2.TXT` on the drive. Record the
bootloader version and the SoftDevice. Compare them with the flash
layout in `engine.md`: the engine starts at `0x27000`, after the
SoftDevice S140 v7.

Result (2026-12-28, XIAO nRF52840 Sense): passed. UF2 Bootloader 0.6.1
(Nov 12 2021), Board-ID `Seeed_XIAO_nRF52840_Sense`, SoftDevice S140
7.3.0. The Sense has the same MCU, bootloader and pins as the plain
XIAO.

## 2. The engine starts and enumerates

This check catches what shows nothing at all without a probe: a wrong
clock, memory layout or vector table.

Flash `crates/engine/target/nape.uf2`, then open the diagnostics.

Expected, once a second:

```text
jobo engine 0.1.0
running
stack: <n> of <size> bytes used at most
```

If nothing appears, record the following and debug before going on:
- the output of `ls /dev/tty.usbmodem*`;
- whether macOS lists the device under System Information, USB, and
  with which vendor and product ID (expected `0x1209:0x0001`, "Jobo
  keyboard").

If a status other than `running` appears, `engine.md`'s table of
status lines says what it means.

If this check fails on the full engine, flash the engine of commit
`d7476bb`, which has only the diagnostics port, to tell the start-up
apart from the rest.

Result (2026-12-28): passed. macOS showed its Keyboard Setup Assistant,
and the port was `/dev/tty.usbmodem1103`. The diagnostics read
`jobo engine 0.1.0`, `running`, `stack: 6272 of 123920 bytes used at
most`. Finder's error -36 after the copy, and its notice that the disk
was not ejected properly, are what any UF2 copy gives.

## 3. Keys and the indicator

With the Nape flashed and a text editor focused on the host:
1. Connect `D0` to GND. Expected: `a` is typed once, without repeats
   beyond the host's own key repeat.
2. The same for `D1`–`D5`. Expected: `b`–`f`.
3. Turn Caps Lock on and off on another keyboard of the host. Expected:
   the XIAO's red LED lights and goes out with it. macOS keeps Caps
   Lock per keyboard and does not send it to the XIAO: use a Linux host
   for this step.

Result (2026-12-28): passed. `D0`–`D5` typed `a`–`f` on macOS. On
macOS the LED stayed dark when Caps Lock was turned on another
keyboard; on Linux it lit and went out with it.

## 4. `reset` and `bootloader`

Build and flash `crates/engine/bring-up/actions.jobo`: the Nape with
`reset` on `K4` (`D4`), `bootloader` on `K5` (`D5`), and remote wakeup.

```sh
cargo run -p jobo-cli -- build crates/engine/bring-up/actions.jobo -o crates/engine/target/actions.uf2
```

1. Connect `D4` to GND. Expected: the diagnostics port disappears and
   comes back, and the status is `running` again.
2. Connect `D5` to GND. Expected: the bootloader's drive appears.

Result (2026-12-28): passed. After `D4`, `screen` exited with the port;
reopened, the status was `running`.

## 5. Sizing `depth`

The engine's `depth` (`crates/engine/src/pools.rs`) started at 128. This check
measures what one nesting level costs on the stack, and sets `depth`
from it.

1. Flash the Nape (`Info.depth` 6). Press each key once. Record the
   stack line's `<n>`: *H*₆.
2. Build and flash `crates/engine/bring-up/deep.jobo`: the Nape with
   `K0` calling a chain of 40 functions, 121 nesting levels. Connect `D0` to
   GND. Expected: `a` is typed. Record `<n>`: *H*₁₂₁.
3. One level costs *c* = (*H*₁₂₁ − *H*₆) / 115 bytes. The stack's base,
   used whatever the program, is *b* = *H*₆ − 6*c*.
4. Set `depth` to ⌊(96 KiB − *b*) / *c* × 0.8⌋: the engine reserves
   96 KiB of stack (owner's decision 5), with a fifth kept as margin.
   Commit the new value with the measurements.

```sh
cargo run -p jobo-cli -- build crates/engine/bring-up/deep.jobo -o crates/engine/target/deep.uf2
```

A program deeper than `depth` is refused by `jobo build` ("the program
needs … nesting levels"); the CLI's tests cover that.

Result (2026-12-28): passed; `deep.jobo` typed `a`. *H*₆ = 6416 (reached at the first key; the other
keys left it unchanged), *H*₁₂₁ = 23800. So *c* = 17384 / 115 ≈ 151.2
bytes and *b* ≈ 5509 bytes, and `depth` = ⌊(98304 − 5509) / 151.2 ×
0.8⌋ = 491.

## 6. A panic

Build the engine with the bring-up feature `panic-on-reset`, in which
`reset` panics instead, then `actions.jobo` with it:

```sh
crates/engine/build.sh --features panic-on-reset
cargo run -p jobo-cli -- build crates/engine/bring-up/actions.jobo -o crates/engine/target/actions-panic.uf2
```

1. Flash it and open the diagnostics. Connect `D4` to GND. Expected:
   the port disappears and comes back, and the status is `the last run
   panicked; unplug the keyboard to start again`. The keys type
   nothing.
2. Unplug the XIAO and plug it in again. Expected: `running`, and the
   keys type again.

Then rebuild the engine without the feature
(`crates/engine/build.sh`) and flash the Nape again.

Result (2026-12-28): passed. After `D4` the port came back with the
panic status and the keys typed nothing; after unplugging and plugging
in again, `running`, and the keys typed.

## 7. Sleep, wake and remote wakeup

A USB controller must not be written to while the bus is suspended;
the engine holds its reports and diagnostics until the bus wakes. Only
hardware shows whether that holds.

Flash `crates/engine/target/actions.uf2` (step 4) and open the diagnostics.

1. Put the host to sleep. Wake it with its own keyboard. Expected: the
   diagnostics continue (reopen `screen` if macOS closed the port),
   the status is `running`, and `D0` types `a`.
2. Put the host to sleep again. Connect `D0` to GND. Expected: the host
   wakes. Whether `a` is typed depends on the host.
3. Put the host to sleep, unplug the XIAO, wake the host and plug the
   XIAO in. Expected: `D0` types `a`, and Caps Lock lights the LED (on
   a Linux host, as in check 3).

Result (2026-12-28, macOS): steps 1 and 2 passed. Step 3 was not
run.

## 8. The boot protocol (optional)

If a PC with a BIOS or UEFI setup screen is at hand: plug the XIAO in
with the Nape flashed and enter the setup screen. Expected: the keys
type where the setup takes text, or at least the setup does not hang
when they are pressed. The setup uses the boot protocol, and the
keyboard's endpoint takes packets of 64 bytes, which some firmware
does not expect.

Result (2026-12-28): not run; no such PC was used.
