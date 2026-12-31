---
id: 01MB47ESPS4KGYPV0AC29S4SJQ
anchor: fn check
created: 2026-12-30T19:39:58Z
norm: '1'
sig: d63ea242ca75a195
body_hash: 8f4d8b1812fbb34b
raw_hash: d233e7a63697649e
lines: 19-53
---

A duplex matrix (diodes: PerKey) can read an unpressed key when three keys are held: a forward path through opposite-facing diodes (C->R1->C'->R0) reaches the driven line, gated only by three diode drops vs the input threshold. Keep refusing duplex on the device until Rule 4.6 settles it (docs/superpowers/specs/2026-12-31-matrix-scan-design.md §5.6); plain matrices with diodes cannot ghost.
