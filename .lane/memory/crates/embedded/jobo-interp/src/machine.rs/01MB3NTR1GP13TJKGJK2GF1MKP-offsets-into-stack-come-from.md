---
id: 01MB3NTR1GP13TJKGJK2GF1MKP
anchor: struct Machine
created: 2026-12-30T14:31:55Z
norm: '1'
---

Offsets into `stack` come from the bytecode, yet many sites index it directly. This crate must never panic on any bytecode, so a new index must be proven in range or use `.get()`; the audit is https://github.com/yudai-nkt/jobo/issues/145.
