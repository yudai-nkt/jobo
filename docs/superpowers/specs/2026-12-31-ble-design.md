# Bluetooth Low Energy: HID over GATT on the nRF52840

Date: 2026-12-31
Status: draft, for the owner's review. Design only: no plan and no code
until it is approved. The specification changes in §7 are a proposal;
they come as their own commit in plan B1.

This document designs wireless host connections for Jobo, starting with
a keyboard that is a Bluetooth Low Energy (BLE) HID device on the
nRF52840 (the XIAO nRF52840 first). It builds on:
- the [milestone 4 design](2026-12-15-milestone-4-device-design.md)
  (cited as "M4 §n"), which left BLE out of scope;
- the RP2040 design, [PR #150](https://github.com/yudai-nkt/jobo/pull/150)
  (cited as "RP §n"), whose engine split (RP D4 (b): a library
  `jobo-engine` and one binary crate per MCU) this design follows;
- the matrix design, [PR #151](https://github.com/yudai-nkt/jobo/pull/151)
  (cited as "MX §n"), for scanning and its later interrupt wake.

Terms as in `docs/implementation/engine.md`: the **engine** is the
prebuilt executable for one MCU and bootloader; a **firmware** is the
engine plus one program's bytecode, as a UF2 file.

## 1. Intent and why

The XIAO nRF52840 has a radio and a battery charger, and the owner's
devices are wireless by nature. Today Jobo's engine leaves both unused
(M4 §1). The goal is a keyboard that types over BLE, with the same
meaning as over USB.

What "the same meaning" asks for, and where wireless keyboard firmware
commonly goes wrong (this section may name such pitfalls; the
specification never does):

- **Reports merged or dropped by a slow link.** Wireless links carry
  fewer reports per second than USB. Firmware that keeps only the
  latest value of a report characteristic turns a tap into nothing.
  Jobo's delivery already forbids this (Rule 4.20): every committed
  report change is its own notification, and the output backlog (Rule
  4.23) absorbs what the link cannot take yet.
- **Keys stuck on the host that was left.** Switching profiles or
  outputs while a key is held can leave that key pressed on the old
  host, or never pressed on the new one. §7.3 makes switching an output
  event, ordered with report changes, so the old host is left with
  nothing held and the new one gets the current reports.
- **Behavior that depends on the transport.** Tap-hold timing, combos
  and layers must not change with the connection. They do not: the
  runtime never sees the transport; only delivery does.
- **Bluetooth state as hidden state.** Which profile is selected, and
  which hosts are bonded, live outside the program. The design keeps
  them out of the program's shared state, and gives behaviors only what
  they need: actions that select or forget, and host state to read
  (§7.2).

## 2. Scope

**In the first BLE milestone (plans B1, B2; D3):**
- A HID over GATT (HOGP) peripheral: a keyboard and consumer control,
  as on USB, with the boot protocol (§9).
- LE Secure Connections pairing ("Just Works") and bonding, the bond
  kept in flash across runs and across flashing (§10).
- One host profile, and an action that forgets its bond.
- The Device Information Service, with a PnP ID only (fixed data).
- USB and BLE in one firmware; which one receives reports is chosen
  automatically, and an action overrides it (D4).
- The language: a `ble(…)` host connection, the radio as an MCU
  capability, connection events, and the actions (§7).

**Later, in this order (plans B3, B4):**
1. Several profiles (several bonded hosts) and switching between them.
2. The Battery Service, with the battery read on the XIAO nRF52840.
3. Power: idle scanning (Rule 4.17), deep sleep and wake on a key (Rule
   4.18).

**Later, not designed here:**
- A diagnostics service over BLE (D9 (b)).
- Waking from a matrix by interrupt (MX §5.4), which battery matrices
  need; it joins B4 once matrices exist.
- **Split keyboards over BLE** (Rule 4.19's link). They need the
  central role, a larger controller library, and the link's time
  agreement. A design of their own, after this one has run on hardware.
- Wireless on other MCUs. The host side chosen here (TrouBLE, D1) is
  generic over the controller, so it would serve other radios, but no
  such board is planned.

## 3. Constraints

- **Flash.** The Adafruit nRF52 bootloader keeps the MBR and SoftDevice
  S140 v7 at `0x00000`–`0x27000`, and starts the application at
  `0x27000` (`engine.md`, "Flash layout"). The engine's region is
  `0x27000`–`0xDD000`: 712 KiB.
- **RAM.** 256 KiB. The engine's statics take 138,216 bytes today, and
  `memory.x` asserts a stack of at least 96 KiB (98,304 bytes): the
  `depth` of 491 is measured against it (`bring-up.md`, check 5). That
  leaves about 26 KB for BLE.
- **The engine's Embassy versions** (`crates/engine/Cargo.lock`):
  `embassy-nrf` 0.11.0, `embassy-sync` 0.8.0, `embassy-time` 0.5.2,
  `embassy-executor` 0.10.0, `embassy-usb` 0.6.0.
- **Clean room.** Nordic's libraries are binary blobs under a permissive
  but non-standard license (§4.3); none of the projects read for this
  design is copyleft.
- **No panics for defects of a firmware** (CLAUDE.md,
  [#114](https://github.com/yudai-nkt/jobo/issues/114)): a radio that
  does not start, or a host that misbehaves, is a status, never a
  panic.
- **`unsafe`** only in `flash.rs` and `stack.rs`. Nothing in this design
  needs more (§6.4).

## 4. Measurements

All builds: `thumbv7em-none-eabihf`, the engine's release profile
(`opt-level = "s"`, LTO, one codegen unit), Rust 1.100.1, in a scratch
directory, not committed.

### 4.1 Versions that fit the engine

| crate | version | depends on | license |
|---|---|---|---|
| `nrf-sdc` | 0.4.0 (2026-08) | `embassy-nrf` ^0.11, `embassy-sync` ^0.8, `bt-hci` ^0.10 | MIT OR Apache-2.0 |
| `nrf-mpsl` | 0.4.0 (2026-08) | `embassy-nrf` ^0.11, `embassy-sync` ^0.8 | MIT OR Apache-2.0 |
| `nrf-sdc-sys`, `nrf-mpsl-sys` | 0.3.0 | Nordic's static libraries | none in the manifest; `LicenseRef-Nordic-5-Clause` in the crate |
| `trouble-host` | 0.8.0 (2026-08) | `bt-hci` ^0.10, `embassy-sync` ^0.8, `embassy-time` ^0.5.1 | Apache-2.0 OR MIT |
| `nrf-softdevice` | 0.1.0 on crates.io (2024-01) | `embassy-sync` ^0.5 | MIT OR Apache-2.0 |
| `nrf-softdevice` | git `master` (2026-08) | `embassy-sync` 0.8 | MIT OR Apache-2.0 |
| `nrf-softdevice-s140` | 0.1.2 | S140 v7 headers | Nordic's 5-clause text, no SPDX field |

`nrf-sdc`, `nrf-mpsl` and `trouble-host` match the engine's Embassy
exactly, from crates.io. `nrf-softdevice` matches only from git.

### 4.2 Sizes

**Baseline:** today's engine.

**Engine + HOGP:** today's engine with a throwaway `ble.rs`, built on
`nrf-sdc` 0.4 (peripheral-only library), `nrf-mpsl` 0.4 and
`trouble-host` 0.8 with `security`. It includes:
- a HOGP keyboard, consumer and boot reports, the Battery and Device
  Information services;
- LESC bonding written to flash;
- USB beside BLE, with `CLOCK_POWER` bound to both handlers.

| section | baseline | engine + HOGP | difference |
|---|---|---|---|
| `.text` | 75,364 | 228,832 | +153,468 |
| `.rodata` | 2,344 | 3,824 | +1,480 |
| `.data` | 75,936 | 77,168 | +1,232 |
| `.bss` | 62,280 | 77,200 | +14,920 |
| statics (`.data` + `.bss`) | 138,216 | 154,368 | +16,152 |
| stack (RAM − statics) | 123,920 | 107,768 | −16,152 |

The engine with HOGP links and passes `memory.x`'s assertion: the stack
stays 9,464 bytes above 96 KiB. Its flash image (code, read-only data
and the `.data` copy) is about 310 KB of the 712 KiB region.

Where the 153 KB of code goes, from a standalone HOGP peripheral built
the same way (158,916 bytes of `.text`, 16,600 bytes of statics):

| part | bytes of `.text` |
|---|---|
| Nordic's SoftDevice Controller and MPSL (the blob) | ≈ 51,300 |
| `trouble-host` (L2CAP, ATT, GATT server, security manager) | ≈ 52,500 |
| the application's async state machines (GATT events, advertising) | ≈ 30,000 |
| cryptography for LESC (`p256`, `aes`, `cmac`, `rand`) | ≈ 15,200 |
| the rest (executor, `bt-hci`, `nrf-mpsl`'s glue) | ≈ 10,000 |

**The SoftDevice alternative:** `nrf-softdevice` (git `master`), with
the S140 already in flash. Its HID keyboard example, without bond
storage, builds to 11,876 bytes of `.text` and 3,516 bytes of statics.
The SoftDevice itself needs RAM below the application's. The example
reserves 31 KiB for six connections. The amount for one connection is
known only at run time (`sd_ble_enable` reports it), so it is **not
measured**; Nordic's published figures put it well over 10 KiB.

### 4.3 Licenses and `cargo-deny`

Every new crate linked into the engine is MIT, Apache-2.0 or
BSD-3-Clause (`subtle`), except the two `-sys` crates. `cargo-deny`, run
as CI runs it on the engine with HOGP, fails only on these two:

```
error[unlicensed]: nrf-mpsl-sys = 0.3.0 is unlicensed
error[unlicensed]: nrf-sdc-sys = 0.3.0 is unlicensed
```

Their manifests name a license file, `third_party/nordic/nrfxlib/LICENSE`,
whose text is the **Nordic 5-Clause License**
(`LicenseRef-Nordic-5-Clause`). Its terms:
1. Redistributions of source keep the notice.
2. Binary redistributions reproduce it, except when embedded into a
   Nordic chip in a product.
3. Nordic's name is not used to endorse.
4. Use only with a Nordic chip.
5. No reverse engineering of the binary.

The license is not copyleft, and it binds nothing in Jobo's own code. It
does put conditions on a firmware that contains the blob: clause 2
asks for the notice when the UF2 is distributed, and clause 4 is met
because the engine runs only on the nRF52840. The S140 in flash is
under the same text, but Jobo distributes no SoftDevice: the board's
bootloader came with it.

This addition to `deny.toml` passes (`bans ok, licenses ok, sources
ok`), and allows the license for these two crates only (D2):

```toml
[[licenses.clarify]]
crate = "nrf-sdc-sys"
expression = "LicenseRef-Nordic-5-Clause"
license-files = [{ path = "third_party/nordic/nrfxlib/LICENSE", hash = 0x42474f6a }]

[[licenses.clarify]]
crate = "nrf-mpsl-sys"
expression = "LicenseRef-Nordic-5-Clause"
license-files = [{ path = "third_party/nordic/nrfxlib/LICENSE", hash = 0x42474f6a }]

[[licenses.exceptions]]
crate = "nrf-sdc-sys"
allow = ["LicenseRef-Nordic-5-Clause"]

[[licenses.exceptions]]
crate = "nrf-mpsl-sys"
allow = ["LicenseRef-Nordic-5-Clause"]
```

The SoftDevice route fails differently:
- three `source-not-allowed` errors for the git dependency
  (`unknown-git = "deny"`);
- `nrf-softdevice-s140` is unlicensed in the same way as the two `-sys`
  crates, so it would need the same clarification.

### 4.4 Other facts checked

- `trouble-host`'s default features include `central` and
  `extended-advertising`. They call functions that the peripheral-only
  controller library lacks, and the link fails. The engine uses
  `default-features = false`.
- `nrf-sdc-sys` and `nrf-mpsl-sys` run `bindgen` in their build scripts,
  so building the engine needs `libclang`: on CI's Linux runner, an
  `apt` package. Users are not affected: they never build the engine.
- MPSL takes the `CLOCK_POWER` interrupt, which `embassy-nrf`'s USB VBUS
  detection also needs. `bind_interrupts!` accepts both handlers on one
  interrupt, and the build links. That both work together at run time is
  **not verified** (B2's bring-up, §11).
- MPSL manages the high-frequency crystal. USB needs it running, so the
  engine holds `nrf_mpsl`'s `Hfclk` guard while USB is powered, instead
  of starting the crystal once in `embassy_nrf::init` as today.
- `nrf-softdevice` supports the S140 v7 only (its README). The XIAO
  nRF52840's bootloader keeps v7 (`engine.md`). Other nRF52840
  controller boards sold for keyboards are commonly said to keep an
  S140 v6 under the same bootloader; this is to be confirmed. An engine
  on the SoftDevice would refuse such boards.

## 5. Decision 1: the BLE stack

### 5.1 Alternatives

**(a) Nordic's SoftDevice Controller (`nrf-sdc`) and MPSL (`nrf-mpsl`)
linked into the engine, with TrouBLE (`trouble-host`) as the host.**
- The controller is Nordic's, the same one Nordic's own SDK uses; the
  host is Rust, from the Embassy project.
- The S140 stays in flash, untouched and never enabled, as today.
- Costs:
  - 153 KB of code and 16 KB of RAM (§4.2);
  - a binary blob in every firmware (§4.3, D2);
  - a host that is younger than the SoftDevice's and not qualified by
    the Bluetooth SIG (§13).
- Gains:
  - crates.io versions that match the engine's Embassy;
  - no dependence on which SoftDevice the bootloader kept;
  - a host whose code can be read, tested and stepped through;
  - a host generic over `bt_hci::Controller`, so the GATT and HID code
    is written once, in `jobo-engine`, and another radio would need only
    a new controller.

**(b) `nrf-softdevice` with the S140 that the bootloader keeps.**
- The SoftDevice is Nordic's complete, qualified stack: controller and
  host. It is already in flash, so the engine grows by only about
  12 KB, plus bond storage.
- Costs:
  - RAM reserved below the application, measured only at run time;
  - the SoftDevice owns interrupt priorities 0, 1 and 4, and peripherals
    (`RTC0`, `TIMER0`, `RADIO`, `POWER`, `CLOCK`, the crypto blocks);
  - USB VBUS detection must go through the SoftDevice's events;
  - flash writes go through the SoftDevice;
  - a git dependency (no crates.io release since 2024), so `deny.toml`
    must allow the source;
  - a bound to S140 v7: a board whose bootloader kept another version
    needs another engine, or is refused.
  - Its host is a closed binary: a bug in pairing or GATT cannot be
    fixed or read.

**(c) Both, behind a trait in `jobo-engine`.** Two stacks to bring up,
test and keep in step. Only worth it if (a) fails on hardware.

**Not viable:**
- a pure-Rust controller: none is maintained, and none does LE Secure
  Connections;
- Zephyr's controller: it would bring a C build into the engine and
  Zephyr's own tooling.

### 5.2 Does (a) free the S140's flash?

No. The bootloader is built against the SoftDevice: it starts the
application at `0x27000`, after the SoftDevice. Writing over the
SoftDevice region would leave a bootloader that may no longer work.
Freeing that space would mean replacing the bootloader, which no user
should need to do. Nothing calls for it either: 712 KiB holds the
engine with BLE more than twice.

With the SoftDevice in flash but never enabled, the MBR and the
SoftDevice forward every interrupt to the application's vector table at
`0x27000`. The engine relies on this today for USB, `RTC1` and `GPIOTE`.
Under (a), `RADIO`, `TIMER0` and `RTC0` are forwarded too, which adds
a few cycles to MPSL's most time-critical handlers. Boards on this
bootloader are known to run other projects' SoftDevice Controller with
the S140 left in place. B2's plan confirms this from a permissive
project's board files (ZMK's, or Zephyr's), and B2's bring-up confirms
it on the XIAO (§11).

### 5.3 Recommendation

**(a)**, for:
- **Versions:** the dependencies match the engine's Embassy exactly,
  from crates.io.
- **Boards:** any nRF52840 bootloader works, whatever SoftDevice it
  keeps, or none.
- **A readable host:** bugs in it can be read, fixed and contributed
  upstream.
- **Reuse:** the host code is shared through the controller trait.

The costs fit: the code in flash, the RAM within the stack margin. The
blob's license needs D2.

*User sees:* nothing in behavior; a UF2 about twice as large (about
310 KB of payload instead of 154 KB), which copies in a few seconds
more.

## 6. The engine

### 6.1 Where the code goes, under RP D4 (b)

- **`jobo-engine` (the library), the transport-independent parts:**
  - `ble.rs`: the GATT server, HOGP, the Battery and Device Information
    services, advertising, the connection loop, bonds and profiles.
    Generic over `C: bt_hci::controller::Controller` and over flash
    (`embedded_storage_async::nor_flash::NorFlash`).
  - `output.rs`: the seam between the main loop and the host
    connections (§8.2).
- **`jobo-engine-nrf52840` (the binary), the nRF52840's part:**
  - `radio.rs`: MPSL and SDC setup with their peripherals (`RTC0`,
    `TIMER0`, `TEMP`, PPI channels 17–31, `RNG`) and interrupt
    bindings;
  - the `Hfclk` guard for USB;
  - MPSL's flash (`nrf_mpsl::Flash`, which schedules writes between
    radio events) as the bond store's `NorFlash`;
  - the battery reading (`SAADC`).
- **`crates/embedded/`, everything that can be tested on the host:**
  - **`jobo-hid`.** `jobo-usb` renamed, or split; its name is B1's
    call. Usages, report formats and descriptors serve USB and BLE
    alike. It gains the report map with report IDs that HOGP needs,
    and the report reference descriptors.
  - **`jobo-delivery`.** It gains the choice of connection (§8.2).
  - **A new `jobo-bond`.** The format of the bond store in flash,
    versioned, and its record handling, over a byte slice.
  - **`jobo-device`.** It gains the status lines for the radio, and
    the profile and output state machines, driven by events like `Bus`.

`TrouBLE`'s `#[gatt_server]` and `#[gatt_service]` are procedural macros.
CLAUDE.md's size rules bind `crates/compiler/` and `crates/embedded/`,
not the engine, so the engine may use them. *Claude's call:* use them.
The table they generate is what one would write by hand, and hand-written
attribute tables are where HOGP mistakes hide.

### 6.2 If BLE comes before R2

BLE needs nothing from R2 that blocks it. Plan B2 lays out its code as
R2 will split it, as M2 does for matrices (MX §5.3):
- `ble.rs` and `output.rs` contain no `embassy_nrf` import;
- `radio.rs` holds the nRF52840's part.

R2 then moves files, not code. The one rework risk: R2's generic main
loop must take the output seam of §8.2 as B2 defines it. R2's plan
therefore adopts B2's `output.rs` as it stands.

If R2 comes first (recommended, D10), B2 writes the same files straight
into the two crates.

### 6.3 Interrupt priorities

MPSL takes priority 0 for `RADIO`, `TIMER0` and `RTC0`, and sets
`CLOCK_POWER` to 4. `embassy-nrf`'s `GPIOTE`, time driver and `USBD`
interrupts must not preempt MPSL's high-priority handlers, so the
engine sets them to priority 2 or lower (*Claude's call*, checked
against `nrf-mpsl`'s documentation in B2's plan). The executor runs in
thread mode, as today.

### 6.4 No new `unsafe`

The throwaway engine with HOGP needs no `unsafe`:
- MPSL, SDC and their buffers go through `StaticCell`;
- flash writes go through `nrf_mpsl::Flash`'s safe API.

The bond store's address is a constant of the binary crate. It is not
read from linker symbols, since that would need `unsafe`; a `memory.x`
assertion keeps the constant and the layout equal.

### 6.5 Start-up and status lines

After step 6 of `engine.md`'s start-up (USB), the engine starts the
radio when the program declares a BLE connection. A radio that fails to
start (MPSL or SDC returns an error) is a status, not a panic:
`running; the radio did not start (<error>)`. The keys still work over
USB.

MPSL reports an internal assertion by calling a handler that `nrf-mpsl`
turns into a panic. A failed assertion in Nordic's blob is not a bug of
Jobo. *Claude's call:* the panic handler recognizes MPSL's message prefix
and records a distinct marker. The next start then runs without the
radio and says `the radio stack failed at <file>:<line>; unplug the
keyboard to start again`, instead of the panic status. B2's plan checks
that the message can be read without allocation.

## 7. The language (proposal)

None of this is in the specification yet. §7.6 lists what each chapter
gains; plan B1's first commit makes the changes.

### 7.1 Host connections (ch. 4, Rule 4.21 and new rules)

**Declaration (D6).** The hardware layer's `host:` takes one connection
or an ordered list of them:

```
host: usb();                                   // as today
host: [usb(remote_wakeup: true), ble(profiles: 3)];
host: ble(profiles: 1, name: "Pad");          // a wireless-only keyboard
```

`ble(…)` takes:
- `profiles`: how many hosts can be bonded, 1 by default;
- `name`: the name hosts show, the keyboard's name by default;
- `capacity`: as for USB (Rule 4.22);
- `interval`: the longest connection interval the keyboard asks for,
  15 ms by default, a duration from 7.5 ms to 4 s.

Every value is known at compile time.

**Radio (Rule 4.3's companion).** An MCU description (Rule 10.10) says
whether the MCU has a BLE radio:
- `nRF52840`: yes;
- `RP2040`: no;
- `Virtual`: yes, so that test vectors can use connections.

A `ble(…)` connection on a board whose MCU has no radio is an error of
ch. 4, found when the board is named (as Rule 10.10's *Consequences*
already promise). A board may reserve the radio away (`radio: none`),
for a board with no antenna.

**Connections (new rule, after 4.25).** Each declared connection is
connected or not, independently. A `ble` connection has `profiles`
**profiles**, numbered from 1. At most one profile is selected at a
time, and only the selected profile can be connected. A profile is
**bonded** when a host has paired with it and the pairing is kept.

**Profile selection is not shared state.** It lives with the keyboard
across runs, like the host's own state, and enters a run as a host
event at timestamp 0 (§7.2). So a run's meaning stays a function of
its input events (Principle 1.9), even though the selected profile
outlives the run.

### 7.2 Connection events and host state (ch. 3 Rule 3.4, Rule 4.24) — D7

New host events:
- `connected c` and `disconnected c`, for each connection *c* (`usb`,
  `ble`). For USB, "connected" is Rule 4.21's connection: configured
  by the host.
- `profile p`: profile *p* of the `ble` connection was selected. It is
  given at timestamp 0 for the profile kept from the last run, and
  whenever a selection takes effect.
- `output c`: connection *c* became the one that receives reports
  (§7.3).

Host state (Rule 4.24) gains:
- `host.connected(c)`, a `Bool`;
- `host.profile`, an `Int` from 1 to `profiles`;
- `host.bonded(p)`, a `Bool`;
- `host.output`, a value of a built-in enumeration `HostConnection`
  with the variants `Usb` and `Ble`.

The ordinary host events update them, as LEDs do today. *Claude's
call:* `host.bonded` reflects the bond store at the start of a run and
each `bonded`/`forgotten` change, given as host events `bonded p` and
`forgotten p`.

*Reading:* an indicator can show the selected profile
(`bind Ble2 = host.profile == 2;`), or whether the keyboard is
connected at all.

*Consequences:*
- A scenario can write connections in a timeline, for example
  `at 0 { connected ble; profile 1 }`, so behaviors that react to them
  are testable on `Virtual`.
- Rule 4.21's "connection is not reported" sentence is replaced. Its
  delivery half (the current reports on connecting) stays.

### 7.3 Choosing where reports go (new rule) — D4

Exactly one connection is the **output** at any time, or none.

**The default is automatic.** The output is the first connection in the
declared list that is connected. With `[usb(), ble(…)]`:
- plugging into a computer moves the output to USB;
- unplugging moves it back to BLE.

**`select_output(c)` overrides the default.** It fixes the output on
*c*, whether connected or not, until `select_output(Auto)`.

**Switching is an output event**, ordered with the report changes of
its timestamp (ch. 3). When the output changes from *a* to *b*:
1. The report changes before the switch are delivered to *a*, as Rule
   4.20 says.
2. *a*, if it is still connected, receives an empty keyboard report and
   then an empty consumer report.
3. *b* receives the current reports, as when a host connects (Rule
   4.21).

Selecting another profile is a switch of the same kind: the old
profile's host is disconnected after its empty reports.

*Consequences:* a key held across a switch is released on the old host
and pressed on the new one, never stuck. The committed output, and so
every behavior, is the same whatever the output; only delivery
differs.

### 7.4 Actions (ch. 6) — D8

Built-in actions, which coerce to `Behavior` like `reset()`:
- `select_output(c)`, with `c` one of `Usb`, `Ble`, `Auto`;
- `select_profile(p)`, `next_profile()`, `previous_profile()`;
- `forget_profile(p)` and `forget_all_profiles()`.

Unlike `bootloader()` and `reset()`, these do not end the code: each
outputs an output event and the behavior goes on.

- **Selecting an out-of-range profile.** A constant `p` out of range is
  a static error. A computed one out of range outputs nothing; the
  rule says so.
- **What forgetting does.** It deletes the bond, disconnects that
  profile's host if connected, and, if the profile is selected,
  advertises it for pairing (§10).

**Effect kind (D8):** a new kind, `connection`: "selecting the output
or a profile, or forgetting a bond". Rule 6.1's table gains a row, and
Rule 6.1's *Consequences* already say a new kind changes no existing
program.

### 7.5 Delivery over a wireless connection (Rules 4.20, 4.22, 4.23)

- **Rule 4.20.** *L_out* depends on the connection. For BLE, the
  compiler states it with the declared `interval` (the most the
  keyboard asks for). The rule gains: "a wireless host may choose a
  longer interval than the keyboard asks for; the bound then holds with
  the interval the host chose".
- **Rule 4.22, capacity.** A BLE connection's reports must fit one
  notification. Unlimited capacity is a bitmap report of 29 bytes,
  which needs an ATT MTU of at least 32; Bluetooth's default MTU is 23.
  - The rule gains: "while a wireless connection cannot carry the
    report of the declared capacity, its capacity is six host keys", as
    for the boot protocol.
  - The capacity's change starts delivery over, as a protocol change
    does.
  - *Claude's call:* the engine asks for an MTU of 64 at once. The
    hosts in §11 are expected to agree, which bring-up records.
- **Rule 4.23, rate.** *R* is the slowest declared connection's. For
  BLE it is the notifications per connection event (an engine
  constant, §9) over `interval`. Rule 7.23's warning uses that *R*.

### 7.6 What each chapter gains (summary for B1)

| chapter | change |
|---|---|
| 3 | Rule 3.4: the new host events; the *Claude's calls* note on wireless connection events is settled. |
| 4 | Rule 4.21: connection events replace "connection is not reported". Rules 4.20, 4.22, 4.23: as §7.5. New rules after 4.25: host connections and profiles (§7.1), the output (§7.3). Open questions: "Wireless host connections, with their connection events and profiles" is settled. |
| 6 | Rule 6.1: the `connection` kind. A new rule after 6.13 for the actions. Open questions: "state that persists across runs" is answered for bonds and the selected profile; clearing them is `forget_…`. |
| 7 | Rule 7.24: the build report shows *R* and *L_out* per connection. |
| 10 | Rule 10.10: an MCU description says whether it has a radio; a board may declare `radio: none`, and the word `battery:` (§12.2). |
| 11 | Rule 11.20: `host:` takes a list, and `ble(…)` with its settings. The new actions and host events in the grammar of timelines. |

### 7.7 How `jobo build` refuses BLE

Two levels, as for matrices today:
- **Language (all implementations).** A `ble(…)` host on a board whose
  MCU has no radio, or that declares `radio: none`, is an error of
  ch. 4. `jobo check` reports it too.
- **Engine (this implementation).** Until an engine supports BLE,
  `jobo build` refuses a BLE program with `device_cannot`
  (`DeviceLimit::Wireless`), naming the engine, while `jobo check`
  accepts it. The engine's descriptor gains two words, so the check
  follows the engine and not the compiler's version:
  - whether the engine has BLE;
  - how many profiles it stores.

  A program declaring more profiles than the engine stores is refused,
  with the counts, like a pool.

## 8. Delivery over BLE

### 8.1 Latency

- **The connection interval.** The host sets the connection interval
  within what the keyboard asks for. Common hosts give HID devices
  between 7.5 ms (the least BLE allows before Bluetooth 6.0's shorter
  intervals) and 15 ms; bring-up records what each host gives (§11).
- **Peripheral latency.** The keyboard may skip up to *n* connection
  events while it has nothing to send, which saves power. It does not
  delay a report: the keyboard can send at the next event after a
  report is ready. So a report waits at most one interval, plus the
  radio's turnaround.
- **What *L_out* becomes.** The scan's *L*, plus one interval, plus
  processing. With a 15 ms interval, under 17 ms; with 7.5 ms, under
  10 ms. The build report states it (§7.5).
- **Asking for the interval.** *Claude's call:* the keyboard asks for
  7.5 ms to `interval` with a peripheral latency of 30 events, and asks
  again after the host's first choice if that is outside the range.
  The range and latency are engine constants, tuned in B4 for power.

### 8.2 Backpressure and the backlog

Today the main loop calls `Keyboard::poll` while the USB channel
`REPORTS` (4 slots) has room; what stays in `jobo-delivery`'s backlog
waits (Rule 4.23). BLE uses the same mechanism unchanged:
- The BLE task takes a report from the channel and awaits
  `notify(…)`.
- `notify` waits while the controller's transmit buffers are full (3
  per connection in the measured setup).
- The channel fills, `poll` stops, and the backlog holds the rest.

No report is merged or dropped. The notification is sent even when its
value equals the characteristic's stored one, so Rule 4.20's "each as a
separate delivered report" holds.

**The output seam (`output.rs`).** The main loop does not know about
transports. It hands reports to "the output", which forwards them to
the active connection's task. `jobo-delivery` gains:
- the switch of §7.3: an output event, handled like `bootloader`'s
  "wait until every earlier report has gone", then the empty reports
  for the old connection, then a restart for the new one;
- per-connection settings: capacity, the minimum interval, remote
  wakeup (USB only).

`jobo-device`'s `UsbEvent` becomes a `HostEvent` of the engine with a
connection tag. These are host-tested like today's `Bus`.

**Rate.** The SDC sends several notifications per connection event,
limited by the event length the engine configures. With three per event
and a 15 ms interval, *R* is 200 report changes per second, against
1000 over USB. Human typing stays far below either. Rule 7.23's warning
then catches loops that tap faster than every 10 ms, which is the
warning working as intended.

### 8.3 The boot protocol over HOGP

HOGP offers the boot protocol through:
- the Protocol Mode characteristic (`0x2A4E`);
- the Boot Keyboard Input (`0x2A22`) and Output (`0x2A32`) Report
  characteristics.

A write to Protocol Mode is Rule 4.22's protocol event, with the same
restart as USB's `SET_PROTOCOL`. A connection starts in the report
protocol, which HOGP and Rule 4.22 agree on. Boot reports go out on
`0x2A22`, in the same 8-byte format as USB's.

*Recommendation:* support it, as USB does. It costs two characteristics,
and leaving it out would make the connection's behavior differ from
Rule 4.22. Hosts rarely use it over BLE, so bring-up tests it by hand
(§11, check 10).

### 8.4 Host LEDs

The host writes the LED output report to the keyboard's Output Report
characteristic, or to the boot output report. Both become
`led l on/off` host events through `jobo-hid`'s `decode_leds`, as on
USB. Only the output connection's LEDs reach the program. *Claude's
call:* on a switch, the new connection's last written LED byte is
delivered as host events, so `host.caps_lock` follows the host the
keys go to.

## 9. Security and pairing — D5

### 9.1 Alternatives

**(a) LE Secure Connections, "Just Works", bonding.** No code to enter.
The ECDH key exchange protects against eavesdropping, including on the
pairing itself. Just Works does not protect against an active
man-in-the-middle at the moment of pairing.

**(b) Passkey entry on the keyboard.** The host shows six digits and the
user types them on the keyboard. This protects against a
man-in-the-middle. But while pairing, the keys must type digits
instead of doing what the program says. That is a mode outside the
program's meaning, needs the program's keys to map to digits, and
breaks on keyboards without number keys.

**(c) Legacy pairing allowed**, for hosts without LE Secure Connections.
Weak: the key can be recovered from a recording of the pairing. Every
host of the last decade supports LE Secure Connections.

### 9.2 Recommendation

**(a)**, with Secure Connections only (legacy pairing refused) and no
passkey. A keyboard's keystrokes include passwords, so (b) is worth
offering later as a `ble(pairing: passkey)` setting. Its design, which
keys type digits, belongs to the language and is not needed for a
first milestone.

### 9.3 Pairing, step by step

- **An unbonded profile advertises openly.** When the selected profile
  has no bond, the keyboard advertises as connectable and discoverable,
  and accepts pairing.
- **A bonded profile advertises to its host only.** It uses the
  filter-accept list, so another host cannot pair with it by accident.
- **No pairing mode.** Pairing a new host is "select an empty profile",
  or "forget this profile".
- **Each profile is a separate device.** Each profile has its own
  static random address, derived from the chip's device address and the
  profile number, so hosts see one device per profile. The address
  stays the same across runs and flashing, so bonds survive them.
- **The name.** *Claude's call:* the name advertised is `name`, with
  " 2", " 3", … appended for profiles after the first, so a host's list
  tells them apart.
- **No privacy yet.** Resolvable private addresses come later. Static
  addresses let a keyboard be recognized by its address, as most
  keyboards can be today.

### 9.4 What a user sees

- **First pairing.** The keyboard appears in the computer's Bluetooth
  settings as "Jobo keyboard" (or the declared name). Clicking
  Connect pairs it, with no code to enter, and it types.
- **After a restart.** After a restart of either side, it reconnects by
  itself.
- **Clearing.** A key bound to `forget_profile(1)` removes the pairing.
  The computer must also forget the keyboard (its Bluetooth settings),
  since the computer keeps its half of the bond. The keyboard then
  appears as new again.

## 10. Bond storage

- **Where.** *Claude's call, to confirm in B2:* the bootloader's user
  data region, `0xED000`–`0xF4000` (28 KiB), which `engine.md` leaves
  alone today. The Adafruit bootloader reserves it for the
  application's data. B2's plan confirms that from the bootloader's
  documentation and its MIT-licensed source.
  - Copying a UF2 writes only the engine's and the bytecode's blocks,
    so bonds survive flashing.
  - The alternative is to take pages from the end of the engine's
    region, which also survive.
- **What.** Each bond needs about 60 bytes:
  - the long-term key;
  - the peer's identity address and resolving key;
  - the security level.

  The store also holds the selected profile and the output override.
  `jobo-bond` writes records with a format version and a checksum into
  two pages used in turn. An unknown version or a bad checksum reads as
  "no bonds", and the diagnostics say so.
- **Wear.** Writes happen on pairing, forgetting and selecting, which
  is rare.

## 11. Testing

### 11.1 On the host

- **The language:** sema's checks (radio, profiles, constant
  out-of-range, effect kind), the lowering, the bytecode's host
  settings, `jobo build`'s refusal (`DeviceLimit::Wireless`) and the
  descriptor's new words.
- **Conformance vectors** on `Virtual`: connection events, host state,
  the actions and the switch of §7.3 with held keys. The test vectors
  that Rules 4.21 and 4.22 already have keep passing.
- **`jobo-delivery`:**
  - switching outputs (old host's empty reports, then the restart);
  - per-connection capacity;
  - the MTU fallback;
  - backpressure with a slow sink.
- **`jobo-hid`:** the report map with report IDs, report references,
  and boot reports, against HID 1.11 and HOGP 1.0.
- **`jobo-bond`:** the record format, the checksum, the page rotation,
  and a torn write (the page erased, the record half written).
- **`jobo-device`:** the profile and output state machines, as `Bus` is
  tested today.
- **Later:** TrouBLE runs on Linux over an HCI socket, so the GATT code
  in `jobo-engine` could run on a development machine against BlueZ,
  with a USB Bluetooth adapter or the kernel's virtual HCI. This fits
  [#117](https://github.com/yudai-nkt/jobo/issues/117) (an engine for
  the development machine) and is not in B2.

### 11.2 On hardware

The owner's spare bare XIAO nRF52840, with keys on wires to its pads as
at the first bring-up. Hosts:
- **macOS:** System Settings › Bluetooth.
- **Linux:** BlueZ: `bluetoothctl` for pairing, `btmon` to record the
  link (pairing method, MTU, connection interval, notifications),
  `evtest` or `libinput debug-events` to see keys.

A new `bring-up-ble.md`, recorded like `bring-up.md` (each check's
result at its end).

**Part A (plan B2):**
1. **Start.** Flash a program with `host: [usb(), ble(profiles: 1)]`.
   The diagnostics say `running` and `ble: profile 1, not bonded,
   advertising`.
2. **Pair from Linux.** In `bluetoothctl`: `scan on`, `pair <addr>`,
   `trust`, `connect`. `btmon` shows LE Secure Connections with Just
   Works, the MTU exchange (record it) and the connection interval
   (record it). The diagnostics say `bonded, connected`.
3. **Type over BLE.** Power the XIAO from a USB charger, which gives no
   USB host. Keys and consumer controls type on the Linux host.
4. **Caps Lock.** Caps Lock from the host lights the indicator.
5. **Reconnect.** Power-cycle the XIAO: it reconnects without pairing.
   Restart the host's Bluetooth: it reconnects. Reflash the same UF2: it
   reconnects, so the bond survived.
6. **macOS.** Pair, type, and record the interval and MTU from the
   diagnostics line.
7. **USB and BLE.**
   - Connected over BLE, plug the XIAO into the Linux host by USB. The
     output moves to USB, and the key viewer on the BLE side shows no
     key held.
   - Hold a key, then unplug USB. The key is released on the USB side,
     and pressed and then released on the BLE side, on release.
8. **Forget.** A key bound to `forget_profile(1)`: the link drops, the
   keyboard advertises as new, and re-pairing works after the host
   forgets it.
9. **Bursts.** A macro of 100 taps types all 100, in order, over BLE
   (Rule 4.20). The diagnostics show no overflow.
10. **Boot protocol (optional).** With `bluetoothctl`'s `gatt` menu,
    write 0 to Protocol Mode. Keys then notify on `0x2A22` in the
    8-byte format (`btmon`).
11. **`reset` and `bootloader`.** `reset`: the keyboard reconnects over
    BLE. `bootloader`: the UF2 drive appears (with USB).
12. **The stack.** Run `deep.jobo` (`bring-up.md`, check 5) while
    connected over BLE and typing. Interrupts of MPSL nest on top of the
    deepest nesting, so the stack line must stay under the reserve. The
    `depth` of 491 stands only if it does; otherwise `depth` is
    re-measured with BLE active.
13. **A panic.** As `bring-up.md`, with BLE connected: the status after
    the reset, then reconnection after unplugging.

**Part B (plan B3):**
- **Profiles:** pair three profiles with Linux, macOS and a phone;
  switch with `next_profile()` while a key is held, and check that no
  key is stuck; check that an indicator follows `host.profile`.
- **Battery:** the level shows in macOS's Bluetooth menu and
  `bluetoothctl info` ("Battery Percentage"), and is compared with
  VBAT measured by a multimeter.

**Part C (plan B4):** idle current and deep sleep, measured with a USB
power meter or a current meter on the battery lead; wake on a key.

## 12. Power and battery

### 12.1 Power (plan B4)

Today the main loop wakes every 1 ms whatever happens. On a battery
that dominates the current, which is not measured yet (Part C).

- **Idle scanning (Rule 4.17).**
  - **The trigger.** When no switch is active and no timer is due
    sooner, the loop stops its ticker.
  - **The wait.** It waits for a `GPIOTE` PORT event (the direct pins'
    sense) or the next timer. A direct-pin wiring wakes by interrupt,
    so Rule 4.17's precision holds; the compiler shows *P_idle* = *P*.
  - **The power setting.** The hardware layer's power setting turns
    this on; it is already in the specification.
  - **Matrices** join with MX §5.4: every drive line low, and a sense
    on the read lines.
- **Deep sleep (Rule 4.18).** System OFF, with the direct pins set to
  wake on their pressed level (`DETECT`). Waking resets the MCU, so a
  new run starts, as the rule says. The radio reconnects to the
  selected profile's host.
- **What scanning versus sleeping means for matrices** (MX's question):
  - With a matrix and no interrupt wake, idle scanning has to keep
    polling at *P_idle*, which costs power and loses Rule 4.17's
    precision.
  - Battery keyboards with matrices should therefore wait for MX §5.4.
    B4 states it in the build report, through *P_idle*.

### 12.2 Battery (plan B3)

The XIAO nRF52840 measures its battery through a divider:
- the divider's input is `P0_31` (AIN7);
- it is enabled by driving `P0_14` low;
- Seeed's wiki gives about 1/3 at the ADC: 1 MΩ over 510 kΩ.

The board declaration already reserves `P0_13`, `P0_14`, `P0_17` and
`P0_31`. Seeed's wiki warns that `P0_14` driven high can put nearly the
battery's voltage on `P0_31`. *Claude's call, to confirm against Seeed's
schematic in B3's plan:* the engine drives `P0_14` low from start-up
and keeps it low. That costs about 3 µA through the divider, and never
risks the pin.

**How a board says it.** A board names its battery circuit with a word
of a closed vocabulary, like `bootloader:` (Rule 10.10):
`battery: power.xiao_nrf52840;`, from a new module `intrinsic.power`.
The word means "this divider on these pins, this ratio, this enable
pin". It changes the firmware, not the program's meaning, so it is a
board fact of the implementation. A board without the word has no
Battery Service.

**The level.**
- **Sampling.** `SAADC` with the internal reference, a few samples
  averaged, every 60 s and when a host connects.
- **Conversion.** Volts to percent through a piecewise-linear curve
  for a lithium-polymer cell, 3.0 V (0 %) to 4.2 V (100 %).
- **Notification.** It is notified on the Battery Level characteristic
  when the percent changes.
- **Charging.** While charging (USB powered), the level reads high.
  Showing the charge state (`P0_17`) is later.

Reading the battery level in behaviors (for an indicator, say) is not
proposed: it would be a new kind of host state that is not a host's.
It is noted for later.

## 13. Risks and what is not verified

- **Not run on hardware.** Nothing here has run on hardware. The sizes
  are from builds; whether USB's VBUS detection and MPSL share
  `CLOCK_POWER` correctly, and whether interrupt forwarding through the
  MBR and the SoftDevice is fast enough for MPSL, are B2's checks 1–3.
- **MPSL and the high-frequency clock.** MPSL owns the high-frequency
  clock. If holding the `Hfclk` guard does not keep USB working, the
  engine would need MPSL's clock API for USB's start and stop events.
  That is solvable, but it is code in the engine that B2's plan must
  look at first.
- **The low-frequency clock.** It is the RC oscillator, as today, with
  MPSL's calibration. Whether the XIAO has a 32.768 kHz crystal is to be
  confirmed against Seeed's schematic; a crystal would save a little
  power and is a one-line change.
- **RAM margin.** The stack stays 9,464 bytes above the 96 KiB the
  `depth` is measured against (§4.2), and MPSL's interrupts nest on the
  same stack. Larger BLE buffers, more profiles connected at once, or
  pools that grow, eat this margin. `memory.x`'s assertion catches it
  at build time, and check 12 at bring-up.
- **TrouBLE's maturity.** Version 0.8, with breaking changes between
  minor versions. Each Embassy upgrade moves TrouBLE, `nrf-sdc` and
  `bt-hci` together. Pinning in `Cargo.lock` and the bring-up checks
  contain it.
- **Qualification.** The SoftDevice Controller is qualified by the
  Bluetooth SIG; TrouBLE is not. This does not matter for the owner's
  devices. A product sold with Jobo's engine would need its own
  qualification listing, which is the seller's concern. It is
  documented, not designed.
- **The MTU.** The hosts in §11 are expected to raise the ATT MTU above
  32. If one does not, the fallback of §7.5 gives six-key rollover on
  that host. Bring-up records each host's MTU.
- **Facts not read from primary sources.** These come from secondary
  sources (Seeed's wiki and forum threads), not the schematic:
  - the XIAO's battery divider values and `P0_14`'s safe state;
  - which S140 version other boards keep.

  The plans that use them read the primary documents first.
- **Licensing duty.** Distributing a firmware UF2 means reproducing
  Nordic's notice (§4.3, clause 2). Jobo's releases must ship the text.
  The engine's diagnostics could also print it on request, so that a
  UF2 passed around alone still points to it (D2).

## 14. Plans, written one at a time after approval

| # | Plan | After | Needs hardware |
|---|---|---|---|
| B1 | The language and the host side. The specification commit (§7.6). Then: sema (the radio capability, `ble(…)`, profiles, the `connection` effect kind, the actions, host events and host state, scenario timeline nodes), the bytecode's host settings, `jobo-delivery`'s outputs, the MTU fallback and per-connection settings, `jobo-hid` (from `jobo-usb`) with HOGP's report map, `jobo-bond`, `jobo-device`'s state machines, conformance vectors, `DeviceLimit::Wireless` and the descriptor's words. | — (parallel with M1 and R1) | no |
| B2 | BLE in the nRF52840 engine: `nrf-sdc`, `nrf-mpsl`, `trouble-host`; `deny.toml` (D2) and `libclang` in CI; HOGP with boot protocol, the Device Information Service, one profile, bonds in flash, the output seam and USB alongside, status lines; `engine.md`; bring-up Part A. | B1, R2 (recommended; see below) | the spare XIAO nRF52840 |
| B3 | Several profiles and switching; the Battery Service and `intrinsic.power` with the XIAO's word; bring-up Part B. | B2 | the spare XIAO nRF52840, a LiPo cell |
| B4 | Power: idle scanning (Rule 4.17) on direct pins, deep sleep (Rule 4.18), connection parameters tuned; bring-up Part C. | B3 (and MX §5.4 for matrices) | as B3, a current meter |

**Combined order (D10 (a), recommended):**

**M1 ‖ R1 ‖ B1 → M2 → R2 → (R3 → R4a → R4b → R4c → K) ‖ (B2 → B3 → B4)**

- **B1** touches sema's `device.rs` (as M2 and R1 do), `jobo-delivery`
  and the specification. Whichever lands later rebases, as MX §10 says
  for M2 and R1.
- **After R2,** the R track works in `jobo-engine-rp2040` and the B
  track in `jobo-engine-nrf52840` and the library's `ble.rs` and
  `output.rs`. They overlap only in the library's main loop, which B2
  touches for the output seam; whichever lands second rebases.
- **Hardware.** The spare XIAO serves M2, R2's check and the B plans in
  turn; the R4 plans use other boards.

**If BLE goes first (D10 (b)):** **B1 → B2 → M2 → R2 → …**
- B2 needs nothing from R2 (§6.2). It writes `ble.rs`, `output.rs` and
  `radio.rs` into today's engine crate, laid out for the split, and R2
  moves them whole.
- R2's plan must then carry the output seam into the library's generic
  main loop, and the BLE task into the nRF52840 binary's task wrappers.
  That is a little more for R2, not rework.
- B3 and B4 may run before or after the R track.

## 15. Owner decides

Each item: the alternatives, the recommendation and why, and what a
user sees.

- **D1. The BLE stack (§5).**
  - **Alternatives:**
    - (a) Nordic's SoftDevice Controller and MPSL linked in, TrouBLE
      as the host;
    - (b) `nrf-softdevice` on the S140 in flash;
    - (c) both.
  - **Recommended: (a).** Its crates.io versions match the engine's
    Embassy. It works whatever SoftDevice the bootloader keeps. Its
    host can be read, fixed and shared with other radios. Its cost
    fits: +153 KB code, +16 KB RAM, measured.
  - (b) is 12 KB instead of 153 KB, but needs a git dependency, RAM
    known only at run time, and S140 v7, and it hides the host.
  - *User sees:* the same keyboard; a UF2 about twice as large.
- **D2. Nordic's license in `deny.toml` (§4.3).**
  - **Alternatives:**
    - (a) clarify both `-sys` crates as `LicenseRef-Nordic-5-Clause`
      and allow it for those two crates only (tested: passes);
    - (b) allow the license globally;
    - (c) no blob, which rules out D1 (a) and (b) alike.
  - **Recommended: (a).** The license is not copyleft, so the clean
    room's reason does not apply, and a per-crate exception keeps every
    other dependency under the permissive list. It comes with a duty:
    Jobo's releases ship Nordic's notice, since a UF2 is a binary
    redistribution.
  - *User sees:* a third-party notice file beside the engines.
- **D3. What the first milestone holds (§2).**
  - **Alternatives:**
    - (a) B2: HOGP keyboard and consumer with the boot protocol, Device
      Information, one bonded profile and forgetting, USB alongside with
      automatic output; then B3: profiles and battery; then B4: power;
    - (b) profiles in the first milestone too;
    - (c) battery before profiles.
  - **Recommended: (a).** One profile proves pairing, bonds,
    delivery and the output seam, each of which profiles build on. Power
    last, because its gains are measured against a working link.
  - *User sees:* after B2, a keyboard that pairs with one computer
    and types over USB or BLE; after B3, several computers and a battery
    level; after B4, days rather than hours on a battery.
- **D4. Choosing the output (§7.3).**
  - **Alternatives:**
    - (a) automatic by the declared list's order, with
      `select_output(…)` to override;
    - (b) explicit only: plugging in USB changes nothing until an
      action;
    - (c) both outputs at once.
  - **Recommended: (a).** Plugging into a computer then does what one
    expects, and the override covers charging from a computer while
    typing on another over BLE. (c) types every key on two computers.
  - *User sees:* with `host: [usb(), ble(…)]`, plugging in moves
    typing to the cable, unplugging moves it back; a key can pin it.
- **D5. Pairing (§9).**
  - **Alternatives:**
    - (a) LE Secure Connections "Just Works" with bonding, Secure
      Connections only;
    - (b) a passkey typed on the keyboard;
    - (c) legacy pairing allowed too.
  - **Recommended: (a).** It needs no mode outside the program's
    meaning, and it protects against eavesdropping. Not against an
    active attacker during the pairing moment, which (b) would close
    later as a setting.
  - *User sees:* Connect in the computer's Bluetooth settings, and it
    types; no code to enter.
- **D6. How a program declares connections (§7.1).**
  - **Alternatives:**
    - (a) `host:` takes an ordered list, `host: [usb(), ble(profiles:
      3)]`, whose order is also D4's preference;
    - (b) a separate `wireless: ble(…);` beside `host: usb();`;
    - (c) one connection per program, USB or BLE.
  - **Recommended: (a).** One place lists every way to the host, and
    the order carries meaning that would otherwise need another
    setting. `host: usb();` stays valid unchanged.
  - *User sees:* one line in the hardware declaration.
- **D7. Whether behaviors see connections (§7.2).**
  - **Alternatives:**
    - (a) host events (`connected`, `disconnected`, `profile`,
      `output`, `bonded`, `forgotten`) that update host state, as LED
      events do;
    - (b) host state only, no events;
    - (c) nothing (Rule 4.21 as today).
  - **Recommended: (a).** It follows Rule 4.24's pattern, makes
    connections testable in scenarios, and lets indicators show the
    profile.
  - *User sees:* `bind Ble2 = host.profile == 2;` lights an LED on
    profile 2.
- **D8. The effect kind of the new actions (§7.4).**
  - **Alternatives:**
    - (a) a new kind, `connection`;
    - (b) under `system` with `bootloader` and `reset`.
  - **Recommended: (a).** These actions do not end the run, unlike
    `system`'s, and a behavior's type then says it may move the
    keyboard to another computer.
  - *User sees:* `connection` in effect lists of behaviors that switch
    profiles.
- **D9. Diagnostics without USB.**
  - **Alternatives:**
    - (a) nothing over BLE: the USB diagnostics gain BLE lines (state,
      profile, bonded, interval, MTU, address) and are read by plugging
      in;
    - (b) a vendor GATT service carrying the same lines, readable with
      `bluetoothctl` or a phone app, in B3;
    - (c) blink an indicator.
  - **Recommended: (a) now, (b) as an issue for later.** The XIAO is
    always one cable away from USB diagnostics, and plugging in does not
    disturb the BLE link: with D4 (a) the output moves, the link stays.
  - *User sees:* `ble: profile 1 of 3, bonded, connected, interval
    15 ms, MTU 247` in the terminal.
- **D10. Plan order (§14).**
  - **Alternatives:**
    - (a) B2 after R2, the B and R tracks in parallel after R2;
    - (b) BLE first: B1 → B2 before M2 and R2.
  - **Recommended: (a)**, unless BLE is wanted sooner. (b) works, since
    BLE needs nothing from R2, at the price of R2 carrying BLE's seam
    into the library.
  - *User sees:* only when BLE arrives.

## 16. Claude's calls (listed for review)

- **Engine layout.** The HOGP and GATT code in `jobo-engine`, generic
  over `bt_hci::Controller`. MPSL, SDC, flash and battery in
  `jobo-engine-nrf52840`. Host-testable parts in `crates/embedded/`:
  `jobo-hid`, `jobo-bond`, `jobo-delivery`, `jobo-device` (§6.1).
- **Procedural macros.** TrouBLE's `#[gatt_server]` and
  `#[gatt_service]` in the engine (§6.1).
- **Interrupt priorities.** `embassy-nrf`'s interrupts at priority 2 or
  lower, below MPSL's (§6.3).
- **No new `unsafe`.** The bond store's address is a constant, checked
  by `memory.x` (§6.4).
- **Radio failures.** A radio that fails to start is a status. An MPSL
  assertion gets its own marker and status instead of the panic status
  (§6.5).
- **The `Virtual` MCU** gets a radio, so test vectors can use
  connections (§7.1).
- **Profiles.** Numbered from 1. `host.profile` is an `Int`. A constant
  out of range is a static error; a computed one does nothing (§7.4).
- **`host.bonded(p)`.** Given with `bonded` and `forgotten` host events
  (§7.2).
- **The selected profile persists across runs.** It enters each run as
  a host event at timestamp 0 (§7.1).
- **The MTU.** The engine asks for 64 at once; below 32, the capacity
  falls back to six keys, as for the boot protocol (§7.5).
- **Connection parameters.** The keyboard asks for 7.5 ms to `interval`
  with a peripheral latency of 30 (§8.1).
- **LEDs follow the output.** On a switch, the new host's last LED byte
  becomes host events (§8.4).
- **Addresses and names.** One static random address per profile,
  derived from the chip's address. The name carries the profile number
  after the first. No resolvable private addresses yet (§9.3).
- **One connection at a time.** Only the selected profile connects
  (`peripheral_count(1)`). Keeping every bonded host connected for
  instant switching costs RAM per connection and power, so it is left
  for later.
- **Bonds in the bootloader's user data region**, to be confirmed in B2
  (§10).
- **`P0_14` driven low from start-up**, to be confirmed against Seeed's
  schematic (§12.2).
- **Battery.** The battery circuit is a board word in `intrinsic.power`.
  The level is sampled every 60 s, with a LiPo curve from 3.0 V to
  4.2 V (§12.2).
- **The boot protocol over HOGP is supported** (§8.3).

## 17. Issues

- **Touched:**
  - [#94](https://github.com/yudai-nkt/jobo/issues/94): the
    interpreter's cost is measured with the radio active too;
  - [#117](https://github.com/yudai-nkt/jobo/issues/117): TrouBLE over
    HCI on the development machine;
  - [#119](https://github.com/yudai-nkt/jobo/issues/119): the PnP ID's
    vendor and product IDs follow USB's;
  - [#122](https://github.com/yudai-nkt/jobo/issues/122): `.data`'s
    flash copy grows a little;
  - [#130](https://github.com/yudai-nkt/jobo/issues/130): unchanged;
  - [#143](https://github.com/yudai-nkt/jobo/issues/143): the MPSL
    marker is a second kind of "which failure".
- **To open after approval:**
  - a diagnostics GATT service (D9 (b));
  - passkey pairing (D5 (b));
  - resolvable private addresses;
  - battery level and charge state for behaviors;
  - split keyboards over BLE;
  - keeping several hosts connected at once.
