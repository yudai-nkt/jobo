# MVP scope

This document plans where the implementation of Jobo starts. It is not
part of the language specification in `docs/spec/`: it adds no rule and
changes the meaning of no program. The first implementation leaves out
whatever is not listed here, and rejects programs that use it
(Rule 6.26).

## Target

A small macropad, connected over USB only:

- a handful of key switches wired one per pin (direct pin, no diodes);
- one rotary encoder, usually with a push switch (which is just another
  direct-pin key);
- optionally an extra switch and a few LEDs, used as indicators of host
  state such as Caps Lock (indicators of layers come with the layer
  group below);
- a controller board with an RP2040-class MCU. The chip the first
  implementation supports is picked when implementation starts. What it
  needs is a USB full-speed device port, a bootloader that firmware can
  enter (Rule 5.9), and enough pins for the keys, the encoder and the
  LEDs.

There is no minimum memory figure: the compiler rejects a program that
does not fit the board (Rule 6.27).

Wireless, split keyboards, power saving and pointing devices are not in
the MVP. The language already has room for them.

## Groups

The MVP is built in three steps: the core first, then two groups that
can come in either order. Each group is complete on its own: rules of
one group mention rules of another only to say how the two interact
when both are present, and those clauses apply to nothing while the
other group is missing. Layer-tap keys (a tap-hold key whose hold is a
layer) need both groups.

A test vector belongs to the first step at which every rule on its
"Follows from" line is implemented.

### Core

A fixed keymap of keys and encoder steps to key intents, consumer
controls and the bootloader.

| Chapter | Rules |
|---|---|
| 2 | 2.1–2.5, 2.7–2.9, 2.11–2.16 |
| 3 | 3.1–3.6, 3.8, 3.9, 3.11–3.16, 3.20–3.25 |
| 4 | 4.1–4.5, 4.9, 4.12, 4.14, 4.17, 4.18 |
| 5 | 5.1–5.5, 5.8, 5.9 |
| 6 | 6.1–6.12, 6.13 (function declarations only), 6.14–6.20, 6.26, 6.27 |
| 7 | 7.1–7.5 |
| 8 | 8.1, 8.2 |

Notes:

- Matrices (Rule 3.6) are in the core although the target uses direct
  pins only: they cost little once direct pins work, and most keyboards
  beyond a macropad need them.
- The report capacity of the boot protocol (Rule 3.22) is in the core,
  since any host may choose that protocol, and so is the output backlog
  (Rule 3.23): delivery (Rule 3.20) and the memory bound (Rule 6.27)
  rely on it, and Rule 6.26 lets no rule that gives meaning to a
  program be left out.
- Declaring and calling functions (Rule 6.13, first sentence, with
  Rules 6.10, 6.14 and 6.16) is in the core: base blocks (Rule 7.5) are
  functions. Function types and function values are in the tap-hold
  group.
- Indicators (Rule 3.25) can show only host state until the layer group
  brings shared state.
- Without host-layout constants, a program types a character with its
  host key and, where needed, Shift (`LShift + Semicolon` for `:` on a
  US host).

### Layer group

Shared state, scoped writes and layers.

| Chapter | Rules |
|---|---|
| 2 | 2.6 |
| 5 | 5.7 |
| 7 | 7.6–7.10 |

### Tap-hold group

Deferring, becoming another behavior, function values and the library's
tap-hold behaviors.

| Chapter | Rules |
|---|---|
| 4 | 4.6–4.8, 4.10, 4.11, 4.13 |
| 6 | 6.13 (function types and values) |
| 8 | 8.4–8.7 |

The `us` host-layout constants (Rule 8.3) are added when convenient;
they need nothing beyond the core.

### Not in the MVP

Resident behaviors (Rule 2.10); round-robin matrices, split keyboards,
idle scanning and deep sleep (Rules 3.7, 3.10, 3.17–3.19); claim-change
events and output mappings (Rules 4.15,
4.16); the bootloader of one half or at power-on, and test blocks
(Rules 5.10–5.12); every warning, the build report and warning control
(Rules 5.6, 6.21–6.25, the `unused_layer` warning of 7.10, 7.11), which
Rule 6.26 allows an implementation to leave out (the burst that Rule
6.23 defines still sizes the output backlog); the `jis` host-layout constants, flow tap and key overrides
(Rules 8.3, 8.8, 8.9).

## End-to-end check of the core

The program below uses only the core. Running it on the target and
seeing this timeline is the check that the core works end to end.
Syntax is illustrative, as in the specification.

```
hardware {
  board: SomeBoard
  keys {
    K0 = direct(D2, active: low)
    K1 = direct(D3, active: low)
    K2 = direct(D4, active: low)
    K3 = direct(D5, active: low)
    KE = direct(D8, active: low)      // the encoder's push switch
  }
  encoder E0 = encoder(a: D6, b: D7, resolution: 4)
  indicator CapsInd = led(D9, lit: high)
  layout {
    K0 K1 KE
    K2 K3 _
  }
  debounce { press: eager(5ms), release: eager(5ms) }
  host: usb()
}

bind CapsInd = host.caps_lock

keymap {
  K0     => A
  K1     => LCtrl + C
  K2     => CapsLock
  K3     => bootloader()
  KE     => Mute
  E0.cw  => VolumeUp
  E0.ccw => VolumeDown
}
```

| t (ms) | input              | expected output                |
|-------:|--------------------|--------------------------------|
| 0      | press K0           | kb{A}                          |
| 30     | release K0         | kb{}                           |
| 100    | press K1           | kb{LCtrl, C}                   |
| 130    | release K1         | kb{}                           |
| 200    | step(E0, cw)       | cc{VolumeUp} then cc{}         |
| 250    | step(E0, ccw)      | cc{VolumeDown} then cc{}       |
| 300    | press KE           | cc{Mute}                       |
| 340    | release KE         | cc{}                           |
| 400    | press K2           | kb{CapsLock}                   |
| 405    | led(CapsLock, on)  | ind(CapsInd, on)               |
| 430    | release K2         | kb{}                           |
| 500    | press K3           | bootloader                     |

The times are event timestamps. With eager debounce, they are the
times the switches moved. Follows from: Rules 2.7–2.9, 2.12, 2.14,
2.15, 3.12, 3.15, 3.20, 3.24, 3.25, 5.9, 6.7, 7.1. The compiler also accepts the hardware declaration
(TV 3.1) and finds that the program fits the board (Rule 6.27).

For the layer and tap-hold groups, the checks are the test vectors that
belong to each group by the placement rule above. Some vectors of ch. 7
need both groups, and some need warnings that the MVP leaves out.

## Decisions

These were decided with the owner during the discussion that moved the
MVP out of the specification (December 2026):

- The MVP is a plan for where implementation starts, not part of the
  language. The specification has no MVP tags, sections or chapter.
- Stretch is split into the layer group and the tap-hold group, each
  complete on its own.
- An implementation that leaves out a feature rejects programs that use
  it. Naming the feature is recommended, not required (Rule 6.26). This
  may be tightened once there are users.
- No memory figures: a program that does not fit its board is an error
  (Rule 6.27).
- The specification names no MCU. This document may name one.
- Host-layout constants are not in the core: `us` comes with or after
  the core, and `jis` is outside the MVP, since the owner uses a US host
  layout and a core program can write the host key and Shift itself.
