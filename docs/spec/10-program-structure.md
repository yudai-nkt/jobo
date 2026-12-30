# 10. Program structure and modules

## Overview

Earlier chapters described one program as if it were one piece of text:
one hardware declaration, one keymap, some shared state and behaviors.
Real keyboards are organized differently. A person who owns two
keyboards of the same shape wants one keymap for both; a keyboard is
built from a controller board that can be swapped for another of the
same footprint; library code, including the standard library of ch. 9,
lives apart from the programs that use it. This chapter says how a
program is split into modules, how the parts find each other, and how a
firmware is assembled from them.

The design in a few sentences:

- **A file is a module.** A module's name is its file's place in a
  package, a directory of modules. Names cross modules only through
  `export` and `import`, and every import is written in the module that
  uses it, so every name can be resolved from the source files and the
  list of packages the program uses: there is no generated header, and
  editor tools need no build to know what a name means.
- **A firmware has a `main`.** One module, the entry module, holds a
  declaration `main` that names the hardware, the keymap and the build
  settings. A firmware for another keyboard, or with another keymap, is
  another entry module of a few lines; building it means compiling that
  module.
- **What the behavior layer sees of the hardware is a keyset.** A keyset
  declares the names of keys, encoders and indicators, which keys belong
  to which half, and the layouts, but no wiring. A hardware declaration
  implements a keyset by wiring its keys. A keymap written against a
  keyset works with every keyboard that implements it, and a keyset can
  extend another by adding keys, so a keymap for a common shape can be
  shared by a keyboard with a few extra keys.
- **Nothing is in scope by accident.** Without an import, a module sees
  only its own declarations and the language's built-in names; the
  standard library is imported like any other.

```text
  package mine                              keysets and hardware
  ────────────                              ────────────────────
  keysets/ortho.jobo    Ortho3x10_6  ◀── extends ── K38   (keysets/k38.jobo)
                             ▲                       ▲
                        implements              implements
                             │                       │
  keyboards/kb36.jobo       Kb36                    Kb38   (keyboards/kb38.jobo)

  keymaps/shared.jobo   layers, residents, a keymap over Ortho3x10_6

  entries/e38.jobo      main = Firmware { hardware: Kb38, keymap: keys38 };
                        imports Kb38, shared, std.tap_hold, …

  the program of e38 = e38 + every module reachable from it by imports
```

## Concepts

Terms from earlier chapters (hardware declaration, keymap, resident
behavior, indicator binding, output mapping, test block, build setting,
feature, …) are used as defined there.

- **Module** — one source file: an ordered sequence of declarations,
  imports, test blocks and scenarios (Rule 10.1).
- **Package** — a directory whose source files are the package's
  modules, with a package name (Rule 10.2).
- **Dependency** — a package whose modules another package imports
  (Rule 10.2).
- **Import** — a statement naming a module and, optionally, some of its
  exported names, making them usable in the importing module
  (Rule 10.3).
- **Exported** — said of a declaration marked `export`, which other
  modules can import; every other declaration is **private** to its
  module (Rule 10.4).
- **Keyset** — the part of a keyboard the behavior layer sees: names of
  physical keys, encoders and indicators, the halves keys belong to, and
  layouts, without wiring (Rule 10.6).
- **Extension** — a keyset declared as another keyset, its **base**, plus
  further keys, encoders, indicators and layouts (Rule 10.7).
- **Implements** — a hardware declaration implements a keyset when it
  wires exactly that keyset's keys, encoders and indicators (Rule 10.9).
- **Program's keyset** — the keyset that the hardware named by `main`
  implements (Rule 10.8).
- **Program's types** — the types `PhysicalKey`, `InputSource` and
  `Half`, written without a keyset: those of the program's keyset
  (Rule 10.8).
- **Widening** — the coercion of a keyset's key or input source to the
  type of a keyset that extends it, or to the program's type (Rule 10.8).
- **Narrowing pattern** — a pattern `K(x)` that matches an input source
  or physical key belonging to keyset *K* and binds it as a value of
  *K*'s type (Rule 10.8).
- **Entry module** — the module that declares `main`; compiling it
  builds one firmware (Rule 10.11).
- **Program** — an entry module together with every module reachable
  from it by imports (Rule 10.11); a scenario outside an entry module
  runs a program of its own (Rule 10.15).
- **Used declarations** — the declarations a program's `main`, residents,
  bindings and output mappings refer to, directly or through other
  declarations (Rule 10.8).
- **Module order** — the order of a program's modules in which its
  resident behaviors start and its output mappings apply (Rule 10.13).

## Rules

### Rule 10.1: Modules

A module is the content of one source file. Its name is the name of its
package followed by the path of the file within the package, without the
file's extension, with directory separators read as dots (for example,
the file `keymaps/shared.jobo` of the package `mine` is the module
`mine.keymaps.shared`). Every segment of a module name must be a valid
lower name (Rule 11.4). A module consists of imports, which come first,
then declarations, test blocks and scenarios, in the order written; an
import after a declaration, test block or scenario is an **error**. The
order written is the **declaration order** of the module, to which
Rules 3.10 and 5.16 refer.

*Reading:* one file, one module, and the file's location is its name.
There is no declaration inside a file that names its module.

*Consequences:* a tool that sees an import can find the file without
building anything, and moving a file renames its module, which every
import of it must follow. A module cannot be split across files or two
modules put in one; a large module is split into several modules, its
shared parts exported from one of them.

### Rule 10.2: Packages and dependencies

A package is a directory and the source files under it, with a package
name. A program uses its own package, the standard library package
`std` (Rule 10.14) and other packages, its **dependencies**. Which
package each name stands for, and which version of each dependency is
used, is fixed before compilation, in a form this specification does not
prescribe (for example, a package description and a lock file read by
the build tool). That information decides only which source files a
package name refers to; it cannot hold a build setting or anything else
that gives meaning to a program. No package may be named `std` except
the standard library, nor `intrinsic` except the package the
implementation provides (Rule 10.10), and two packages of one program may not have the
same name. An import of a module in a package the program does not use
is an **error**.

*Reading:* a package is a folder of modules with a name; where the
dependencies come from is the build tool's business, but a program's
meaning is entirely in its source files.

*Consequences:* the same source files and the same choice of packages
always give the same program; no step generates source text during a
build. A compiler and an editor tool that read the same package
information resolve every name the same way. Build settings belong in
`main` (Rule 10.11), where the type checker sees them.

### Rule 10.3: Imports

An import has one of two forms:

1. `import P.M`, where *P*`.`*M* is a module name, makes that module's
   exported names usable qualified by the last segment of the module
   name (for example, after `import std.us`, `us.Plus`);
2. `import P.M.{x₁, …, xₙ}` makes the named exported declarations
   usable unqualified, as `x₁`, …, `xₙ`.

A module may import one module in both forms, and with form 2 more than
once, provided no name is listed twice. The first segment of a module
name in an import is a package name. An import of a module that does
not exist, or of a name that the module does not export, is an
**error**. The imports form no cycle: a module that imports itself,
directly or through other modules, is an **error**, reported at every
import that is part of the cycle. An entry module (Rule 10.11) cannot be
imported; doing so is an **error**.

*Reading:* either bring in a module and write `module.name`, or bring in
named declarations and write them as they are. There is no form that
brings in every name of a module at once.

*Consequences:* reading a module, each name used in it comes from its
own declarations, a named import, a qualified module, or the built-in
names (Rule 10.5); its origin is always visible in the file. A library
that adds an exported name never breaks a program, since no import
brings in names it does not list (TV 10.4). Because the imports form no
cycle, the modules of a program can be ordered so that every module
comes after the modules it imports (Rule 10.13), and each module can be
type-checked after them (Rule 7.6).

### Rule 10.4: Exports

A declaration marked `export` is exported; every other declaration is
private to its module. Types, constants, functions, behaviors, shared
state variables, keysets, hardware declarations, boards, connectors,
keymap declarations, and base and layer blocks can be exported. Resident behaviors, indicator
bindings, output mappings, `main`, test blocks and scenarios cannot;
marking them is an **error**. Exporting a type exports its variants or fields;
exporting a keyset exports the names of its keys, encoders, indicators,
halves and layouts.

An exported declaration writes its types: a function or behavior its
parameter and result types and its effect list (Rules 7.6, 7.14), a
constant or shared state variable its type, a keymap declaration or a
base or layer block the types of its parameters (Rules 8.1, 8.5,
8.6). These written types must mention only types
that are built in, exported, or generated from an exported keyset; a
private type in them is an **error**. An export in an entry module is
allowed but has no use, since nothing can import the module. An exported shared
state variable can be read and written by the modules that import it,
with the effects ch. 6 gives any read or write.

*Reading:* nothing leaves a module unless it says `export`, and what
leaves it carries a signature that other modules can read without
looking inside.

*Consequences:* helpers such as the standard library's `tap_some` stay
private (ch. 9). A caller can always name the types of an exported
function's parameters and result (TV 10.9). A layer set declared in a
shared module is exported so that the behaviors of every program using
the module can write it. Residents, bindings and mappings take effect by
being part of a program (Rule 10.13), not by being named.

### Rule 10.5: Names across modules

The names in scope in a module are: its own declarations; the names its
imports make usable (Rule 10.3); the built-in names of the language
(Rule 10.14); and the names of keys, encoders and indicators of the
keysets in scope, under Rules 7.17, 8.2 and 10.8 (layout names are used
only after `grid`, Rule 8.3). A name made usable
by an import that is also declared in the module, and a name made
usable unqualified by two imports, are **errors**, reported at the
import whether or not the name is used. A qualified name `m.x` refers
to the export *x* of the module imported as *m* (form 1 of Rule 10.3).
The qualifier *m* is itself a name in scope: two imports of form 1
whose modules have the same last segment, and a qualifier that is also
declared in the module or made usable by form 2, are **errors**. A name
made usable by an import that is also a key, encoder or indicator name
of a keyset in scope is an **error**. Layout names are not in this
namespace: a layout is named only after `grid` and in a keyset's layout
declarations (Rule 11.4), so a layout and another declaration may share
a name.

A keyset is in scope in a module if the module declares it or imports
it by name (form 2 of Rule 10.3); in the entry module, the program's
keyset (Rule 10.8) is also in scope, under its own name, whether or not
it is imported. A hardware declaration that is also a keyset (Rule 10.9)
is one declaration with one name: importing it brings the keyset into
scope. A keyset imported by form 1 is reached qualified, together with
its names (for example, `keysets.Ortho.L0`, the pattern
`keysets.Ortho(x)`).

The key, encoder and indicator names of a keyset in scope are usable
unqualified, as patterns where Rules 8.2 and 10.8 allow key names and as
expressions, except a name equal to a built-in constant's in a keyset
declared in another module, which is written qualified (Rule 7.17). A name shared by keysets in scope that are related by
extension is one key, encoder or indicator; used as an expression, it
has the type of the keyset the expected type names, if any, and
otherwise of the most extended of them. When two keysets in scope that
are not related by extension have a name in common, an unqualified use
of the name is an **error**, and the use must be qualified
(for example, `KeysetA.K0`).

*Reading:* every name means one thing in a module, and the module itself
says where it comes from. A clash is reported where it is made, not
where it happens to be used.

*Consequences:* a program never changes meaning because an import was
added: an import either adds names that clash, which is reported, or
names that do not. Qualified access never clashes (TV 10.4). A module
that writes key names without importing the keyset that declares them
has an unknown key name (Rule 8.2; TV 10.5). An extension and its base
share their common keys, so both can be in scope without a clash.

### Rule 10.6: Keysets

A keyset declares, by name:

- physical keys;
- encoders;
- indicators;
- optionally, halves, and for each half the keys and encoders that
  belong to it; if halves are declared, every key and encoder belongs to
  exactly one;
- layouts (Rule 4.8).

Keys, encoders and indicators of a keyset share one set of names
(Rule 4.4). A keyset declares no pins, scan methods or other wiring.

Each keyset *K* defines the enumerations `K.PhysicalKey`,
`K.InputSource` and `K.Half` of Rule 7.4 from its keys, encoders and
halves, with variants in the order the keyset declares them (which
matters for Rule 7.11's iteration). If *K* declares halves, `half`
(Rule 7.4) is defined on `K.PhysicalKey`. Its indicators are the ones
a program with this keyset binds (Rule 4.25).

*Reading:* a keyset is the list of what the behavior layer can see and
name — keys, encoder directions, indicators, which side a key is on, and
pictures of the keyboard — with everything electrical left out.

*Consequences:* a keymap, a function over keys (which hand presses each
key, Rule 7.4), an indicator binding and a scenario (Rule 10.15) can be
written against a keyset without any wiring, and they stay valid for
every keyboard that implements it (Rule 10.9). Two keyboards of the same
shape share one keyset; a keyboard with its own shape declares its keyset
inside its hardware declaration (Rule 10.9).

### Rule 10.7: Keyset extensions

A keyset may be declared as an extension of exactly one other keyset,
its base. The extension has every key, encoder, indicator, half and
layout of its base, and the keys, encoders, indicators and layouts it
declares itself; it cannot remove any, and declaring a name its base
already has is an **error**. It declares halves only by assigning its
own keys and encoders to halves of the base: an extension whose base
declares halves assigns each of its own keys and encoders to one of
them, and leaving one out is an **error**; an extension whose base
declares no halves cannot declare halves, and doing so is an **error**.
Its types list the base's variants first, in the base's order, then its
own. A keyset extends its base and every keyset its base extends.
A cycle of extensions is an **error**.

The indicators of an extension are declared, for Rule 4.25, in the
order of its base's indicators followed by its own. An inherited layout
without a name is named after the keyset that declares it (for example, the unnamed layout of `Ortho3x10_6` is
`Ortho3x10_6` in every extension). If a keyset has layouts, every key
of it appears in at least one of them (Rule 4.8).

*Reading:* "the same as that keyset, plus these keys". An extension can
add a layout showing its extra keys; the base's pictures stay available
to it under the base's name.

*Consequences:* a keyboard with two keys more than a common shape
declares its keyset as an extension of that shape and uses a keymap for
the shape, adding entries for the two keys (Rule 10.8; Examples). An
extension's extra keys do not appear in its base's layouts, so the
extension adds a layout that contains them (TV 10.18). Extending from
several keysets is not possible in this revision; a keyset with the
keys two others have in common is declared once, and both extend it.

### Rule 10.8: The program's keyset and its types

The **program's keyset** is the keyset that the hardware named by
`main` implements (Rules 10.9, 10.11). In every module of a program, the
unqualified type names `PhysicalKey`, `InputSource` and `Half` denote
the program's types, generated from the program's keyset. In the entry
module, where the program's keyset *K* is known, they are the types
`K.PhysicalKey`, `K.InputSource` and `K.Half`. In every other module
they are distinct from every keyset's types, and only part of them is
known there: `InputSource` has the variant `Key(k)` for each `k` of type
`PhysicalKey`, as Rule 7.4 says, but which keys, encoder directions and
halves exist is not known, so no key name or encoder direction is a
pattern on them, and a `match` on them is exhaustive only with a branch
that matches any value.

For keysets *K* and *K′*, where *K′* extends *K*:

- **Widening.** Rule 7.7's table gains the rows

  | from | to | meaning | source |
  |------|----|---------|--------|
  | `K.PhysicalKey` | `K′.PhysicalKey`, `PhysicalKey` | the same key | Rule 10.8 |
  | `K.InputSource` | `K′.InputSource`, `InputSource` | the same input source | Rule 10.8 |
  | `K.Half` | `K′.Half`, `Half` | the same half | Rule 10.8 |

- **Narrowing.** In a `match` on a value of type `K′.PhysicalKey`,
  `K′.InputSource`, `PhysicalKey` or `InputSource`, a pattern `K(x)`
  matches a value that is a key or input source of *K* and binds *x* to
  it as a value of type `K.PhysicalKey` or `K.InputSource`. For
  exhaustiveness (Rule 7.15), `K(x)` covers every key or input source
  of *K*; on the program's types in the entry module, the other
  branches must cover the rest of the program's keyset.

Widening to the program's types and narrowing from them are meaningful
only for a keyset *K* that the program's keyset is or extends. A program
whose used declarations — the declarations its `main`, residents,
bindings and output mappings refer to, directly or through the
declarations they refer to — widen to or narrow from the program's
types for any other keyset is an **error**, reported at `main` and
naming the declaration. A module that merely declares or imports an
unrelated keyset is not an error.

*Reading:* code that knows the keyboard's keyset works with its key
names. Code that does not — the standard library, or a shared module
written for a common shape — sees the program's keys only as values it
can pass on, compare and store; to look at them by name it first narrows
them to a keyset it knows, with `K(x)`, and it can pass its own keyset's
values wherever the program's are expected.

*Consequences:*

- The standard library's `tap_or_hold` and decision functions
  (ch. 9) see every input source of the program, including keys that a
  shared module's keyset does not have, so deferring and decisions work
  the same on every keyboard.
- In a program whose keyset extends *K*, the keymap gives entries for
  the extra input sources and hands the others to a keymap written for
  *K* with one branch `K(s) => …`; leaving out an extra key is a
  non-exhaustive `match` (TVs 10.12, 10.13).
- A function over `K.PhysicalKey`, such as which hand presses each key
  of a shared shape, cannot be passed where a function over the
  program's `PhysicalKey` is expected (TV 10.14): a program with extra
  keys must say what they are. The entry module writes a function over
  its own keys that answers for the extra keys and narrows the rest to
  the shared one (Examples).
- A shared keymap cannot be used by a keyboard of another shape: a
  program that hands its input sources to a keymap for a keyset its own
  keyset neither is nor extends is rejected (TV 10.15). Keysets of other
  shapes may sit in the same modules, unused, as they do in a package of
  keyboard descriptions.
- The standard library matches `Key(k)` and passes `k` on, as
  `chordal` does (ch. 9), in every program.

### Rule 10.9: Hardware declarations implement keysets

A hardware declaration (ch. 4) has a name and either implements a
keyset or declares its own:

- `hardware H implements K { … }` wires every key, encoder and indicator
  of the keyset *K*, and nothing else; a key, encoder or indicator of *K*
  that it does not wire, or one it wires that *K* does not have, is an
  **error**. If *K* declares halves, each key and encoder is wired on
  the half *K* assigns it to (Rule 4.10); wiring it on the other half is
  an **error**.
- A hardware declaration that declares its keys, encoders and
  indicators with their wiring, as ch. 4 writes them, is also a keyset,
  under the hardware declaration's own name: the keyset of exactly those
  keys, encoders and indicators, with its layouts and, on a split
  keyboard, the halves its wiring places them on (for example, the
  hardware `Pad` is the keyset `Pad`, with types `Pad.InputSource`, …).

A hardware declaration that implements a keyset declares no layouts:
layouts belong to the keyset. A split hardware declaration implements
only a keyset that declares halves, with the same halves, and a
hardware declaration that is not split only a keyset without halves;
any other pairing is an **error**. The rules of ch. 4 apply to the
hardware declaration as they did before.

*Reading:* a keyboard's hardware is a keyset plus wiring. A keyboard with
its own shape writes both at once, as earlier chapters did; a keyboard
of a shared shape writes only the wiring.

*Consequences:* the examples of ch. 4 stay valid: each declares a keyset
of its own, under its own name. Two keyboards that implement one keyset may wire it
differently — one as a matrix, another with direct pins — and a keymap
for the keyset cannot tell them apart (TV 10.1). A keyboard whose wiring
forgets a key of its keyset, or adds one, is rejected (TV 10.16).

### Rule 10.10: Boards, connectors and MCUs

Boards and connectors (Rule 4.2) are ordinary declarations; any package
may declare and export them. MCU descriptions are not written in Jobo:
an implementation provides them, for the MCUs it can generate code for,
as the declarations of the module `intrinsic.mcu` of its package
`intrinsic`, and a program cannot declare one. An MCU description
stands for one part number, a die in one package, since the package
decides which of the die's pins can be reached; it gives the pins, the
pins reserved for fixed purposes and what each pin can do (ch. 4,
Concepts). Every implementation provides the description **`Virtual`**,
an MCU that exists only in this specification, with the pins `P0`–`P29`,
of which `P24` and `P25` are reserved for USB. Under Rule 7.26, an
implementation that leaves out any other MCU description rejects
programs that use it.

A board may name its bootloader with the setting `bootloader:`. Its
value is a declaration of the module `intrinsic.boot`, which the
implementation provides for the bootloaders it can build firmware for;
a program cannot declare one. Every implementation provides the
module, which may be empty. Whether firmware can be built for a board,
with or without a bootloader named, is the implementation's, and
changes no verdict of the language (Rule 7.27).

A hardware declaration either names the board of each half, or is
written against a connector (for example, `board: AnyBoardWith(C)`),
leaving the board of each such half open. `main` names a board for each
half left open, and that board must implement the connector; `main`
naming a board for a half whose board is fixed, or not naming one for a
half left open, is an **error**.

*Reading:* anyone can describe a controller board or a footprint, but
which chips can be compiled for is up to the implementation, so the
facts about a chip come from the code that compiles for it. A keyboard
written against a footprint gets its board in `main`.

*Consequences:* swapping a controller board for another of the same
footprint changes only the board named in `main`; the hardware
declaration and the shared keymap are untouched (Rule 4.2; Examples). What the other board
cannot do — a wireless host on a board without a radio, a connector
position the board reserves — is found by the checks of ch. 4 when that
board is named. A board names its MCU through an import
(`import intrinsic.mcu;` and `mcu: mcu.Virtual;`), so an MCU that a new
version of an implementation adds changes no other module's names. The
standard library does not hold MCU descriptions, so an implementation
depends on no library. The examples and test vectors use `Virtual`, so
they mean the same in every implementation.
A board's facts that change the firmware but not the program's meaning,
such as its bootloader, are words of a closed vocabulary the
implementation provides: supporting a new bootloader adds a word, not a
rule (TV 10.34).

### Rule 10.11: Entry modules and `main`

An **entry module** is a module that declares `main`, of the form
`main = Firmware { … };`, a record of the built-in type `Firmware`, with
these fields:

- `hardware` — a hardware declaration (Rule 10.9), required;
- `board` — the board of every half left open, as Rule 10.10 requires;
- `keymap` — a keymap declaration (Rule 10.12) whose one parameter has
  the program's type `InputSource`, required;
- `deferral_capacity` — the program's deferral capacity (Rule 5.13),
  optional.

Its warning promotions (Rule 7.25) are written as annotations of `main`
(`@promote(…)`, Rule 11.9).

Each field is compile-time evaluable (Rule 7.10). The name `main` is
reserved for this declaration, and a module declares it at most once.
Build settings exist only as fields and annotations of `main`. The **program** of an
entry module is that module and every module reachable from it by
imports; compiling an entry module builds that program.

Every module is checked on its own, whatever program it is part of:
the checks of Rule 7.20 whose scope is a module or smaller apply to it
once, as they did to the test vectors of earlier chapters. The checks
whose scope is the program apply when an entry module is compiled, or
a scenario runs (Rule 10.15). Checking a module that is not an entry
module builds nothing.

In the examples and test vectors of every chapter except this one, a
program written without `main` stands for an entry module whose `main` names its
hardware declaration and its keymap declaration, and the imports of the
standard-library declarations the program uses are implied.

*Reading:* `main` is not a procedure that runs: it is a description of
the firmware — which hardware, which keymap, which settings — written as
a value. Starting the activations, delivering events and computing
reports remain the language's, as ch. 3–5 define them.

*Consequences:* a firmware is built from one file, and everything that
decides its meaning is reachable from it. Two firmwares for two
keyboards, or two keymaps for one keyboard, are two entry modules of a
few lines (TV 10.1). A shared module never fixes the deferral capacity of
the programs that use it. A keymap for the base keyset of an extended
program cannot be named by `main` directly, since its parameter is not
of the program's type (TV 10.22).

### Rule 10.12: Keymap declarations

A keymap declaration (Rule 8.1) has a name and may be exported. Its first
parameter is the input source, of the program's type `InputSource` or of
a keyset's type `K.InputSource`; it may have further parameters, each a
compile-time parameter (Rule 7.10), whether marked or not. A keymap
declaration may call other keymap declarations, and only keymap
declarations may call one; as with functions (Rule 7.16), no keymap
declaration calls itself, directly or through others. A layer chain
(Rule 8.7) may stand in any keymap declaration, and Rules 8.10 and 8.11
apply to the chains of every keymap declaration. The program's **keymap** is the keymap declaration
that `main` names, which has no further parameters; a declaration that
`main` names with further parameters is an **error**. Rules 3.8 and 8.1
apply to the program's keymap together with the keymap declarations it
calls, which are evaluated, as it is, when a press activates a behavior
(Rule 3.9).

*Reading:* a keymap can be written in pieces and shared. A shared keymap
takes what differs between keyboards, such as a decision function that
must know every key, as an argument fixed at compile time.

*Consequences:* a shared module exports a keymap declaration over its
keyset with a layer chain in it; an entry module's keymap calls it for
the input sources of that keyset (Examples). Since further parameters
are compile-time, a call still selects a behavior without effects
(Rule 3.8), and the analyses of layers (Rules 8.10, 8.11) see every
chain.

### Rule 10.13: Module order

The **module order** of a program lists its modules as follows, starting
from the entry module: to list a module that is not yet listed, first
list each module it imports, in the order its imports are written, then
the module itself. So a module comes after every module it imports, and
the entry module comes last.
Resident behaviors start in module order and, within a module, in
declaration order (Rule 3.10). Output mappings apply in the same order
(Rule 5.16).

Every resident behavior, indicator binding and output mapping declared
in any module of the program is part of it. Each indicator of the
program's keyset has exactly one binding in the program (Rule 4.25); a
second binding of one indicator, in the same module or another, is an
**error**.

*Reading:* modules a module depends on go first. A resident or binding
written in a shared module works in every program that imports the
module, without being listed anywhere.

*Consequences:* a resident in a shared module, such as the one flow tap
needs (ch. 9), is written once and runs in every keyboard's firmware.
Since the queue is ordered by start (Rule 5.2), module order decides
which resident sees an event first, for the whole run; reordering two
imports of unrelated modules that both declare residents can change the
output (TV 10.25). A program that does not want a module's residents
does not import that module.

### Rule 10.14: The standard library's modules and built-in names

The standard library (ch. 9) is the package `std`, with these modules:

| module | declarations |
|--------|--------------|
| `std.behaviors` | `noop`, `linger` |
| `std.tap_hold` | `Observation`, `Verdict`, `Hand`, `by_term`, `hold_on_other_press`, `permissive`, `chordal`, `first_decided`, `tap_or_hold`, `track_typing`, `flow_tap` |
| `std.overrides` | `Mod`, `sides`, `override` |
| `std.us`, `std.jis` | the host-layout constants of Rule 9.3 |

The **built-in names**, usable in every module without an import, are
the names the language itself defines: its types (`Int`, `Bool`,
`Duration`, `Set`, `Option`, `Behavior`, `Output`, `KeyIntent`,
`HostKey`, `Modifier`, `ConsumerControl`, `HostLed`, `Firmware`, and the
program's types of Rule 10.8), the constants for host keys, modifiers,
consumer controls and host LEDs (Rule 7.3), and the vocabulary of
chapters 3–8 (`bootloader`, `reset`, `half`, `host`, …). The constants
form the prelude of Rule 7.17, which a module's declarations may
shadow; the types and the vocabulary cannot be shadowed. No declaration of the standard library is a
built-in name.

*Reading:* the language's own words are always there; everything written
in Jobo, the standard library included, is imported.

*Consequences:* a module that uses `tap_or_hold` imports it
(`import std.tap_hold.{tap_or_hold}`), and a module without that import
has an unknown name (TV 10.10). A declaration that shadows a built-in
constant draws a warning and cannot be imported by name (Rule 7.17), so
a built-in name never changes meaning through an import. Choosing a host layout is choosing which module to import
(`import std.us` and `us.Plus`; TV 10.11).

### Rule 10.15: Test blocks and scenarios in modules

A test block (Rule 6.12) or a scenario (Rule 6.13) may stand in any
module and refers to the names in scope in it, private ones included.
Test blocks and scenarios are not part of any firmware.

A timeline given apart from any module, as a tool of the implementation
may take one to run a program, refers to the names in scope in the
program's entry module (Rule 10.11), as a scenario standing there would.
In either, a name in the timeline is resolved as a value path in an
expression is (Rules 7.17, 10.5), and must then denote what its node
takes: a key, encoder or indicator of the program's keyset, a host LED,
host keys and modifiers, or consumer controls (Rule 11.21).

Besides the parts Rule 6.13 lists, a scenario may state a **keyset**, a
**deferral capacity**, and its keymap either written in place, as in
Rule 6.13, or as the name of a keymap declaration with no further
parameters:

- **In an entry module**, a scenario states no keyset; one that does is
  an **error**. It runs the
  module's program, with the scenario's keymap and deferral capacity, if
  stated, in place of those `main` names.
- **In any other module**, a scenario states a keyset *K* and a keymap
  whose parameter has type `K.InputSource`; one that does not is an
  **error**. A keymap written in place in such a scenario is over
  `K.InputSource`. It runs a program of its own: its keyset is *K*, so for the
  run the program's types are *K*'s; its keymap is the one stated; its
  deferral capacity is the one stated or the default of Rule 9.4; and
  its modules are the scenario's module and those reachable from it, in
  the module order of Rule 10.13 with the scenario's module last. The
  checks of Rule 10.8 and Rule 10.13 apply to this program and are
  reported at the scenario, except that an indicator of *K* without a
  binding is off throughout the run instead of an error.

*Reading:* a scenario next to a shared keymap runs on the keyset alone;
no keyboard and no wiring is needed, since the scenario gives input at
the layer boundary, where wiring makes no difference (ch. 4).

*Consequences:* a scenario of a shared keymap holds for every program
whose keyset is *K* and that has the same keymap, deferral capacity,
residents, bindings and output mappings, in the same module order, on
whichever hardware implements *K* (TV 10.27); it says nothing about a
program whose keyset extends *K*, whose keymap differs. A scenario that
depends on the deferral capacity states it, so its result is the
firmware's when the entry module declares the same capacity (TV 10.30).
A file of test blocks and scenarios only is an ordinary module: it sees
what it imports, which is a library's exports (TV 10.28). An import that
a module needs only for its tests is still an import: the residents and
mappings of the imported module become part of every program that
includes the module (Open questions).

### Rule 10.16: One version of the language

This revision of the language has one version. Programs do not declare
which version they are written for, and an incompatible change to the
language — a change after which a program that was accepted is
rejected, or means something else — applies to every program.

*Reading:* until the language is declared stable, a new revision may
require programs to be changed.

*Consequences:* the incompatible changes ch. 7 anticipates, such as a
new error row in its catalog or a warning made an error by default, need
no mechanism beyond a new revision of this specification. How a stable
language would version such changes is an open question.

## Examples

Board, connector and package names in the examples are placeholders.

**A small macropad in one file.** The hardware declaration declares its
own keyset (Rule 10.9); the module is the entry module.

```
// package macro, file main.jobo: the module macro.main
hardware Pad {
  board: VirtualBoard;
  keys {
    K0 = direct(D2, active: Low);
    K1 = direct(D3, active: Low);
    KE = direct(D8, active: Low);
  };
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);
  indicator CapsInd = led(D9, lit: High);
  layout { K0 K1 KE; };
  debounce: debounce(press: eager(5ms), release: eager(5ms));
  host: usb();
}

bind CapsInd = host.caps_lock;

keymap keys {
  K0     => A;
  K1     => LCtrl + C;
  KE     => Mute;
  E0.cw  => VolumeUp;
  E0.ccw => VolumeDown;
}

main = Firmware { hardware: Pad, keymap: keys };
```

**One keymap for two keyboards of slightly different shapes.** A
36-key shape is a keyset; one keyboard implements it, another has two
keys more and implements an extension. The shared module holds the
layers, a resident for flow tap and the keymap for the shape; it takes
the decision function as a compile-time argument, because a function
that says which hand presses each key must know every key of the
program.

```
// mine/keysets/ortho.jobo
export keyset Ortho3x10_6 {
  keys {
    L00 L01 L02 L03 L04  R00 R01 R02 R03 R04;
    L10 L11 L12 L13 L14  R10 R11 R12 R13 R14;
    L20 L21 L22 L23 L24  R20 R21 R22 R23 R24;
    LT0 LT1 LT2          RT0 RT1 RT2;
  };
  indicator Status;
  layout {
    L00 L01 L02 L03 L04  R00 R01 R02 R03 R04;
    L10 L11 L12 L13 L14  R10 R11 R12 R13 R14;
    L20 L21 L22 L23 L24  R20 R21 R22 R23 R24;
    _   _   LT0 LT1 LT2  RT0 RT1 RT2 _   _;
  };
}

// mine/keysets/k38.jobo
import mine.keysets.ortho.{Ortho3x10_6};
export keyset K38 extends Ortho3x10_6 {
  keys { XL XR; };
  layout wide {
    L00 L01 L02 L03 L04  R00 R01 R02 R03 R04;
    L10 L11 L12 L13 L14  R10 R11 R12 R13 R14;
    L20 L21 L22 L23 L24  R20 R21 R22 R23 R24;
    XL  _   LT0 LT1 LT2  RT0 RT1 RT2 _   XR;
  };
}

// mine/keymaps/shared.jobo
import mine.keysets.ortho.{Ortho3x10_6};
import std.tap_hold.{Hand, Observation, Verdict, tap_or_hold, track_typing, flow_tap};

export type Layer = Nav | Sym;
export state layers: Set<Layer> = #{};

resident typing = track_typing(idle: 150ms);
bind Status = Nav in layers;

export fn hand(k: Ortho3x10_6.PhysicalKey) -> Hand {
  match k {
    grid {
      LeftHand LeftHand LeftHand LeftHand LeftHand  RightHand RightHand RightHand RightHand RightHand;
      LeftHand LeftHand LeftHand LeftHand LeftHand  RightHand RightHand RightHand RightHand RightHand;
      LeftHand LeftHand LeftHand LeftHand LeftHand  RightHand RightHand RightHand RightHand RightHand;
      _        _        LeftHand LeftHand LeftHand  RightHand RightHand RightHand _         _;
    };
  };
}

layer nav_block(src: Ortho3x10_6.InputSource) { R10 => Left; R11 => Down; …; _ => None; }
layer sym_block(src: Ortho3x10_6.InputSource) { L10 => N1; L11 => N2; …; _ => None; }

export keymap keys(src: Ortho3x10_6.InputSource,
                   const decide: (InputSource, Observation) -> Verdict) =
  chain layers {
    Nav => nav_block(src);
    Sym => sym_block(src);
  } over match src {
    L10 => flow_tap(tap: A, otherwise: tap_or_hold(tap: A, hold: LCtrl,
                                                   term: 200ms, decide: decide));
    …
  };
```

The keyboard with the common shape names the shared keymap directly:
its program's keyset is `Ortho3x10_6`, so the program's types are that
keyset's types in its entry module, and the shared `hand` works as the
program's.

```
// mine/entries/e36.jobo
import mine.keyboards.kb36.{Kb36};         // hardware Kb36 implements Ortho3x10_6
import mine.keymaps.shared;
import std.tap_hold.{Observation, Verdict, chordal, permissive, first_decided};

fn decide(me: InputSource, o: Observation) -> Verdict {
  first_decided(chordal(shared.hand, me, o), permissive(me, o));
}

keymap keys36(src: InputSource) = shared.keys(src, decide);

main = Firmware { hardware: Kb36, board: VirtualBoard, keymap: keys36 };
```

(`Kb36` leaves its board open; see the next example.) The keyboard with
two keys more says what they do and which hand presses
them, and narrows everything else to the shared code:

```
// mine/entries/e38.jobo
import mine.keyboards.kb38.{Kb38};         // hardware Kb38 implements K38
import mine.keysets.ortho.{Ortho3x10_6};
import mine.keymaps.shared;
import std.tap_hold.{Hand, Observation, Verdict, chordal, permissive, first_decided};

fn hand38(k: PhysicalKey) -> Hand {
  match k {
    XL             => LeftHand;
    XR             => RightHand;
    Ortho3x10_6(b) => shared.hand(b);
  };
}

fn decide(me: InputSource, o: Observation) -> Verdict {
  first_decided(chordal(hand38, me, o), permissive(me, o));
}

keymap keys38(src: InputSource) = match src {
  XL             => Escape;
  XR             => Enter;
  Ortho3x10_6(s) => shared.keys(s, decide);
};

main = Firmware { hardware: Kb38, keymap: keys38, deferral_capacity: 24 };
```

Both firmwares have the same layers, the same flow-tap resident and the
same Status light, each written once. The 38-key keyboard's extra keys
have no layer entries; to give them some, `keys38` would write its own
chain whose entries narrow to the shared blocks the same way.

**Swapping a controller board.** A keyboard written against a footprint
leaves its board open; the entry module chooses it.

```
// mine/keyboards/kb36.jobo
import mine.keysets.ortho.{Ortho3x10_6};
import boards.footprints.{FootprintX};
export hardware Kb36 implements Ortho3x10_6 {
  board: AnyBoardWith(FootprintX);
  matrix Mx = matrix(rows: [FootprintX.p0, …], cols: […], diodes: ColToRow);
  keys { Mx { L00 L01 …; }; };
  indicator Status = led(FootprintX.p9, lit: High);
  …
}

// mine/entries/e36_wireless.jobo — the same keyboard on another board
import mine.keyboards.kb36.{Kb36};
import mine.keymaps.shared;
import boards.wireless.{RadioBoard};        // implements FootprintX
import std.tap_hold.{Observation, Verdict, chordal, permissive, first_decided};

fn decide(me: InputSource, o: Observation) -> Verdict {
  first_decided(chordal(shared.hand, me, o), permissive(me, o));
}

keymap keys36(src: InputSource) = shared.keys(src, decide);

main = Firmware { hardware: Kb36, board: RadioBoard, keymap: keys36 };
```

The two entry modules of `Kb36` differ only in the board. They repeat
`decide` and `keys36`: an entry module cannot be imported, and a
decision function over the program's keys cannot be written outside an
entry module, where those keys are not known (Rule 10.8). Sharing such
parts between entry modules is an open question.

**Tests next to the shared keymap.** The scenario runs on the keyset;
no keyboard is involved. In `mine/keymaps/shared.jobo`, with `by_term`
added to the import from `std.tap_hold` at the top:

```
keymap plain(src: Ortho3x10_6.InputSource) = keys(src, by_term);

scenario home_row_ctrl_held {
  keyset Ortho3x10_6;
  keymap plain;
  at 0 { press L10 }
  at 200 { expect { kb LCtrl } }
  at 250 {
    release L10
    expect { kb }
  }
}
```

## Negative examples

Each is rejected; see the test vectors.

- An imported name that the importing module also declares, or that two
  imports bring in (TVs 10.2, 10.3).
- Key names in a module that imports no keyset declaring them (TV 10.5).
- An import of a private declaration, or of an entry module (TVs 10.6,
  10.8).
- Two modules that import each other (TV 10.7).
- An exported function whose signature mentions a private type (TV 10.9).
- `tap_or_hold` used without importing it (TV 10.10).
- An extended keyboard's keymap that forgets one of its extra keys
  (TV 10.13).
- A shared function over a keyset's keys passed where the program's are
  expected (TV 10.14).
- A keymap that narrows to a keyset its program's keyset does not extend
  (TV 10.15).
- Hardware that leaves out or adds a key of its keyset (TV 10.16).
- An extension that declares halves its base does not have (TV 10.17).
- A key in none of its keyset's layouts (TV 10.18).
- A board missing for a half written against a connector, or given for a
  half with a fixed board (TVs 10.20, 10.21).
- A base keymap named by `main` in an extended program (TV 10.22).
- Two bindings of one indicator in different modules (TV 10.23).
- A keymap with a further parameter named by `main` (TV 10.24).
- A scenario outside an entry module without a keyset (TV 10.29).
- An import after a declaration (TV 10.32).
- Hardware whose halves do not match its keyset's, and an extension that
  leaves a key without a half (TV 10.33).

## Test vectors

Unless stated, modules are in one package `p`; a vector shows each
module under a comment with its file. The module `p.keysets` exports
the keyset `Ortho`, with keys `L0`, `L1`, `R0`, `R1` and one unnamed
layout `L0 L1 R0 R1`, and the keyset `Ext`, which extends `Ortho` with
the key `XL` and a layout `wide { L0 L1 XL R0 R1; }`. The module `p.hw`
exports the hardware declarations `HwO`, implementing `Ortho` with a
matrix, and `HwE`, implementing `Ext`, both with fixed boards. Where a
vector gives a keyset an indicator, its hardware wires it. Vectors are
read as the [Notation guide](02-notation.md#test-vectors) says.

### TV 10.1 — Two keyboards share one keymap module *(static)*

```
// p/hw2.jobo
import p.keysets.{Ortho};
export hardware HwO2 implements Ortho {
  board: VirtualBoard;
  keys { L0 = direct(D2, active: Low);  L1 = direct(D3, active: Low);
         R0 = direct(D4, active: Low);  R1 = direct(D5, active: Low); };
  …
}

// p/shared.jobo
import p.keysets.{Ortho};
export keymap keys(src: Ortho.InputSource) = match src {
  grid { A B C D; };
};

// p/e1.jobo
import p.hw.{HwO};
import p.shared;
main = Firmware { hardware: HwO, keymap: shared.keys };

// p/e2.jobo
import p.hw2.{HwO2};
import p.shared;
main = Firmware { hardware: HwO2, keymap: shared.keys };
```

`HwO` wires `Ortho` as a matrix, `HwO2` with direct pins.

Expected: **accepted**, twice — `p.e1` and `p.e2` are two programs. In
each, the program's keyset is `Ortho`, so the program's `InputSource`
is `Ortho.InputSource` and `shared.keys` has the type `main` requires.
That `p.keysets` and `p.hw` also declare `Ext` and `HwE`, which these
programs do not use, is no error.

Follows from: Rules 10.6, 10.8, 10.9, 10.11, 10.12.

### TV 10.2 — An imported name declared again *(static)*

```
// p/a.jobo
export const Term = 200ms;

// p/b.jobo
import p.a.{Term};
const Term = 180ms;
```

Expected: **error** — `Term` is made usable by the import and declared
in `p.b`; reported at the import.

Follows from: Rule 10.5.

### TV 10.3 — Two imports of one name, unused *(static)*

```
// p/a.jobo
export const Term = 200ms;
// p/c.jobo
export const Term = 150ms;

// p/b.jobo
import p.a.{Term};
import p.c.{Term};
```

Nothing in `p.b` uses `Term`.

Expected: **error** — two imports make `Term` usable unqualified;
reported at the second import, whether or not the name is used.

Follows from: Rule 10.5.

### TV 10.4 — Qualified names do not clash *(static)*

```
// p/b.jobo
import p.a;
import p.c;
const Fast = a.Term;
const Slow = c.Term;
```

Later, `p.a` adds `export const Slow = 100ms;`.

Expected: **accepted**, before and after — `a.Term` and `c.Term` are
distinct names, and the new export of `p.a` is not brought into `p.b`
by any import, so it does not clash with `Slow`.

Follows from: Rules 10.3, 10.5.

### TV 10.5 — Key names without their keyset *(static)*

```
// p/shared.jobo
export fn hand(k: PhysicalKey) -> Hand {
  match k {
    L0 => LeftHand;
    _  => RightHand;
  };
}
```

`p.shared` imports no keyset (and `Hand` from `std.tap_hold`).

Expected: **error** — `p.shared` is not an entry module, so the
variants of the program's `PhysicalKey` are not known in it and `L0` is
not a key name there: an unknown key name in a pattern on keys
(Rule 8.2). Importing `Ortho` and typing `k` as `Ortho.PhysicalKey`
makes it valid.

Follows from: Rules 10.5, 10.8, 8.2.

### TV 10.6 — Importing a private declaration *(static)*

```
// p/a.jobo
fn helper(x: Int) -> Int { x + 1; }

// p/b.jobo
import p.a.{helper};
```

Expected: **error** — `p.a` does not export `helper`.

Follows from: Rules 10.3, 10.4.

### TV 10.7 — Cyclic imports *(static)*

```
// p/a.jobo
import p.b;
// p/b.jobo
import p.a;
```

Expected: **error** — the imports form a cycle; reported at both
imports, since each is part of it.

Follows from: Rule 10.3.

### TV 10.8 — Importing an entry module *(static)*

```
// p/e1.jobo  (as in TV 10.1, with `export const Term = 200ms;` added)
// p/b.jobo
import p.e1.{Term};
```

Expected: **error** — `p.e1` declares `main`, so it is an entry module
and cannot be imported; `Term` belongs in a module the entry imports.

Follows from: Rules 10.3, 10.11.

### TV 10.9 — A private type in an exported signature *(static)*

```
type Speed = Slow | Fast;
export fn term_for(s: Speed) -> Duration {
  match s { Slow => 250ms; Fast => 150ms; };
}
```

Expected: **error** — the exported signature mentions `Speed`, which is
private; exporting `Speed` makes it valid.

Follows from: Rule 10.4.

### TV 10.10 — The standard library is imported *(static)*

```
// p/e.jobo
import p.hw.{HwO};
keymap keys {
  L0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms, decide: by_term);
  _  => B;
}
main = Firmware { hardware: HwO, keymap: keys };
```

The entry module has no import from `std.tap_hold`.

Expected: **error** — `tap_or_hold` and `by_term` are unknown names;
with `import std.tap_hold.{tap_or_hold, by_term}` the program is
accepted.

Follows from: Rule 10.14.

### TV 10.11 — Choosing a host layout by import *(static)*

```
// p/e.jobo
import p.hw.{HwO};
import std.us;
keymap keys { L0 => us.Plus;  L1 => us.Colon;  _ => A; }
main = Firmware { hardware: HwO, keymap: keys };
```

Expected: **accepted** — `us.Plus` is `LShift + Equal` (Rule 9.3).
Replacing the import by `import std.jis` and writing `jis.Plus` gives
JIS's `+`; using `us.Plus` without the import is an unknown name.

Follows from: Rules 10.3, 10.14.

### TV 10.12 — An extended keyboard narrows to a shared keymap *(static)*

```
// p/e.jobo
import p.hw.{HwE};
import p.keysets.{Ortho};
import p.shared;
keymap keys(src: InputSource) = match src {
  XL       => Escape;
  Ortho(s) => shared.keys(s);
};
main = Firmware { hardware: HwE, keymap: keys };
```

`p.shared` is as in TV 10.1.

Expected: **accepted** — the program's keyset is `Ext`, which extends
`Ortho`; `XL` and `Ortho(s)` together cover every input source of `Ext`,
and `s` has type `Ortho.InputSource`.

Follows from: Rules 10.7, 10.8, 10.12.

### TV 10.13 — An extra key forgotten *(static)*

As TV 10.12, without the branch `XL => Escape`.

Expected: **error** — a non-exhaustive `match`: the input source `XL`
of the program's keyset is covered by no branch (Rule 7.15).

Follows from: Rules 10.8, 7.15, 3.8.

### TV 10.14 — A shared function over a keyset's keys used as the program's *(static)*

```
// p/shared.jobo
import p.keysets.{Ortho};
import std.tap_hold.{Hand, Observation, Verdict, chordal};
export fn hand(k: Ortho.PhysicalKey) -> Hand {
  match k { L0 => LeftHand;  L1 => LeftHand;  R0 => RightHand;  R1 => RightHand; };
}
export fn decide(me: InputSource, o: Observation) -> Verdict {
  chordal(hand, me, o);
}
```

Expected: **error** — a type error in `decide`: `chordal` expects a
function over the program's `PhysicalKey`, and `hand` is over
`Ortho.PhysicalKey`; widening (Rule 10.8) converts values, not functions
(Rule 7.7: no coercion inside the type of a value already built). The
entry module writes the decision function instead (Examples).

Follows from: Rules 10.8, 7.7.

### TV 10.15 — A shared keymap on a keyboard of another shape *(static)*

`Other` is a keyset unrelated to `Ortho`, implemented by `HwX`, both
declared in a module `p.other`.

```
// p/e.jobo
import p.other.{HwX};
import p.keysets.{Ortho};
import p.shared;
keymap keys(src: InputSource) = match src {
  Ortho(s) => shared.keys(s);
  _        => A;
};
main = Firmware { hardware: HwX, keymap: keys };
```

Expected: **error** — reported at `main`, naming `keys`: the program's
keymap narrows the program's input sources to `Ortho`, which the
program's keyset `Other` neither is nor extends. Without the branch
`Ortho(s) => …`, the program is accepted, although it imports
`p.shared`: nothing it uses refers to `Ortho`.

Follows from: Rule 10.8.

### TV 10.16 — Hardware that does not match its keyset *(static)*

```
export hardware Bad implements Ortho {
  board: VirtualBoard;
  keys { L0 = direct(D2, active: Low);  L1 = direct(D3, active: Low);
         R0 = direct(D4, active: Low);  XL = direct(D5, active: Low); };
}
```

Expected: **error** (two findings) — `R1` of `Ortho` is not wired, and
`XL` is not a key of `Ortho`.

Follows from: Rule 10.9.

### TV 10.17 — An extension that adds halves *(static)*

`Ortho` declares no halves.

```
export keyset Split extends Ortho {
  halves { LeftHalf: L0 L1;  RightHalf: R0 R1; };
}
```

Expected: **error** — an extension cannot declare halves when its base
declares none.

Follows from: Rule 10.7.

### TV 10.18 — An extra key in no layout *(static)*

```
export keyset Ext2 extends Ortho { keys { XL; }; }
```

Expected: **error** — `Ext2` has layouts (it inherits `Ortho`'s), and
`XL` appears in none of them.

Follows from: Rules 10.7, 4.8.

### TV 10.19 — An inherited unnamed layout *(static)*

In a module whose keyset in scope is `Ext`:

```
fn f(k: Ext.PhysicalKey) -> Int {
  match k {
    grid Ortho { 1 2 3 4; };
    XL => 5;
  };
}
```

Expected: **accepted** — `Ext` has two layouts, `wide` and the one it
inherits, which is named `Ortho` after the keyset declaring it; the grid
covers `L0 L1 R0 R1` and the branch covers `XL`.

Follows from: Rules 10.7, 8.3.

### TV 10.20 — A board left open but not chosen *(static)*

`HwF` implements `Ortho` and is written against the connector
`FootprintX`.

```
main = Firmware { hardware: HwF, keymap: keys };
```

Expected: **error** — `HwF` leaves its board open, and `main` names
none. With `board: VirtualBoard`, where `VirtualBoard` implements
`FootprintX`, the program is accepted; with a board that does not, it
is an error.

Follows from: Rule 10.10.

### TV 10.21 — A board given for a fixed one *(static)*

```
main = Firmware { hardware: HwO, board: OtherBoard, keymap: keys };
```

Expected: **error** — `HwO` names its board, so `main` may not.

Follows from: Rule 10.10.

### TV 10.22 — A base keymap named in an extended program *(static)*

```
import p.hw.{HwE};
import p.shared;
main = Firmware { hardware: HwE, keymap: shared.keys };
```

Expected: **error** — `shared.keys` takes `Ortho.InputSource`, but the
program's `InputSource` is `Ext`'s: the keymap would give nothing for
`XL`. The entry module writes a keymap over its own input sources, as in
TV 10.12.

Follows from: Rules 10.11, 10.12.

### TV 10.23 — One indicator bound in two modules *(static)*

`Ortho` is given an indicator `Ind`.

```
// p/shared.jobo
bind Ind = host.caps_lock;

// p/e.jobo  (imports p.shared)
bind Ind = host.num_lock;
```

Expected: **error** — the program has two bindings of `Ind`.

Follows from: Rules 10.13, 4.25.

### TV 10.24 — `main` names a keymap with a further parameter *(static)*

```
keymap keys(src: InputSource, d: Duration) = match src { _ => A; };
main = Firmware { hardware: HwO, keymap: keys };
```

Expected: **error** — the keymap `main` names has a further parameter.

Follows from: Rule 10.12.

### TV 10.25 — Residents start in module order *(dynamic)*

```
// p/s.jobo
export state last: Int = 0;

// p/a.jobo
import p.s.{last};
resident ra { loop { match await { press(other _) => last := 1; }; }; }

// p/b.jobo
import p.s.{last};
resident rb { loop { match await { press(other _) => last := 2; }; }; }

// p/e.jobo
import p.a;
import p.b;
import p.s.{last};
bind Ind = last == 2;
keymap keys { _ => A; }
main = Firmware { hardware: HwO, keymap: keys };
```

`Ortho` is given an indicator `Ind`. The module order is `p.s`, `p.a`,
`p.b`, `p.e`, so `ra` starts before `rb` and is ahead of it in the
queue.

```kdl
at 0 {
    press L0
    expect { kb A; ind Ind on }
}
at 30 {
    release L0
    expect { kb }
}
```

With the two imports of `p.e` swapped, the module order is `p.s`, `p.b`,
`p.a`, `p.e`; at 0, `rb` writes 2 and then `ra` writes 1, so the output
at 0 is `kb A` alone, and `Ind` stays off.

Follows from: Rules 10.13, 3.10, 5.2, 5.5, 4.25.

### TV 10.26 — Output mappings apply in module order *(dynamic)*

```
// p/a.jobo
mapping to_b(c, mods) { if c == Kb(A) { Kb(B); } else { c; }; }

// p/b.jobo
mapping to_c(c, mods) { if c == Kb(B) { Kb(C); } else { c; }; }

// p/e.jobo
import p.a;
import p.b;
keymap keys { _ => A; }
main = Firmware { hardware: HwO, keymap: keys };
```

```kdl
at 0 {
    press L0
    expect { kb C }
}
at 30 {
    release L0
    expect { kb }
}
```

`to_b` applies first and gives `B`, which `to_c` rewrites to `C`. With
the imports swapped, `to_c` sees `A` and leaves it, and `to_b` gives
`B`: the output at 0 is `kb B`.

Follows from: Rules 10.13, 5.16.

### TV 10.27 — A scenario on a keyset *(test block)*

In `p.shared` of TV 10.1:

```
scenario grid_scenario {
  keyset Ortho;
  keymap keys;
  at 0 {
    press R0
    expect { kb C }
  }
  at 20 {
    release R0
    expect { kb }
  }
}
```

Expected: the scenario **passes** — the program run is the one whose keyset
is `Ortho` and whose keymap is `keys`; no hardware is named.

Follows from: Rules 10.15, 6.13.

### TV 10.28 — Private names in tests *(static)*

```
// p/shared.jobo
import p.keysets.{Ortho};
fn helper(k: Ortho.PhysicalKey) -> Int { match k { L0 => 1; _ => 2; }; }
test helper_inside { assert helper(L0) == 1; }

// p/shared_test.jobo
import p.shared;
test outside { assert shared.helper(L0) == 1; }
```

Expected: `p.shared` is **accepted**; `p.shared_test` is an **error** —
a test block sees the names in scope in its module, so the first test
sees the private `helper`, but `p.shared_test` is an ordinary module and
`helper` is not exported (nor is `Ortho` in scope there, so `L0` is
unknown too).

Follows from: Rules 10.15, 10.4, 10.5.

### TV 10.29 — A scenario without a keyset *(static)*

In `p.shared` of TV 10.1:

```
scenario no_keyset {
  at 0 {
    press R0
    expect { kb C }
  }
}
```

Expected: **error** — `p.shared` is not an entry module, so the scenario
must state a keyset and a keymap.

Follows from: Rule 10.15.

### TV 10.30 — A scenario states its deferral capacity *(test block)*

In a module whose keymap `keys` over `Ortho` gives `L0` and `L1`
tap-hold behaviors that defer (Rule 9.6, term 200 ms, `decide:
by_term`, hold `LCtrl`) and `R0`, `R1` the intents `C` and `D`:

```
scenario capacity_1 {
  keyset Ortho;
  keymap keys;
  deferral_capacity 1;
  at 0 { press L0 }
  at 10 { press R0 }
  at 20 {
    press R1
    expect { kb LCtrl; kb LCtrl C; kb LCtrl C D }
  }
}
```

Expected: the scenario **passes** — with a capacity of 1, `R0`'s press is
deferred, and `R1`'s press finds the capacity reached, so `L0`'s
activation receives `full` and becomes its hold (Rule 5.13), after
which the deferred press of `R0` and then `R1`'s go on, each claiming
its intent. Without the line `deferral_capacity 1` the default of 16
applies, nothing is full at 20, and the scenario fails.

Follows from: Rules 10.15, 5.5, 5.7, 5.10, 5.13, 9.4, 9.6.

### TV 10.31 — An import from a package the program does not use *(static)*

```
import boards.wireless.{RadioBoard};
```

The program's package information names no package `boards`.

Expected: **error** — `boards` is not a package of the program; adding
it as a dependency, outside the source, makes the import valid.

Follows from: Rule 10.2.

### TV 10.32 — An import after a declaration *(static)*

```
const Term = 200ms;
import std.tap_hold.{tap_or_hold};
```

Expected: **error** — imports come before every declaration of a
module.

Follows from: Rules 10.1, 11.8.

### TV 10.33 — Halves that do not match *(static)*

`Duo` is a keyset with halves `LeftHalf: A0` and `RightHalf: B0`; `Duo2`
extends it with the key `C0`, assigned to no half.

```
export hardware Single implements Duo {
  board: VirtualBoard;
  keys { A0 = direct(D2, active: Low);  B0 = direct(D3, active: Low); };
}
```

Expected: **error** (two findings) — `Single` is not split, but `Duo`
declares halves (Rule 10.9); and `Duo2` leaves its own key `C0` without a
half although its base declares halves (Rule 10.7).

Follows from: Rules 10.7, 10.9.

### TV 10.34 — A bootloader the implementation does not provide *(static)*

```
import intrinsic.mcu;
import intrinsic.boot;

board PadBoard {
  mcu: mcu.Virtual;
  bootloader: boot.Absent;
  pins { D2 = P2; };
}
```

Expected: **error** — the module `intrinsic.boot` declares no
`Absent`. The same board without its `bootloader:` setting is accepted.

Follows from: Rules 10.3, 10.10.

Rule 10.16 has no vector: it states that no versioning mechanism exists.

## Decisions and Claude's calls

Decided with the owner:

- **A firmware is built from an entry module.** Choosing which keyboard
  and which keymap make a firmware happens in the language, in one small
  module per firmware, not on a command line or in a separate file of
  targets: a keymap's names then mean something without a build. A list
  of entry modules to build together is a tool's convenience with no
  meaning.
- **The entry declares `main`.** The owner asked why firmware has no
  `main` like ordinary programs, and does not like a framework hiding how
  the user's code is put together. `main` is a value describing the
  firmware (hardware, board, keymap, settings), not a procedure:
  hiding the mechanism (scanning, USB, scheduling), as an operating
  system does under `main`, is fine; hiding how the user's code is
  assembled is not. A procedural `main` that delivers events itself was
  rejected: every program would define its own composition rules,
  against Principle 1.6, and the analyses of ch. 7 and 8 rely on the
  keymap being a pure selection with one activation per input source
  (Principles 1.11, 1.12). Collecting residents and bindings from
  imported modules remains implicit; making them explicit is an open
  question.
- **Keysets and extension.** The owner wants one keymap for keyboards
  of one shape, including a keyboard whose layout is a common shape plus
  two keys. What the behavior layer sees (keys, encoders, indicators,
  halves, layouts) is separated from wiring; keyboards implement a
  keyset, and a keyset extends one base. Considered and set aside: no
  sharing; mapping each keyboard's keys to positions of a shared
  enumeration (two types and a conversion everywhere); module
  parameters (generics, which ch. 7 does not have).
- **Explicit types for keysets, with narrowing.** Drafting showed that
  a shared module needs information about keys it does not know, such
  as which hand presses an extra key. The owner chose (for now) to keep
  keyset types distinct from the program's types, with narrowing and
  widening, so that the entry module supplies what concerns the extra
  keys and every `match` stays exhaustive; the alternative, shared code
  with a mandatory fallback branch, would apply that fallback to extra
  keys silently.
- **A file is a module**, named by its place in the package. Directory
  modules, modules declared apart from files, open namespaces and a flat
  package were compared; the owner chose files for their simplicity, and
  because declaration order within a module has meaning (Rule 3.10).
- **Exports and imports.** Private by default, `export` to share, two
  levels only; qualified imports and imports of listed names, no import
  of every name; clashes reported at the import; no cyclic imports.
  Spellings (`export`, `.`) are settled in ch. 11.
- **Build settings in `main` only**, with no way to add them from the
  command line or a package description.
- **Residents in any module, started in module order** (dependency
  order). A warning when the order of unrelated modules could change
  the output is the intended future direction (open question).
- **Hardware libraries.** Boards and connectors are ordinary
  declarations; MCU descriptions come from the implementation; a
  keyboard written against a connector gets its board in `main`. A key
  absent from all of several layouts is an error, as with one layout.
  Nothing is added for reversible halves.
- **The standard library is imported**; only the language's built-in
  names need no import.
- **One version of the language** until it is declared stable.
- **Packages** are directories with a name; the package description
  that maps names to sources is outside the language and holds no
  settings.
- **Tests anywhere**, seeing private names; a scenario outside an entry
  module runs on a keyset, and may state its deferral capacity, which
  matters for its result.

Claude's calls:

- An entry module cannot be imported, so nothing depends on a firmware's
  description.
- Keymap declarations are named and exportable, may call each other,
  may contain layer chains, and may take compile-time parameters; `main`
  names one with no further parameter. This lets a shared keymap take a
  decision function from each entry.
- Indicator names belong to keysets, so shared modules can bind
  indicators and tests can check them; an indicator without a binding
  in a test's modules is off.
- In modules other than the entry, the program's types are distinct
  from every keyset's types; key names are patterns only on a known
  keyset's types.
- An inherited unnamed layout is named after the keyset declaring it.
- Extensions cannot add halves; extending from several keysets is not
  possible.
- An exported shared state variable can be written by importing modules.
- An exported signature cannot mention a private type.
- Module order is the finishing order of a depth-first walk over imports
  in the order written.
- The standard library's module layout (Rule 10.14), with `std.mcu` for
  MCU descriptions (since moved to `intrinsic.mcu`; see below).
- *After a fresh-reader review:*
  - The check that a program uses only keysets its own keyset is or
    extends looks at the declarations the program uses, not at every
    keyset a module mentions, so packages can describe several
    keyboards in one module (Rule 10.8; TVs 10.1, 10.15).
  - Outside the entry module, the program's `InputSource` is known to
    have `Key(k)`, so the standard library can match it (Rule 10.8).
  - Examples and vectors of earlier chapters imply `main` and imports
    from `std` (Rule 10.11); ch. 9's
    `base main` is renamed `base main_keys`, since `main` is reserved.
  - Every module is checked on its own; checks of the program run when
    an entry module is compiled or a scenario runs (Rule 10.11).
  - Key names shared by an extension and its base are one name; as an
    expression, a name takes its type from the expected type, or else
    from the most extended keyset (Rule 10.5).
  - A form-1 qualifier is a name in scope, so it can clash; a keyset
    imported by form 1 is reached qualified (Rule 10.5).
  - Every exported declaration writes its types, constants and keymap
    declarations included (Rule 10.4).
  - Hardware is split exactly when its keyset declares halves; an
    extension of a keyset with halves assigns its keys to them; a
    hardware declaration implementing a keyset declares no layouts
    (Rules 10.7, 10.9).
  - Only keymap declarations call keymap declarations, without cycles,
    and their further parameters are compile-time whether marked or not
    (Rule 10.12).
  - Scenario programs are defined, including what a scenario in an
    entry module may state (Rule 10.15); Rule 6.12 lists the new parts.
  - Variants of an extension's types list the base's first (Rule 10.7).
  - The board-swap example shows that the entry modules of one keyboard
    repeat its decision function; that cost is recorded as an open
    question.
- No version declaration in programs until the language is stable.
- The suggested warning for reading a state nobody writes (which would
  catch flow tap without its resident) was dropped at the owner's
  request, to be added when needed.

Revisions to earlier chapters made with this chapter:

- Ch. 3: Rule 3.8 covers the input sources of the program's keyset;
  Rule 3.10 refers to Rule 10.13 for the order across modules; resident
  behaviors may be declared in any module; the Concepts entry for
  physical keys mentions keysets; its open question is settled.
- Ch. 4: Rule 4.2 refers to Rule 10.10 for board choice; Rule 4.4 notes
  that names may be declared in a keyset (Rule 10.9); Rule 4.8 lets a key
  appear in any one of several layouts and places layouts in keysets;
  Rule 4.10 assigns halves through the keyset; Rule 4.25 names
  indicators in the keyset; its open questions on layouts and board
  libraries are settled.
- Ch. 5: Rules 5.13 and 5.16 refer to Rules 10.11 and 10.13.
- Ch. 6: Rule 6.12 lists the scenario's new parts (a named keymap, a
  deferral capacity, a keyset) and refers to Rule 10.15 for scenarios
  outside an entry module.
- Ch. 7: Rule 7.1's table and Rule 7.4 generate the types per keyset,
  with the program's types (Rule 10.8), and `half` is checked per keyset;
  Rule 7.7's table gains the widening row; Rule 7.11 allows sets of
  keyset types; Rule 7.15 lists narrowing patterns; Rule 7.17 forbids
  reusing the key names of keysets in scope and refers to Rule 10.5;
  Rule 7.19 orders mappings by module order; Rule 7.25's unreported
  warnings are those of other packages; Rule 7.20's catalog gains this
  chapter's errors; Rules 7.20 and 7.25 refer to Rule 10.16 instead of
  "the versioning of ch. 10"; Rule 7.25's build settings are fields of
  `main`; its open question is settled.
- Ch. 8: Rule 8.1 lets the program's keymap be the declaration `main`
  names (Rule 10.12), with TV 8.47 revised; Rule 8.2 lets key names be
  patterns on a keyset's types; Rule 8.3's layout is one of the matched
  type's keyset; Rule 8.7 allows a chain in any keymap declaration, and
  the text that said a chain stands only in the keymap follows; its open
  question on choosing layouts is settled.
- Ch. 9: Rule 9.1 refers to Rule 10.14; Rules 9.3 and 9.4 name the
  modules and `main`; Rule 9.8 notes that a program's own module can
  start flow tap's resident; `base main` is renamed `base main_keys`.
- *In the consistency review of the whole specification:*
  - Decided with the owner: layout names are outside the namespace of
    Rule 10.5, so importing a keyset does not clash with the layout an
    extension inherits from it (k38, e38, TV 10.12); hardware
    declarations have upper names, like the keysets they are (Rule
    10.9; `Pad`, `Kb36`, `HwO`, …); base and layer blocks can be
    exported and write their parameter types (Rule 10.4), and the
    shared keymap example declares its blocks over its keyset; a keymap
    written in place in a scenario outside an entry module is over the
    scenario's keyset (Rule 10.15); the built-in constants are a prelude
    a declaration may shadow, so Rule 10.14's consequence changes;
    `HostLed` is built in.
  - *Claude's calls:* module name segments are lower names, as the
    grammar requires (Rule 10.1); `Firmware` is listed among the
    built-in types and `after`, a contextual keyword, is not a built-in
    name (Rule 10.14); TV 10.28's shared module imports the keyset it
    uses; references that pointed to unrelated vectors are dropped (Rule
    10.10); keys named `X` and `Y` in the examples are `XL` and `XR`,
    since `X` and `Y` are host keys.
- *Revised when MCU descriptions left the standard library:*
  - Decided with the owner: MCU descriptions stay the implementation's,
    since only the implementation can generate code for an MCU and
    describing its pins elsewhere would hold the same facts twice; a
    declaration form for MCUs in Jobo was considered and not adopted.
    They are the module `intrinsic.mcu`, imported like any module rather
    than a prelude, whose names would then differ between
    implementations; `intrinsic` is a reserved package name (Rule 10.2),
    chosen over `jobo` and `core`, so that later facts an implementation
    provides can join it as further modules. The unit a program sees is
    the MCU, not the CPU core: what a keyboard uses (pins, USB) belongs
    to the MCU, and cores and peripheral blocks stay inside the
    implementation. A description stands for a part number, a die in one
    package. Every implementation provides `Virtual`, which the
    examples and vectors use (Rules 7.26, 10.10); their board
    `SomeBoard` is renamed `VirtualBoard`, after the MCU it carries.
  - Revisions to earlier chapters: ch. 4's Concepts and test-vector
    defaults name `Virtual` and `VirtualBoard`; Rule 7.26 keeps `Virtual` from being left
    out; ch. 11's board example names `Virtual`.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15, #37), a board may name its bootloader, from the module
  `intrinsic.boot` that the implementation provides, as it
  provides MCUs (Rule 10.10; TV 10.34). The module is `boot`, not
  `bootloader`, which is built-in vocabulary that a
  qualifier must not shadow (Rule 10.14). The bootloader decides where the
  firmware starts in memory, so the same MCU needs different firmware
  with and without one. Clock, external flash and power get no words
  yet: firmware for the first boards needs none of them, and a word is
  added when a board does.
- *Revised for qualified names in timelines:* decided with the owner
  (2026-12-29 and 2026-12-30, #129), a timeline's names are resolved as
  value paths are in expressions, so a qualified name (`HostKey.A`,
  `Modifier.LShift`) works there as it does elsewhere, and a module's
  own declaration shadows a built-in constant there too (Rule 7.17): `kb
  A` in a module that declares `A` names that declaration, and the host
  key is written `kb HostKey.A`. `std.A` names nothing, since `std` is a
  package and the built-in constants are none of its declarations (Rules
  10.2, 10.14); ch. 11's example of a value path in a timeline was
  `std.A` and is now `HostKey.A`. A timeline given apart from any
  module, such as one `jobo run` reads, is resolved in the entry
  module's names, so a timeline means the same in a scenario block of
  the entry module and given to the tool. Rejected: limiting timelines
  to bare names, which would leave a shadowed built-in unwritable there;
  and resolving a timeline given apart from a module in the built-in
  names and the keyset alone, under which a scenario block and the tool
  would accept different names.

## Open questions left

- **Explicit composition.** Residents, bindings and output mappings take
  effect by being in an imported module; importing a module for one
  constant also starts its residents. A candidate design makes the
  firmware description a compile-time value of a built-in record type,
  lists its residents, bindings and mappings, and lets an entry derive
  its description from a shared one by changing some fields; it needs
  compile-time lists and record update.
- **A warning for order-dependent residents.** Reordering the imports
  of unrelated modules can change the output (TV 10.25); a warning when
  residents of unrelated modules can take the same events or write the
  same state is the intended direction, once its analysis has a stated
  scope (Principle 1.12).
- **Module parameters or generics**, which would shorten what an
  extended keyboard's entry writes, let the standard library provide
  layer behaviors for a program's own layer type (ch. 8), and let a
  library start a configured resident of its own (ch. 9).
- Flow tap without its resident never fires and is not reported
  (ch. 9); a warning for reading a state that nothing writes would
  catch it.
- Re-exporting names, and a visibility between private and exported
  (for example, within a package).
- Extending from more than one keyset; declaring halves in an extension.
- Reusing one half's wiring for the other on reversible circuit boards.
- Read-only exports of shared state.
- Sharing parts that depend on the program's keys, such as a decision
  function, between the entry modules of one keyboard: an entry module
  cannot be imported, and outside it those keys are not known (Examples).
- Imports needed only by tests: they still bring the imported module's
  residents and mappings into every program (Rule 10.15).
- Versioning once the language is stable: per package, restricted to
  changes in what is accepted and how it is spelled, so that packages of
  different versions combine without changing what any program does.
- Spellings: `import`, `export`, qualified names, `keyset`, `extends`,
  `implements`, `main = Firmware { … };`, narrowing patterns, scenario
  fields: settled in ch. 11.
