---
id: 01MB3NTR0N0DFW54A0EH1K7687
anchor: fn entity
created: 2026-12-30T14:31:55Z
norm: '1'
sig: 2c72739e2c3c72df
body_hash: 4dfebabc2636270b
raw_hash: e1d8b4020fdcd6fb
lines: 162-167
---

`std.A` must stay unresolved: `std` is a package, and the built-in constants are no declaration of it (Rules 10.3, 10.14). A built-in is qualified by its type instead (`HostKey.A`, Rule 7.17).
