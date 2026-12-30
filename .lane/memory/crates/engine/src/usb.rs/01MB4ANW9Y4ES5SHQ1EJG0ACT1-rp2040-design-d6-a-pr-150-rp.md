---
id: 01MB4ANW9Y4ES5SHQ1EJG0ACT1
anchor: fn run
created: 2026-12-30T20:36:15Z
norm: '1'
sig: b76f6afd5c9a9ac2
body_hash: 208869d7b73edb7a
raw_hash: b43fe7112a21db3e
lines: 209-219
---

RP2040 design (D6 (a), PR #150): RP2040 remote wakeup is planned as a function in the RP2040 binary crate that sets USBCTRL_REGS SIE_CTRL.RESUME through rp-pac (safe, no unsafe), only while suspended and enabled by the host. It touches a peripheral the embassy-rp driver owns (safe only because embassy-rp 0.10 writes SIE_CTRL solely at enable), and must be removed once embassy-rp implements Bus::remote_wakeup.
