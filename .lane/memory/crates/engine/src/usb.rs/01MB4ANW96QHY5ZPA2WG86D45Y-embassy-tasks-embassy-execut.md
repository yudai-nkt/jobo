---
id: 01MB4ANW96QHY5ZPA2WG86D45Y
anchor: type UsbDriver
created: 2026-12-30T20:36:15Z
norm: '1'
sig: fc6c6d4d0e25313e
body_hash: e3b0c44298fc1c14
raw_hash: 61d7095c8ffe8d1f
lines: 41-41
---

Embassy tasks (#[embassy_executor::task]) cannot be generic, but generic async fns can be: share the USB code as e.g. run_usb<D: Driver<'static>> in a library and wrap it in a few-line concrete task per MCU binary crate (RP2040 design D4 (b), PR #150), rather than a cfg-selected alias.
