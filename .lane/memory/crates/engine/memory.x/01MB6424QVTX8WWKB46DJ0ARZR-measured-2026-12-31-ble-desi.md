---
id: 01MB6424QVTX8WWKB46DJ0ARZR
anchor: '@file'
created: 2026-12-31T13:19:06Z
norm: '1'
---

Measured 2026-12-31 (BLE design): nrf-sdc 0.4 + nrf-mpsl 0.4 + trouble-host 0.8 HOGP adds ~16 KB of statics (138,216 -> 154,368 B), leaving the stack only 9,464 B above the 96 KiB the depth is measured against; MPSL's priority-0 interrupts nest on the same stack, so BLE buffers or pool growth must be paid for elsewhere.
