---
id: 01MB3T7GWS1HZYX5VZR63TNCHZ
anchor: fn run
created: 2026-12-30T15:48:48Z
norm: '1'
sig: b76f6afd5c9a9ac2
body_hash: 208869d7b73edb7a
raw_hash: b43fe7112a21db3e
lines: 209-219
---

embassy-rp 0.10's USB driver returns Unsupported from remote_wakeup, so on the RP2040 device.remote_wakeup() silently fails while the config descriptor still advertises it (checked 2026-12-31).
