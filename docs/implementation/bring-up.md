# Bring-up on the bare XIAO nRF52840

Checks on hardware before the keyboard is assembled (milestone 4
design, §8). The owner has no debug probe, so every check reads the
engine's diagnostics serial port over USB.

Plan 6b, Task 8 extends this document into the full procedure. Until
then it holds the first check, which waits for the owner.

## Before each check

Rebuild the engine, then the firmware. An engine and a bytecode must
come from the same build of Jobo (`engine.md`).

```sh
engine/build.sh
cargo run -p jobo-cli -- build crates/jobo-cli/tests/programs/nape.jobo -o engine/target/nape.uf2
```

## 1. The engine starts and enumerates (plan 6b, Task 4)

This check catches what shows nothing at all without a probe: a wrong
clock, memory layout or vector table. At this stage the engine has
only its diagnostics serial port. It scans no keys and sends no
reports.

1. Connect the XIAO and double-tap its reset button. A USB drive
   appears.
2. Read `INFO_UF2.TXT` on the drive. Record the bootloader version and
   the SoftDevice. Compare them with the flash layout in `engine.md`.
3. Copy `engine/target/nape.uf2` to the drive. The drive disappears
   when the copy is done.
4. Run `ls /dev/tty.usbmodem*`. Open the port it shows with
   `screen /dev/tty.usbmodem… 115200`. To quit `screen`, press
   `Ctrl-a`, then `k`, then `y`.

Expected: `running`, once a second.

If nothing appears, record the following and debug before going on:
- the output of `ls /dev/tty.usbmodem*`;
- whether macOS lists the device under System Information, USB, and
  with which vendor and product ID (expected `0x1209:0x0001`, "Jobo
  keyboard").

Flashing cannot brick the board. A double tap on reset always returns
to the bootloader. To restore the firmware the board had before, copy
its UF2 the same way.

Result: not yet run.
