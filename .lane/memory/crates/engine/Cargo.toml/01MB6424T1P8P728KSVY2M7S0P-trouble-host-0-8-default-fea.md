---
id: 01MB6424T1P8P728KSVY2M7S0P
anchor: '@file'
created: 2026-12-31T13:19:06Z
norm: '1'
sig: 380d87cc4f4860f2
body_hash: b404db2435f420ea
raw_hash: 394efbbd9741db6d
lines: 1-62
---

trouble-host 0.8 default features (central, extended-advertising) reference HCI functions missing from nrf-sdc's peripheral-only library and fail at link time; use default-features = false. nrf-sdc-sys/nrf-mpsl-sys run bindgen, so engine builds (CI) need libclang.
