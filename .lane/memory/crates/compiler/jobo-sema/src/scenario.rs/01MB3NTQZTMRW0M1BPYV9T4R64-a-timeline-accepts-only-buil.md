---
id: 01MB3NTQZTMRW0M1BPYV9T4R64
anchor: fn constant
created: 2026-12-30T14:31:55Z
norm: '1'
sig: 89627208c2be7f59
body_hash: 915f9b4b3e7828ce
raw_hash: 2c40861969c82e2c
lines: 210-224
---

A timeline accepts only built-in constants here: a user `const X: HostKey = A;` is an unknown_name in `kb X`. The owner chose this on 2026-12-30 (https://github.com/yudai-nkt/jobo/issues/129); it is left untested on purpose so it can be widened later.
