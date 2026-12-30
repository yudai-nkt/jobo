---
id: 01MB3T79JH792WJM4PKH8AB3X1
anchor: async fn run
created: 2026-12-30T15:48:40Z
norm: '1'
---

embassy-rp 0.10's USB driver returns Unsupported from remote_wakeup, so on the RP2040 device.remote_wakeup() silently fails while the config descriptor still advertises it (checked 2026-12-31).
