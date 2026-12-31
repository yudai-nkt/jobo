---
id: 01MB6424RQ8XTP02P78ZAVZMXP
anchor: Irqs
created: 2026-12-31T13:19:06Z
norm: '1'
---

With nrf-mpsl, CLOCK_POWER must be bound to both usb::vbus_detect::InterruptHandler and nrf_mpsl::ClockInterruptHandler (bind_interrupts! takes both; links, runtime unverified), and MPSL manages HFXO: hold nrf_mpsl's Hfclk guard while USB is powered instead of relying on embassy_nrf::init's hfclk_source.
