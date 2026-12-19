# Implementation order

This document plans the order in which Jobo is implemented. It is not
part of the language specification in `docs/spec/`: it adds no rule and
changes the meaning of no program. While a step is unfinished, the
implementation rejects programs that use what it does not have yet
(Rule 7.26).

## First target

A small input device that the owner already has, used as a prototype,
with data and power over USB only:

- a controller board with an nRF52840-class MCU. Its radio is not used:
  the board talks to the host over its USB full-speed device port and
  is powered from it. It has a bootloader that firmware can enter
  (Rule 6.9);
- a handful of key switches wired one per pin (direct pin, no diodes),
  optionally a rotary encoder and a few LEDs used as indicators;
- any other part on the device, such as a pointing sensor, is left
  unused: its pins are simply not declared, and pointer output is not
  specified yet.

A small macropad with an RP2040-class board fits the same steps, so the
example below uses direct-pin keys and an encoder.

The language bounds the memory a program needs at compile time (Rule
7.27). Whether a program fits the device is found by `jobo build`,
which adds the program's bytecode to a prebuilt engine and checks the
memory the program needs against what the engine reserves; the engine
checks it again at start-up
([milestone 4 design](../superpowers/specs/2026-12-15-milestone-4-device-design.md),
§5.3).

## Steps

A test vector can be run once every rule on its "Follows from" line is
implemented.

### Step 1: a fixed keymap

Keys and encoder steps mapped to key intents, consumer controls and the
bootloader, with indicators of host state. This is enough for the
first target.

| Chapter | Rules |
|---|---|
| 3 | 3.1–3.5, 3.7–3.9, 3.11–3.16 |
| 4 | 4.1–4.6, 4.8, 4.9, 4.11–4.16, 4.20–4.25 |
| 5 | 5.1–5.5, 5.9, 5.12, 5.14, 5.17, 5.18 |
| 6 | 6.1–6.5, 6.8, 6.9 |
| 7 | 7.1–7.12, 7.13 (function declarations only), 7.14–7.20, 7.26, 7.27 |
| 8 | 8.1–8.5 |
| 9 | 9.1, 9.2 |
| 10 | 10.1, 10.3, 10.5, 10.8–10.14, for one entry module with standard-library imports |
| 11 | 11.1–11.22, for the constructs of this step |

Notes:

- Matrices (Rule 4.6) come in this step although the first target uses
  direct pins only: they cost little once direct pins work, and most
  keyboards beyond a macropad need them.
- The report capacity of the boot protocol (Rule 4.22) comes in this
  step, since any host may choose that protocol, and so does the output
  backlog (Rule 4.23): delivery (Rule 4.20) and the memory bound (Rule
  7.27) rely on it, and Rule 7.26 lets no rule that gives meaning to a
  program be left out.
- Declaring and calling functions (Rule 7.13, first sentence, with
  Rules 7.10, 7.14 and 7.16) comes in this step, because base blocks
  (Rule 8.5) are functions. Function types and function values come
  with tap-hold.
- Until layers come, indicators (Rule 4.25) can show only host state.
- The grammar (ch. 11) is needed from the start, but only for the
  constructs a step has: a construct of a later step can be parsed and
  rejected as left out (Rule 7.26), or not parsed yet.
- Until host-layout constants come, a program types a character with
  its host key and, where needed, Shift (`LShift + Semicolon` for `:` on
  a US host).

The program below uses only this step. Running it on the first target
and seeing this timeline shows that the step works end to end. It is
written in the syntax of ch. 11 of the specification.

```
hardware Pad {
  board: VirtualBoard;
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

main = Firmware { hardware: Pad, keymap: keys };
```

| t (ms) | input              | expected output                |
|-------:|--------------------|--------------------------------|
| 0      | press K0           | kb{A}                          |
| 30     | release K0         | kb{}                           |
| 100    | press K1           | kb{LCtrl, C}                   |
| 130    | release K1         | kb{}                           |
| 200    | step(E0, cw)       | cc{VolumeUp}, cc{}             |
| 250    | step(E0, ccw)      | cc{VolumeDown}, cc{}           |
| 300    | press KE           | cc{Mute}                       |
| 340    | release KE         | cc{}                           |
| 400    | press K2           | kb{CapsLock}                   |
| 405    | led(Caps, on)      | ind(CapsInd, on)               |
| 430    | release K2         | kb{}                           |
| 500    | press K3           | bootloader                     |

The times are event timestamps. With eager debounce, they are the
times the switches moved. Follows from: Rules 3.7–3.9, 3.12–3.15,
4.12, 4.15, 4.20, 4.24, 4.25, 5.5, 6.9, 7.7, 8.1, 10.11. The compiler also
accepts the hardware declaration (TV 4.1).

### Steps 2 and 3: layers and tap-hold

Either can come first. Each is complete on its own: a rule of one
mentions a rule of the other only to say how the two interact when both
are present, and such a clause applies to nothing while the other is
missing. Layer-tap keys (a tap-hold key whose hold is a layer) need
both.

**Layers:** shared state, scoped writes and layers.

| Chapter | Rules |
|---|---|
| 3 | 3.6 |
| 6 | 6.7 |
| 8 | 8.6–8.10 (without the `unused_layer` warning) |

**Tap-hold:** deferring, becoming another behavior, function values and
the library's tap-hold behaviors.

| Chapter | Rules |
|---|---|
| 5 | 5.6–5.8, 5.10, 5.11, 5.13 |
| 7 | 7.13 (function types and values) |
| 9 | 9.4–9.7 |

The test vectors of each step are the checks. Some vectors of ch. 8
need both steps, and some need warnings, which come later.

### Later, not yet ordered

The rest is ordered when steps 1–3 are done. Each item needs only
steps 1–3 unless noted.

- The `us` host-layout constants (Rule 9.3). They need only step 1 and
  can come at any time.
- Warnings, the build report and warning control (Rules 6.6, 7.21–7.25,
  the `shadowed_builtin` warning of 7.17, the `unused_layer` warning of
  8.10, 8.11). Rule 7.26 lets an
  implementation leave them out until then; the burst that Rule 7.23
  defines still sizes the output backlog.
- Resident behaviors and flow tap (Rules 3.10, 9.8).
- Claim-change events, output mappings and key overrides (Rules 5.15,
  5.16, 9.9).
- Test blocks and scenarios (Rules 6.12, 6.13, 10.15).
- Programs of several modules and packages: exports, keysets declared
  apart from hardware, extensions and connectors (Rules 10.2, 10.4,
  10.6, 10.7, and the parts of 10.8–10.13 that step 1 left out).
- Hardware beyond the first target: round-robin matrices, split
  keyboards, idle scanning and deep sleep, and entering the bootloader
  on one half or at power-on (Rules 4.7, 4.10, 4.17–4.19, 6.10, 6.11).
- The `jis` host-layout constants (Rule 9.3).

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
  it. Naming the feature is recommended, not required (Rule 7.26). This
  may be tightened once there are users.
- Memory is bounded at compile time (Rule 7.27), but whether a program
  fits its device is not a language rule: the linker finds code and
  constants too large for the flash, or data too large for the RAM.
- The specification names no MCU. This document may name one.
- The first target is an nRF52840-class device the owner already has,
  over USB only, with its pointing sensor unused; the RP2040-class
  macropad first proposed fits the same steps.
- Host-layout constants are not needed in step 1: `us` can come at any
  time, and `jis` comes late, since the owner uses a US host layout and
  a program can write the host key and Shift itself.
- *Claude's calls, in the consistency review of the specification:*
  step 1 lists the rules of ch. 10 that a single entry module needs
  (`main`, the program's keyset, boards, keymap declarations, module
  order, built-in names and imports), and the rest of ch. 10 is a later
  item; the step-1 timeline names every rule it follows from.
