---
id: 01MB47ESQHSVHHP09F3DDFMB0T
anchor: fn wired
created: 2026-12-30T19:39:58Z
norm: '1'
sig: 39f9c5ecc1eeb869
body_hash: 8eefcd681da8e6de
raw_hash: 0e17869af13d8169
lines: 57-76
---

Matrix scanning must never drive two pins at once: all matrix lines idle as inputs with pull-up and one line at a time is driven low (matrix design §4, §5.2). Driving unselected lines high would fight a low output through two diodes on duplex or miswired boards.
