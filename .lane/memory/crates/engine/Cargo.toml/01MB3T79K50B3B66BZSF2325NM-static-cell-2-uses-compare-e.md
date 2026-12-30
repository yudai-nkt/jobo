---
id: 01MB3T79K50B3B66BZSF2325NM
anchor: '@file'
created: 2026-12-30T15:48:40Z
norm: '1'
sig: 380d87cc4f4860f2
body_hash: b404db2435f420ea
raw_hash: 394efbbd9741db6d
lines: 1-62
---

static_cell 2 uses compare_exchange; on thumbv6m-none-eabi (RP2040) it fails to compile unless portable-atomic is added with its critical-section feature.
