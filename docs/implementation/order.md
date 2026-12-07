# Implementation order

This document plans the order in which Jobo is implemented. It is not
part of the language specification in `docs/spec/`: it adds no rule and
changes the meaning of no program. While a step is unfinished, the
implementation rejects programs that use what it does not have yet
(Rule 6.26).

## First target

A small input device that the owner already has, used as a prototype,
with data and power over USB only:

- a controller board with an nRF52840-class MCU. Its radio is not used:
  the board talks to the host over its USB full-speed device port and
  is powered from it. It has a bootloader that firmware can enter
  (Rule 5.9);
- a handful of key switches wired one per pin (direct pin, no diodes),
  optionally a rotary encoder and a few LEDs used as indicators;
- any other part on the device, such as a pointing sensor, is left
  unused: its pins are simply not declared, and pointer output is not
  specified yet.

A small macropad with an RP2040-class board fits the same steps, so the
example below uses direct-pin keys and an encoder.

The language bounds the memory a program needs at compile time (Rule
6.27). Whether a program fits the device is found when the firmware is
linked: code and constants too large for the flash, or data too large
for the RAM, are reported by the linker.

## Steps

A test vector can be run once every rule on its "Follows from" line is
implemented.

### Step 1: a fixed keymap

Keys and encoder steps mapped to key intents, consumer controls and the
bootloader, with indicators of host state. This is enough for the
first target.

| Chapter | Rules |
|---|---|
| 2 | 2.1–2.5, 2.7–2.9, 2.11–2.16 |
| 3 | 3.1–3.6, 3.8, 3.9, 3.11–3.16, 3.20–3.25 |
| 4 | 4.1–4.5, 4.9, 4.12, 4.14, 4.17, 4.18 |
| 5 | 5.1–5.5, 5.8, 5.9 |
| 6 | 6.1–6.12, 6.13 (function declarations only), 6.14–6.20, 6.26, 6.27 |
| 7 | 7.1–7.5 |
| 8 | 8.1, 8.2 |
| 10 | 10.1–10.22, for the constructs of this step |

Notes:

- Matrices (Rule 3.6) come in this step although the first target uses
  direct pins only: they cost little once direct pins work, and most
  keyboards beyond a macropad need them.
- The report capacity of the boot protocol (Rule 3.22) comes in this
  step, since any host may choose that protocol, and so does the output
  backlog (Rule 3.23): delivery (Rule 3.20) and the memory bound (Rule
  6.27) rely on it, and Rule 6.26 lets no rule that gives meaning to a
  program be left out.
- Declaring and calling functions (Rule 6.13, first sentence, with
  Rules 6.10, 6.14 and 6.16) comes in this step, because base blocks
  (Rule 7.5) are functions. Function types and function values come
  with tap-hold.
- Until layers come, indicators (Rule 3.25) can show only host state.
- The grammar (ch. 10) is needed from the start, but only for the
  constructs a step has: a construct of a later step can be parsed and
  rejected as left out (Rule 6.26), or not parsed yet.
- Until host-layout constants come, a program types a character with
  its host key and, where needed, Shift (`LShift + Semicolon` for `:` on
  a US host).

The program below uses only this step. Running it on the first target
and seeing this timeline shows that the step works end to end. It is
written in the syntax of ch. 10 of the specification.

```
hardware pad {
  board: SomeBoard;
  keys {
    K0 = direct(D2, active: Low);
    K1 = direct(D3, active: Low);
    K2 = direct(D4, active: Low);
    K3 = direct(D5, active: Low);
    KE = direct(D8, active: Low);       // the encoder's push switch
  };
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);
  indicator CapsInd = led(D9, lit: High);
  layout {
    K0 K1 KE;
    K2 K3 _;
  };
  debounce: debounce(press: eager(5ms), release: eager(5ms));
  host: usb();
}

bind CapsInd = host.caps_lock;

keymap keys {
  K0     => A;
  K1     => LCtrl + C;
  K2     => CapsLock;
  K3     => bootloader();
  KE     => Mute;
  E0.cw  => VolumeUp;
  E0.ccw => VolumeDown;
}

main = Firmware { hardware: pad, keymap: keys };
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
2.15, 3.12, 3.15, 3.20, 3.24, 3.25, 5.9, 6.7, 7.1. The compiler also
accepts the hardware declaration (TV 3.1).

### Steps 2 and 3: layers and tap-hold

Either can come first. Each is complete on its own: a rule of one
mentions a rule of the other only to say how the two interact when both
are present, and such a clause applies to nothing while the other is
missing. Layer-tap keys (a tap-hold key whose hold is a layer) need
both.

**Layers:** shared state, scoped writes and layers.

| Chapter | Rules |
|---|---|
| 2 | 2.6 |
| 5 | 5.7 |
| 7 | 7.6–7.10 (without the `unused_layer` warning) |

**Tap-hold:** deferring, becoming another behavior, function values and
the library's tap-hold behaviors.

| Chapter | Rules |
|---|---|
| 4 | 4.6–4.8, 4.10, 4.11, 4.13 |
| 6 | 6.13 (function types and values) |
| 8 | 8.4–8.7 |

The test vectors of each step are the checks. Some vectors of ch. 7
need both steps, and some need warnings, which come later.

### Later, not yet ordered

The rest is ordered when steps 1–3 are done. Each item needs only
steps 1–3 unless noted.

- The `us` host-layout constants (Rule 8.3). They need only step 1 and
  can come at any time.
- Warnings, the build report and warning control (Rules 5.6, 6.21–6.25,
  the `unused_layer` warning of 7.10, 7.11). Rule 6.26 lets an
  implementation leave them out until then; the burst that Rule 6.23
  defines still sizes the output backlog.
- Resident behaviors and flow tap (Rules 2.10, 8.8).
- Claim-change events, output mappings and key overrides (Rules 4.15,
  4.16, 8.9).
- Test blocks (Rule 5.12).
- Hardware beyond the first target: round-robin matrices, split
  keyboards, idle scanning and deep sleep, and entering the bootloader
  on one half or at power-on (Rules 3.7, 3.10, 3.17–3.19, 5.10, 5.11).
- The `jis` host-layout constants (Rule 8.3).

Wireless and pointing devices are not specified yet; the language
already has room for them.

## Decisions

These were decided with the owner in December 2026, in the discussion
that took the MVP out of the specification:

- What comes first is a plan for implementation, not part of the
  language. The specification has no MVP tags, sections or chapter.
  What matters is the order of the work, not names for its parts.
- Layers and tap-hold are separate steps, each complete on its own.
- An implementation that leaves out a feature rejects programs that use
  it. Naming the feature is recommended, not required (Rule 6.26). This
  may be tightened once there are users.
- Memory is bounded at compile time (Rule 6.27), but whether a program
  fits its device is not a language rule: the linker finds code and
  constants too large for the flash, or data too large for the RAM.
- The specification names no MCU. This document may name one.
- The first target is an nRF52840-class device the owner already has,
  over USB only, with its pointing sensor unused; the RP2040-class
  macropad first proposed fits the same steps.
- Host-layout constants are not needed in step 1: `us` can come at any
  time, and `jis` comes late, since the owner uses a US host layout and
  a program can write the host key and Shift itself.
