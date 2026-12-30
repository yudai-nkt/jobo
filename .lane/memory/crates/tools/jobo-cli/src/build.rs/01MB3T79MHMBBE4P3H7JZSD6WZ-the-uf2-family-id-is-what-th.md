---
id: 01MB3T79MHMBBE4P3H7JZSD6WZ
anchor: const NRF52840_FAMILY
created: 2026-12-30T15:48:40Z
norm: '1'
sig: 40d507b46c907611
body_hash: e3b0c44298fc1c14
raw_hash: 4c9dcc80688dfeaf
lines: 14-14
---

The UF2 family ID is what the bootloader accepts, not a fact of the engine binary: the RP2040 boot ROM takes 0xE48BFF56 and ignores blocks of other families, so the family must follow the program's target.
