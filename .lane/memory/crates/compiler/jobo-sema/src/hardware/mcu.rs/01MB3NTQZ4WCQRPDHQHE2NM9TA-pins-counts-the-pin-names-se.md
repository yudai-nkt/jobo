---
id: 01MB3NTQZ4WCQRPDHQHE2NM9TA
anchor: struct McuDesc
created: 2026-12-30T14:31:55Z
norm: '1'
sig: e2d521a854558347
body_hash: c64448b18ef060f3
raw_hash: 84692c6133938531
lines: 12-20
---

`pins` counts the pin names sema accepts for an MCU; it is not `jobo_bytecode::target::Mcu::pins()`, the pins the engine drives (Virtual: 30 here, 0 there). Merging the two makes jobo-device keyboard tests on Virtual fail with unknown_pin.
