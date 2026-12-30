---
id: 01MB3NTR1GP13TJKGJK2GF1MKP
anchor: struct Machine
created: 2026-12-30T14:31:55Z
norm: '1'
sig: b0e7d32fc82517b1
body_hash: 1ee9ddf32ad43d44
raw_hash: 8f0fe35a0a23adbd
lines: 96-121
---

Offsets into `stack` come from the bytecode, yet many sites index it directly. This crate must never panic on any bytecode, so a new index must be proven in range or use `.get()`; the audit is https://github.com/yudai-nkt/jobo/issues/145.
