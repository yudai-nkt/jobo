---
id: 01MB6424VAYVQQYK5Z869KHNZE
anchor: '@file'
created: 2026-12-31T13:19:06Z
norm: '1'
---

Seeed's wiki: P0_14 (READ_BAT_ENABLE) is active low; driven high it can put near-VBAT on P0_31 (AIN7, ~1/3 divider 1M/510k) and risk the pin. Keep P0_14 low (confirm against the schematic before battery work).
