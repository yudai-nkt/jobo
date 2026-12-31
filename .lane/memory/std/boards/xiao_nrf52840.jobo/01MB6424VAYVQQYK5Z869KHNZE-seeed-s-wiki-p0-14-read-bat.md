---
id: 01MB6424VAYVQQYK5Z869KHNZE
anchor: '@file'
created: 2026-12-31T13:19:06Z
norm: '1'
sig: 99c8f57ee7cc8dab
body_hash: 77d1406e14b81e28
raw_hash: b95483b3c00691b3
lines: 1-34
---

Seeed's wiki: P0_14 (READ_BAT_ENABLE) is active low; driven high it can put near-VBAT on P0_31 (AIN7, ~1/3 divider 1M/510k) and risk the pin. Keep P0_14 low (confirm against the schematic before battery work).
