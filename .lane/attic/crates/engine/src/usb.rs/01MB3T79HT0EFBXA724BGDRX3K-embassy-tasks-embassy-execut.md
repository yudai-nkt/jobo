---
id: 01MB3T79HT0EFBXA724BGDRX3K
anchor: type UsbDriver
created: 2026-12-30T15:48:40Z
norm: '1'
sig: fc6c6d4d0e25313e
body_hash: e3b0c44298fc1c14
raw_hash: 61d7095c8ffe8d1f
lines: 41-41
---

Embassy tasks (#[embassy_executor::task]) cannot be generic, so the USB tasks must name one concrete driver type; a second MCU or a USB/IP driver (#117) has to swap this alias by cfg, not make usb.rs generic.
