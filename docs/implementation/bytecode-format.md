# The bytecode format

A lowered program (`jobo_ir::Program`) is written as *bytecode*: a
sequence of little-endian 32-bit words that the device reads where it
lies in flash, without an allocator. `jobo_ir::to_bytecode` writes it,
`jobo_bytecode::Bytecode` reads it, and `jobo_ir::from_bytecode` turns it
back into a `Program` for tests and tools.

The bytecode holds only what a run needs: no names, scenarios or tests.

## Words and references

- Every field is one little-endian `u32` word.
- A *reference* (ref) inside a section is a word offset from the start of
  the section it points into. Which section that is follows from the
  field: an expression's children are refs into Exprs, a pattern field
  into Patterns, a constant field into Constants.
- `NONE = 0xFFFF_FFFF` stands for an absent ref or value.
- Inside the Constants, Exprs and Patterns pools, every ref points to an
  earlier node: children are written before their parents. Every type's
  component types have smaller type ids than the type itself.
  `jobo-bytecode`'s reader enforces both: `Bytecode::expr`,
  `Bytecode::pattern`, `Bytecode::behavior_const`, `Bytecode::const_part`
  and `Bytecode::ty` give `None` for a node or type that breaks them, so
  a walk over the trees always ends.
- Limits a reader that walks the trees enforces itself
  (`jobo_ir::from_bytecode` does; so will the device's interpreter):
  - nesting is at most `MAX_DEPTH = 256` nodes deep, counting
    expressions, patterns and structural constants on the way down;
  - a type has at most `MAX_TYPE_NODES = 4096` nodes when written out
    as a tree;
  - a program has at most `MAX_STRUCTURES = 4096` behavior structures
    (section 10);
  - the interpreter's evaluation nests at most `MAX_NESTING = 1024`
    levels (calls, expressions and patterns), since it recurses once per
    level: `Info`'s `depth` must not exceed it, and
    `jobo_interp::Sizes::of` refuses a bytecode whose `depth` does.

  `jobo_ir::to_bytecode` refuses a program past any of the four with
  `jobo_bytecode::Limit`, and `jobo run`, `jobo test` and the
  conformance runner report it (`Fault::TooLarge`). `jobo check` gives
  the language's verdict regardless: it lists structures up to a larger
  limit of its own, 65536, and reports a program past that as
  `implementation_limit` (Rule 7.26), since the checks that use the list
  would be incomplete.
- The writer never makes a node the child of two parents.
  `from_bytecode` rejects bytecode that does, since such a tree would
  grow exponentially when read back.

## Header

| word | content |
|---|---|
| 0 | `MAGIC = 0x4F42_4F4A` (the bytes `J O B O`) |
| 1 | `VERSION = 0` (see below) |
| 2 | the length of the bytecode in words |
| 3 | CRC-32 (IEEE 802.3, as zlib's) of the bytes of words 4 to the end |
| 4 | target MCU: 0 `Virtual`, 1 `nRF52840` (`jobo_bytecode::target`) |
| 5 | target bootloader: 0 none, 1 `adafruit_nrf52` |
| 6 | the number of sections, `SECTIONS = 12` |
| 7 | reserved, 0 |
| 8 … 31 | per section, in the order below: its first word and its length in words |

Opening a bytecode checks, in order: at least 8 words; the magic; the
version; that the bytes are exactly as long as word 2 says; the checksum;
that word 6 is 12; and that every section lies inside the bytecode.

The numbers in words 4 and 5 are those of `jobo_bytecode::target`'s
`Mcu` and `Bootloader`, where each variant's number is written out, not
left to declaration order. A number is never changed or reused: a new
MCU or bootloader takes the next unused number. Every program has an
MCU, since every program that runs has a board (Rule 10.10); `Virtual`,
the MCU of no device, is 0, and is also the target of a program
without a board, such as a test. A reader keeps the
words as they are, so a number it does not know only fails to match an
engine's.

The version stays 0 until Jobo's first release. Until then the format
changes without a new version, so a firmware and a bytecode must come
from the same build of Jobo.

From the first release on, a reader accepts only its own version, so
the version names the contract between the writer and the reader. A
release takes a new version when, since the previous release, that
contract changed: when some bytecode the new writer can produce would be
read differently, or not read at all, by the previous reader. That is:

- the layout changes: a section added, removed or moved, or a word added,
  removed or moved in the header, the section table, Info or a
  section's records;
- a new encoding appears that the previous reader does not know: a new
  tag for a node, a term or a structure kind;
- an existing encoding means something else: another unit for a time,
  another meaning for a mode's value;
- the language's semantics change so that the writer must produce other
  bytecode for the same behavior.

A release does not take a new version for changes the previous reader
handles alike: other output in the same format (another order of nodes,
other structure numbers, an optimization), a new language feature
lowered to existing encodings, or changes inside the reader, the
interpreter, the runtime or the CLI. However many such contract changes
a release gathers, it takes one new version: only the previous
release's bytecode is in anyone's hands.

The checksum guards against accidental damage: a write cut short, a
flipped bit. It does not guard against tampering.

## Sections

### 1. Info

Thirteen words: `keys, encoders, indicators, halves, deferral_capacity,
behavior_data, keymap, handovers, claims, stack, depth, chain, burst`.
The first four fit 16 bits; `keymap` is a function index. The rest are
bounds the compiler computes (Rules 7.23, 7.27):

- `handovers`: the most `become tap` hand-overs on one chain within a
  reaction (Rule 5.17), from sema's hand-over graph: a first hand-over
  from anywhere in a behavior's code, past a taken press too, then the
  most tap edges on a path from its target;
- `claims`: the claims one activation holds at once, a `tap`'s instant
  included (`jobo_ir::bounds`);
- `stack`: the words of the interpreter's value stack;
- `depth`: the deepest nesting of the interpreter's evaluation;
- `chain`: the most hand-overs of any kind (`become` or `become tap`)
  on one chain within a reaction, counted as `handovers` is but with
  every edge, a last hand-over to an output item, `bootloader` or
  `reset` included;
- `burst`: the most report changes one timestamp can commit (Rule
  7.23), which sizes the output backlog (Rule 4.23); `u32::MAX` if a
  `for` loop that commits them has bounds the analysis cannot evaluate.
  It is computed in `jobo-ir`'s `burst.rs`, as the smaller of two
  bounds. Let:
  - *S* = `keys` + 2 × `encoders`, the activations;
  - *E* = `jobo_boundary::events_per_scan`, the events of one scan;
  - *N* = the deferral capacity;
  - *H* = `chain`;
  - *Q* = `claims`.

  The two bounds are:
  - **For every program:** (*E* + *N*) · *S* + *S* reactions, each
    committing at most (1 + 2*H*) · (*G* + *Q*). *G* is the most changes
    on one run of a behavior: from its entry or a wait outcome, through
    statements and timeouts, each strongly connected component of
    blocks counted once.
  - **For a quiet program:** (*E* + *N*) · (1 + 2*H*) · (*G*_own + *Q*)
    + (*S* + *E* + *N*) · (1 + 2*H*) · (*L* + *Q*).
    - A program is quiet when no component of a behavior's blocks
      (every wait outcome an edge) both commits a change and is entered
      again by an outcome for another source's event, a host event or
      `full`.
    - *G*_own counts the runs from the entry or from outcomes of the
      activation's own source.
    - *L* is the longest walk from the entry through the components.

`jobo_interp::Sizes::of` turns them into the length of every slice a
run takes, which the host allocates exactly (`jobo_scenario::Buffers`)
and the firmware will carve from its arena:

| slice | length |
|---|---|
| activations, interpreter slots | *S* = `keys` + 2 × `encoders` (Rule 5.14; no resident activations yet) |
| frames | *S* × the most words of any behavior's locals, a behavior value or a held item |
| claims | *S* × `claims` |
| deferred | *N* + 1 + `handovers` × (*S* + *N* + 1), *N* the deferral capacity (`jobo_runtime::deferred_slots`) |
| scoped | *S* × states × 2: a scoped write and a scoped add per variable per activation |
| scoped values | scoped × the widest state variable's words |
| value stack | `stack` |
| layouts | the types |

The deferred slots hold the *N* events deferred at the start of a step,
the event the step processes, and the releases `become tap` makes up in
it: at most `handovers` on each chain of hand-overs, and a chain starts
at each activation or at a press, of which a step has at most *N* + 1
(`jobo-runtime`'s `defer.rs` gives the argument).

### 2. Types

A count *n*, *n* refs, then each type as `[tag, …]`. A type id is an
index into this table.

| tag | type | words after the tag |
|---|---|---|
| 0–14 | `Unit, Bool, Int, Duration, HostKey, Modifier, Consumer, HostLed, Intent, Output, Source, Key, Half, Behavior, Function` | none |
| 15 | enumeration | `id, nvariants`, then per variant: `nfields, field types…` |
| 16 | record | `id, nfields, field types…` |
| 17 | set | `element type` |
| 18 | option | `inner type` |

### 3. Constants

A pool of words. A Const node, a value pattern or a state names a
constant by its ref and its type.

- **A constant whose type holds no `Behavior`** is the value's words in
  the layout of milestone 4 design §5.1 (`Program::encode`), as many as
  the type takes.
- **A constant whose type holds a `Behavior`** is written by structure,
  its parts by ref:
  - a behavior: `[0, output item (2 words)]` (held output item),
    `[1]` (bootloader), `[2]` (reset), or
    `[3, behavior, n, then per argument: type, ref]` (a declared
    behavior and its arguments);
  - a record: `[ref per field]`;
  - an option: `[0]` for none, `[1, ref]` for some;
  - an enumeration: `[variant, ref per field of that variant]`.

### 4. Exprs

A pool of expression nodes, each `[tag, type, …]`.

| tag | node | words after the type |
|---|---|---|
| 0 | `Const` | `constant` |
| 1 | `Local` | `slot` |
| 2 | `Call` | `function, n, args…` |
| 3 | `CallValue` | `callee, n, args…` |
| 4 | `Unary` | `op, x` |
| 5 | `Binary` | `op, l, r` |
| 6 | `Field` | `x, field index` |
| 7 | `Record` | `id, n, fields…` |
| 8 | `Variant` | `id, variant, n, fields…` |
| 9 | `Set` | `n, elements…` |
| 10 | `If` | `cond, then, else` |
| 11 | `Match` | `head, n`, then per arm: `pattern, guard or NONE, body` |
| 12 | `Block` | `n`, the statements (3 words each), `tail or NONE` |
| 13 | `While` | `cond, body` |
| 14 | `For` | `slot, start, end, body` |
| 15 | `Coerce` | `kind, x` |
| 16 | `Host` | the LED's index, or `0x100` for suspended |
| 17 | `Behavior` | `behavior, site, n, args…` |
| 18 | `Intent` | `key, add, suppress` |
| 19 | `Return` | `x` |
| 20 | `SelfSource` | none |
| 21 | `State` | `variable` |
| 22 | `BaseValue` | `variable` |
| 23 | `ForIn` | `slot, set, body`: the body once per element of the set, lowest index first |

Operators, in order from 0:
- unary `Neg, Not, Size, SourceOfKey`;
- binary `Or, And, Eq, Ne, Lt, Le, Gt, Ge, In, Union, Inter, Add, Sub,
  Mul, Div, Rem`;
- coercions `IntentOf, OutputOf, BehaviorOf, SomeOf`.

**Statements** are not a section. They stand inline in `Block` nodes and
in behavior blocks, always 3 words `[tag, a, expr]`:

| tag | statement | a |
|---|---|---|
| 0 | `Let` | slot |
| 1 | `Assign` | slot |
| 2 | `Claim` | 0 |
| 3 | `End` | 0 |
| 4 | `Tap` | 0 |
| 5 | `Take` | 0, and the expr is `NONE` |
| 6 | `Write` | state variable |
| 7 | `Scoped` | state variable |
| 8 | `ScopedAdd` | state variable |
| 9 | `Eval` | 0 |

### 5. Patterns

A pool of pattern nodes.

| tag | pattern | words after the tag |
|---|---|---|
| 0 | wildcard | none |
| 1 | binding | `slot` |
| 2 | value | `type, constant`: the matched value's type, and the value |
| 3 | variant | `id, variant, n, subpatterns…` |
| 4 | record | `id, n, subpatterns…` |
| 5 | some | `subpattern` |
| 6 | none | none |
| 7 | a given key's source | `key` |
| 8 | a key's source | `subpattern` (of the key) |
| 9 | alternatives | `n, subpatterns…` |

### 6. Functions and 7. Bindings

A count, refs, then each function: `[params, locals, result type, body,
local types…]`, with `locals` local types. A binding (an indicator's) has
the same form.

### 8. Behaviors

A count, refs, then each behavior: `[params, locals, entry block,
nblocks, local types…, block refs…]`. A block is
`[nstmts, statements…, terminator]`. Blocks are numbered by their place
in the list, and the terminator names blocks by that number.

| tag | terminator | words after the tag |
|---|---|---|
| 0 | `Goto` | `block` |
| 1 | `If` | `cond, then block, else block` |
| 2 | `Match` | `head, n`, then per arm: `pattern, guard or NONE, block` |
| 3 | `Wait` | `deferring (0 or 1), n`, then per arm: `outcome (3 words), guard or NONE, block`, then the timeout: `duration, guard or NONE, block`, or `NONE, NONE, NONE` without one |
| 4 | `Finish` | none |
| 5 | `Become` | `tap (0 or 1), target` |
| 6 | `Bootloader` | none |
| 7 | `Reset` | none |

An outcome is always 3 words, `[kind, a, b]`:

| kind | outcome | a | b |
|---|---|---|---|
| 0 | press | subject | pattern or `NONE` |
| 1 | release | subject | pattern or `NONE` |
| 2 | host LED | the LED's index | 0 off, 1 on, 2 either |
| 3 | suspend | 0 | 0 |
| 4 | resume | 0 | 0 |
| 5 | full | 0 | 0 |

Subjects: 0 its own source (`self`, pattern `NONE`), 1 another source
(`other`, pattern optional), 2 a source the pattern matches, 3 a deferred
source (pattern optional).

### 9. States

A count, then per state variable `[type, constant]`: its type and its
initial value.

### 10. Structures

Every *structure* a behavior value of the program can have: what is at
its root and, for a declared behavior, the structure nested at each
behavior position of its arguments. The compiler lists them all (Rule
7.10 makes them finitely many). A count, refs, then each structure:
`[kind, id, data, n, children…]`.

- `kind` as in behavior constants: 0 an output item held, 1
  `bootloader`, 2 `reset`, 3 a declared behavior, numbered `id` (0
  otherwise).
- `data`: the data words a value of the structure holds.
- `children`: one per behavior position of the arguments, in order,
  each an earlier structure, or `NONE` where the value has no behavior
  (an option that is `None`, a variant without one there).
- Structures 0, 1 and 2 are always `[0, 0, 2, 0]`, `[1, 0, 0, 0]` and
  `[2, 0, 0, 0]`.

**A behavior value** takes `1 + behavior_data` words (Info): its
structure, then its data, then zeros. The data of a declared behavior
is, argument by argument in the declaration's parameter types:

- the argument's *skeleton*: its layout with each nested `Behavior`
  taking no words (an option's tag, a variant's tag and its largest
  payload's skeleton, a record's fields');
- then the data of each behavior nested in the argument, in position
  order, each as long as its structure's `data`.

A held output item's data is the item's two words. The positions of an
enumeration are those of its variant with the most; a variant with
fewer has `NONE` for the rest.

### How the interpreter holds values

`jobo-interp` runs the bytecode in storage its caller gives
(`jobo_interp::Storage`):

- every value is words in its type's layout (`Bytecode::layouts`), with
  every unused word zero, so equality compares words (Rule 7.12 leaves
  out behaviors and functions);
- an expression pushes its value onto a value stack; a called function's
  locals are on the stack too, its arguments first;
- each activation has a frame of `Sizes::frame_words` words: its locals
  while it waits, or, after `become`, the behavior value it became,
  until the runtime starts it;
- a construction or a behavior constant is packed into
  `[structure, data…]` as section 10 describes, looking the structure
  up by the behavior and the children; starting the value unpacks the
  data into the parameters.

Anything the interpreter cannot read, or storage that runs out, is a
`Fault`, never a panic. So are nesting deeper than `max_depth` and more
steps than `max_steps`, which only damaged bytecode reaches, since Jobo
has no recursion and bounds every loop (Rule 7.16).

### 11. Reserved

`(0, 0)`. The storage sizes of Rule 7.27, planned for it, went into
Info instead; it stays empty.

### 12. Hardware

What the input boundary (`jobo-boundary`) and delivery
(`jobo-delivery`) need of `main`'s hardware declaration (Rules 4.9,
4.11, 4.13, 4.21, 4.22). A duration is in µs, in two words,
low then high.

| words | content |
|---|---|
| 2 | the scan period of the board's MCU |
| 2 | *L*: the declared `latency`, or else the least the declarations allow (the scan period plus the longest deferred debounce) |
| 1 | the number of keys, as Info's `keys` |
| 6 per key | the press's mode (0 eager, 1 deferred) and duration, then the release's; a key's own `debounce`, or else the declaration's |
| 1 | the number of encoders, as Info's `encoders` |
| 2 per encoder | its resolution (1, 2 or 4), and 1 if it is reversed, else 0 |
| 2 | the host connection: 1 if it declares `remote_wakeup: true`, else 0; its `capacity`, or 0 for unlimited |
| 3 per key | its wiring: kind (0 direct pin, 1 other, such as a matrix), MCU pin, active level (0 low, 1 high); pin and level are 0 for kind 1 |
| 2 per encoder | the MCU pins of its phases A and B |
| 2 per indicator | its MCU pin, and its lit level (0 low, 1 high); as many as Info's `indicators` |

`Bytecode::timing`, `key_setting`, `encoder_setting` and `host` give
`None` for a section whose counts differ from Info's or that is not
exactly as long as they make it, and for a mode, resolution, reversal
or wakeup word out of range, a capacity over 65535 or a scan period of
0. A program built by hand may have a section that does not read;
`jobo_ir::from_bytecode` reads it back as empty, and only the boundary
and delivery read it. `key_wiring`, `encoder_pins` and `indicator_pin`
give `None` likewise, and for a kind or level out of range. An MCU pin
is the MCU description's index: `P7` is 7 on `Virtual`, and `P1_03` is
32 × 1 + 3 = 35 on `nRF52840`, which is also how `embassy-nrf` numbers
it.
