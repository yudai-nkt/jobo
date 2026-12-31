---
id: 01MB642J1Q94C0NMVR5EB8X4C3
anchor: fn start
created: 2026-12-31T13:19:20Z
norm: '1'
sig: 417ce143601bfb78
body_hash: d8c391662ae493c1
raw_hash: c6c4745a1e9f4a9a
lines: 150-204
---

With nrf-mpsl, CLOCK_POWER must be bound to both usb::vbus_detect::InterruptHandler and nrf_mpsl::ClockInterruptHandler (bind_interrupts! takes both; links, runtime unverified), and MPSL manages HFXO: hold nrf_mpsl's Hfclk guard while USB is powered instead of relying on embassy_nrf::init's hfclk_source.
