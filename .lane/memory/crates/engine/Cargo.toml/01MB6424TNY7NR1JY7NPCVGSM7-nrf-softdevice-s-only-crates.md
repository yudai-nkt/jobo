---
id: 01MB6424TNY7NR1JY7NPCVGSM7
anchor: '@file'
created: 2026-12-31T13:19:06Z
norm: '1'
sig: 380d87cc4f4860f2
body_hash: b404db2435f420ea
raw_hash: 394efbbd9741db6d
lines: 1-62
---

nrf-softdevice's only crates.io release (0.1.0, 2024-01) depends on embassy-sync 0.5; matching the engine's Embassy needs its git master, which deny.toml's unknown-git = deny rejects. It supports S140 v7 only.
