# 7. Keymaps and layers

> Status: draft. Syntax in this chapter is illustrative until ch. 10 is
> approved.

## Overview

A keymap says which behavior a press starts (Rule 2.8). Chapter 2 made
it a total function from an input source and the values of shared state
to a behavior, and left "layer" out of the core: layers were to be
shared state plus a keymap that reads it. This chapter keeps that
promise. It adds no notion of layer to the semantics. What it adds are
ways to write keymaps, and one new kind of write.

The design in a few sentences:

- **Layers are a set.** A program that uses layers declares an
  enumeration of its layers and a shared state variable holding a set of
  them. A key that holds a layer adds it to the set for as long as the
  key's behavior lives (a *scoped add*); a key that toggles a layer
  changes the set itself. Two keys holding the same layer, a toggle and
  a hold of one layer, and a behavior that turns into another all
  combine without a layer being dropped too early or left on.
- **Priority is a chain, written once.** A *layer chain* lists the
  layers from highest to lowest priority, each with the map it uses,
  over a base map. A press is looked up in the first active layer whose
  map gives a behavior for that key; a map that gives `none` for a key
  is *transparent* there, and the lookup goes on down the chain. Which
  layer wins depends on which layers are active, never on the order in
  which their keys were pressed.
- **Maps are ordinary functions.** A *base block* is a function from an
  input source to a behavior; a *layer block* is a function from an
  input source to an optional behavior. Both are exhaustive `match`es,
  so a key forgotten in a layer is an error, not a silent fall-through.
- **Grids.** A `match` on keys can be written as a grid in the shape of
  one of the keyboard's layouts (Rule 3.8), so a keymap keeps the
  visual arrangement of the keys. The same grids write any function
  over keys, such as which hand presses each key.
- **The behaviors that hold or toggle a layer are user code.** They are
  one to three lines each. Policies that decide between tap and hold
  take behaviors as arguments and need to know nothing about layers.

Everything a layer does follows from earlier chapters: a press is looked
up when it reaches the keymap, after any deferral (Rules 4.5, 4.7), its
release goes to the same activation (Rule 2.9), and a scoped add ends
with the behavior that made it (Rule 5.7).

## Concepts

Terms from earlier chapters (keymap, input source, physical key,
layout, shared state, scoped write, base value, coercion, coercion site,
exhaustive `match`, …) are used as defined there.

- **Keymap declaration** — the declaration that defines a program's
  keymap, in one of the forms of Rule 7.1.
- **Keymap entry** — a branch of the keymap's `match` or of a base or
  layer block's `match` (Rule 7.1); not to be confused with an entry of
  a layer chain.
- **Grid** — a group of branches of a `match` on keys, written in the
  shape of a layout: each cell is the branch for the key at that
  position (Rule 7.3).
- **Base block** — a declaration of a function from an input source to
  a behavior, written as a `match` (Rule 7.5).
- **Layer block** — a declaration of a function from an input source to
  an optional behavior, written as a `match` (Rule 7.6).
- **Transparent** — said of a layer block's entry whose value is `none`:
  the layer gives no behavior for that input source, and the lookup goes
  on to the next entry of the chain (Rule 7.7).
- **Layer set** — a shared state variable of type `Set<T>` that a layer
  chain reads; its elements are the active layers. *T* is the program's
  enumeration of layers (Rule 7.7).
- **Layer chain** — an expression that tries layer maps in a fixed
  order, each when its layer is in the layer set, and falls back on a
  base behavior (Rule 7.7).
- **Entry** (of a layer chain) — a pair of a layer (a variant of *T*)
  and an expression giving that layer's optional behavior (Rule 7.7).
- **Guard** (of an entry) — the condition under which the chain tries
  the entry: in this revision, that the entry's layer is in the layer
  set (Rule 7.7).
- **Active layer** — an element of the current value of the layer set.
- **Scoped add** — `scoped x += s`: it adds the elements of the set *s*
  to the set-typed shared state variable *x* for as long as the behavior
  that made it lives (Rule 7.8).
- **Momentary layer, toggle, layer-tap, tri-layer** — the usual layer
  behaviors, here user code: a layer active while its key is held
  (`momentary`), switched on and off by presses (`toggle`), held on hold
  and a key on tap (a layer-tap), and a third layer active while two
  others are both active (a tri-layer). See the Examples.

## Rules

### Rule 7.1: Keymap declarations `[MVP core]`

A program has exactly one keymap declaration, in one of these forms:

1. `keymap { b₁ … bₙ }`, which means `keymap(src) = match src { b₁ … bₙ }`;
2. `keymap(src) = e`, where *src* names the input source, of type
   `InputSource`, and *e* is a coercion site of type `Behavior`.

The keymap reads shared state values as its arguments and calls only
pure functions (Rule 5.5). A program with no keymap declaration, or with
more than one, has a static error.

The branches of a keymap's `match`, and of the `match` of a base or
layer block (Rules 7.5, 7.6), are **keymap entries**. Rule 6.17's
duplicate entries are checked within one `match`: two branches whose
patterns name the same input source are an error; a wildcard or a
variable is not an entry for any particular input source. Each keymap
entry is a coercion site of its `match`'s result type: `Behavior` in
the keymap and in a base block, `Option<Behavior>` in a layer block
(Rule 6.19).

*Reading:* a keymap is a function body. It is written either as a list
of entries, or as an expression, typically a layer chain (Rule 7.7).

*Consequences:* the `keymap { K0 => A … }` of earlier chapters is the
first form, and ch. 2's `keymap(src) = …` the second. A keymap that forgets an input source is a non-exhaustive
`match` (Rule 6.15), which is ch. 2's coverage error (TV 2.27). A
second keymap is reported (TV 7.47). Since
the keymap reads state only as arguments, state reaches a base or layer
block only if the keymap passes it: blocks are pure functions (TV 7.21).

### Rule 7.2: Physical keys as patterns `[MVP core]`

In a `match` on a value of type `InputSource`, a pattern that is the
name of a physical key *k* stands for `key(k)` (Rule 6.4). Encoder
directions (`e.cw`, `e.ccw`) are variants of `InputSource` and are
written as they are.

In a `match` on a value of type `InputSource` or `PhysicalKey`, a
pattern that is a name, but not the name of a physical key, encoder
direction, constant or variant, is a variable pattern (Rule 6.15) only
if its branch uses the variable; otherwise it is a static error, an
unknown key name.

*Reading:* in a keymap, `K0 => A` means "the input source that is the
key `K0`".

*Consequences:* keymap entries are written as earlier chapters wrote
them (TV 7.1). As in Rule 6.19's wait outcomes, this is a reading of a
pattern, not a coercion: no value changes type. A misspelled key name
(`K99 => none`) would otherwise be a variable matching every input
source and hide the keys the branch was meant to leave out; it is
reported instead (TV 7.43).

### Rule 7.3: Grids `[MVP core]`

A **grid** `grid L { … }` may stand among the branches of a `match` on a
value of type `PhysicalKey` or `InputSource`. *L* names a layout of the
keyboard (Rule 3.8), and may be left out if the keyboard declares
exactly one. The grid has as many rows as *L*; each of its rows has as
many cells as the row of *L* in the same place; each cell is one
expression or a gap (`_`), and it is a gap exactly where *L* has a gap.
How cells are delimited, and which expressions need parentheses to be
one cell, is ch. 10's.

A grid stands for one branch for each cell that is not a gap: if *L*
names the physical key *k* at that position, the branch is `k => c`
(for `InputSource`, `key(k) => c`, Rule 7.2), where *c* is the cell.
The branches take the place of the grid among the `match`'s branches,
row by row, each row from left to right. These branches have no guards.

A grid whose shape differs from *L* is a static error; the error names
the first row that differs.

*Reading:* write the branches of a `match` on keys as a picture of the
keyboard; each cell is the result for the key in that position of the
layout.

*Consequences:*

- A keymap or a function over keys keeps the visual arrangement of the
  keys, and each cell still belongs to a named key, so nothing drifts
  when keys are added or moved in the layout (Rule 3.8). Mistakes are
  reported by row (TVs 7.3, 7.4).
- A grid is only branches: exhaustiveness (Rule 6.15) and duplicate
  keymap entries (Rule 6.17) are checked as for branches written one by
  one (TVs 7.5, 7.6). Input sources outside the layout, such as encoder
  directions, are written as further branches.
- When the `match` stands at a coercion site, each cell is a coercion
  site of the same type (Rule 6.7), so `A` in a cell of a keymap is a
  behavior.
- A function over keys such as which hand presses each key (Rule 6.4) is
  written as a grid (Examples, TV 7.2).

### Rule 7.4: Options by coercion `[MVP core]`

Rule 6.7's table gains one row, for every type *T*:

| from | to | meaning | source |
|------|----|---------|--------|
| *T* | `Option<T>` | `some(x)` | Rule 7.4 |

It applies, like the other rows, only where the type of the expression
differs from the site's, and never inside a value already built: an
`Option<HostKey>` is not converted to an `Option<Behavior>`.

*Reading:* where an optional value is expected, you can write the value
itself; `none` still means "no value".

*Consequences:*

- In a layer block, `K0 => A` gives `some(A)`: the coercions lead from
  `HostKey` through `KeyIntent`, `Output` and `Behavior` to
  `Option<Behavior>`, and no other path reaches that type (TV 7.7).
- An output mapping can return `kb(B)` instead of `some(kb(B))`, and its
  argument `c` instead of `some(c)` (TV 7.20).
- A function returning `Option<HostKey>` cannot be used for a layer
  entry: its value is already built (TV 7.8). A function returning an
  option can return the value itself (TV 7.48).

### Rule 7.5: Base blocks `[MVP core]`

A **base block** `base f { b₁ … bₙ }` declares the function
`fn f(src: InputSource) -> Behavior = match src { b₁ … bₙ }`.

*Reading:* a base block is the complete map of a keyboard with no layer
active, written as a list of entries or grids.

*Consequences:* a base block is an ordinary, pure function: the keymap
calls it (`keymap(src) = main_keys(src)`), a layer chain uses it as its
fallback, and its `match` is exhaustive, so it gives a behavior for
every input source. A branch giving `none` is a type error, since
`Option<Behavior>` is not `Behavior` (TV 7.9).

### Rule 7.6: Layer blocks `[MVP stretch]`

A **layer block** `layer f { b₁ … bₙ }` declares the function
`fn f(src: InputSource) -> Option<Behavior> = match src { b₁ … bₙ }`.

A branch whose value is `none` makes the layer **transparent** for the
input sources it covers. By Rule 7.4, a branch whose value is a behavior,
or anything that coerces to one, gives `some` of it.

*Reading:* a layer block lists, for every key, what the layer does with
it, or `none` to leave the key to the layers below. `_ => none` leaves
every key not listed above it.

*Consequences:* the `match` is exhaustive (Rule 6.15), so a layer that
forgets a key and has no `_` branch is an error (TV 7.10). A layer that
changes a few keys ends with `_ => none`; a layer that should block the
keys it does not use ends with `_ => noop` or another behavior that does
nothing (`noop`, Rule 8.2). Layer blocks are ordinary functions, so a
keymap written by hand can call them (Examples, TV 7.19).

### Rule 7.7: Layer chains `[MVP stretch]`

A **layer chain**

```
chain S {
  v₁ => e₁
  …
  vₙ => eₙ
} over b
```

is an expression of type `Behavior`, allowed only in the keymap
declaration. *S* is a shared state variable of type `Set<T>`, the
**layer set**, where *T* is an enumeration whose variants carry no
values. Each *vᵢ* is a variant of *T*, resolved in *T* (it needs no
qualification, Rule 6.17); each *eᵢ* is a coercion site of type
`Option<Behavior>`; *b* is a coercion site of type `Behavior`. The
**guard** of entry *i* is `vᵢ in S`.

The chain means *R*₁, where

- *R*ₙ₊₁ = *b*, and
- *R*ᵢ = `match (if vᵢ in S then eᵢ else none) { some(x) => x; none => R`ᵢ₊₁` }`.

*Reading:* try the entries from the top. Skip an entry whose layer is
not active. Take the behavior of the first active layer that gives one;
a layer that gives `none` for this key passes it on. If no entry gives a
behavior, take the base behavior.

*Consequences:*

- Priority is the order of the entries. It does not depend on the order
  in which the keys holding the layers were pressed, nor on whether they
  were pressed at the same time (TVs 7.25, 7.26).
- A transparent entry hands the key to the next active layer, not
  straight to the base, so a layer toggled on below a held layer shows
  through where the held layer is transparent (TV 7.24).
- There are no layer numbers and no limit on the number of layers: the
  layers are an enumeration (TV 7.18).
- The chain is an expression, so the base or an entry may read state
  in the keymap: a program switches its base layout by matching on its
  own state in `over` (Examples, TV 7.22). A chain can also be combined
  with other expressions, as in a tri-layer written by hand (Examples,
  TV 7.19).
- An entry may also be an expression of type `Behavior`, which Rule 7.4
  makes `some` of it: such a layer is never transparent and hides every
  layer below it while it is active (TV 7.42).
- A chain stands only in the keymap, which reads state as its arguments
  (Rule 7.1); so the chain performs no effect, and Rules 7.10 and 7.11
  see every chain.
- The guard is a defined term so that a later revision can extend it,
  for example with a condition written on a layer (Open questions left).

### Rule 7.8: Scoped adds `[MVP stretch]`

A **scoped add** `scoped x += s` is a statement of a behavior or of a
function it calls. *x* is a shared state variable of type `Set<T>` and
*s* an expression of type `Set<T>`. It is a write of kind `writes`
(Rule 5.1).

A scoped add lives as long as a scoped write made at the same point
would (Rule 5.7): it belongs to the behavior that made it and ends when
that behavior finishes or is replaced. A behavior has at most one
scoped add per variable: a new scoped add of *x* by the same behavior
ends its earlier one.

The value of *x* at any moment is the union of the value Rule 5.7 gives
(the latest live scoped write of *x*, or its base value) and the sets of
all live scoped adds of *x*. `base_value(x)` is unchanged: it is the
base value alone.

When a behavior ends, its scoped adds end together with its scoped
writes (Rule 5.7): after its claims, before its deferred events go on.
Making a scoped add and ending one count as writes of *x* for every rule
that refers to writes (Rule 5.7).

*Reading:* a scoped add puts layers into the set while its owner lives
and takes them out when it ends, without touching what anyone else put
there. Unlike `+=` on a number, a second scoped add by the same behavior
does not accumulate: it replaces the first, as a second scoped write
does (TV 7.41). To hold two layers, add both in one set.

*Consequences:*

- A momentary layer is `scoped layers += {l}` and a wait for the release
  (Examples). Two keys holding one layer each keep it until both are
  released (TV 7.27); releasing a held layer that is also toggled on
  leaves it on (TV 7.28); a toggle or `to` written while a layer is
  held does not drop the held layer (TV 7.29).
- A behavior that becomes another, or taps one, ends its scoped add
  first, so a layer-tap that holds its layer from the start and is
  tapped quickly leaves no layer behind (TV 7.33).
- A lock reads `base_value`, so pressed while its layer is held, it
  keeps the layer after the hold ends (TV 7.35).
- A scoped add to a variable whose type is not a set is a type error
  (TV 7.17).
- A toggle that decides by the value of the set but writes from the
  base value (Examples) never turns a layer that another key holds into
  a toggled one (TV 7.40).

### Rule 7.9: Layer changes and activations `[MVP stretch]`

This rule adds nothing to the rules it cites; it states what they mean
for layers.

- A press is looked up in the layers active when it reaches the keymap
  (Rule 4.5): after any activation ahead of it has stopped deferring it,
  and with every write made before that moment (Rules 4.7, 5.7, 7.8).
- A layer change never affects an activation that has started: the
  release of a key goes to the activation its press started, whichever
  layers are active then (Rule 2.9).
- An activation that ends its scoped adds, by finishing, becoming
  another behavior or tapping one, ends them before the events it
  deferred go on (Rules 5.7, 7.8).

*Reading:* layers decide which behavior a press starts, and nothing
else.

*Consequences:* a key pressed during a layer-tap's undecided time is
looked up in the layer the layer-tap chose (TVs 7.31, 7.32). A key held
while its layer goes away still releases what it pressed (TV 7.30); no
table of the layer each key was pressed in is needed. Two events at the
same timestamp are taken in the order Rule 3.14 gives, so a layer key's
release before a press means the press is looked up without the layer
(TV 7.34).

### Rule 7.10: Checks on layer chains `[MVP stretch]`

For a layer chain `chain S { … } over b`:

- *S* not a shared state variable of a `Set` type is a static error;
- an entry's layer that is not a variant of *S*'s element type is a
  static error (Rule 6.6);
- the same layer in two entries of one chain is a static error: one
  layer with two maps is almost certainly a mistake, and the two maps
  can be written as one.

The following are reported as a **warning** (`unused_layer`):

- when the keymap has at least one chain over *S*, a variant of *S*'s
  element type that is the layer of no entry of any chain over *S*,
  reported at the first such chain (a set that no chain reads draws no
  warning);
- a layer block whose function the program never uses, reported at the
  block.

*Reading:* a chain must say clearly which layer it means at each place,
and a layer that the keymap never looks at is probably a mistake.

*Consequences:* a typo in a chain's layer, and a layer listed twice, are
caught (TVs 7.11, 7.12, 7.13). A layer block kept while it is being
written, or a variant used only as a marker (for example, read by an
indicator binding), draws a warning that `@expect(unused_layer, …)`
silences where it is intended (TVs 7.14, 7.15; Rule 6.25).

### Rule 7.11: Stuck elements of a set

Rule 6.22 is extended to a shared state variable *x* of type `Set<T>`
(a set type is not an enumerable type, so Rule 6.22 alone does not cover
it). There is one graph per element *e* of *T*, with two nodes: *e* in
the base value of *x* ("in"), and not in it ("out"). The initial node is
the one the initial value of *x* gives.

There is an edge from node *n* to the other node if some behavior *B*
can make a plain write of *x* which, evaluated at *n* as below, may put
*e* on the other side, where:

- if the write is made before *B*'s first `await` on its path, *B* is a
  resident behavior or a behavior the keymap can select at *n*: such a
  write happens in the step in which *B* starts, with the state in which
  it was selected;
- otherwise, *B* is a resident behavior or a behavior the keymap can
  select at either node, since the state may change while *B* waits.

*B* includes the behaviors it can become or tap and the functions it
calls, with the arguments of each use (as in Rule 6.22).

The value of an expression is evaluated, for *e*, to **in**, **out** or
**either**, at a node:

- `base_value(x)`: the node;
- `x`: at "in", **in**, or **either** if the program makes a scoped write
  of *x* (Rule 5.7), which may hide *e*; at "out", **either** if the
  program makes a scoped add of *x* that may hold *e*, **out** otherwise;
- a set written out whose elements are compile-time evaluable: **in** if
  *e* is among them, **out** otherwise;
- union, intersection and difference, and adding or removing an
  element: element by element from the values of the operands, **either**
  where an operand's **either** decides the result;
- `if c then p else q`, where *c* is decided at the node (it is
  `e in base_value(x)`, or `e in x` where `x` evaluates to **in** or
  **out**, or their negation, or compile-time evaluable): the value of
  the branch *c* selects; otherwise **either**, unless both branches
  have the same value;
- anything else: **either**.

A value that is **out** or **either** may put *e* out; **in** or
**either** may put it in.

Whether the keymap can select *B* at a node is decided for each input
source separately, with that input source known and functions such as
base and layer blocks evaluated on it. Conditions on shared state are
decided as far as the node decides them (`e in x` as `x` evaluates
above); every other condition on shared state, including the guards of
entries for layers other than *e*, is taken as possibly true and
possibly false. A layer chain can thus select a behavior of an entry
only if every entry above it can be skipped or is transparent for that
input source.

A node reachable from the initial node from which the initial node is
not reachable is a **stuck state**, reported as a **warning**
(`stuck_state`) at the declaration of *x*, naming *e*.

*Reading:* for each layer, ask whether some key can turn it on and,
once it is on, whether some key can still turn it off.

*Consequences:*

- A toggle into a layer whose own map covers the toggle key, with no
  other way out, is reported (TV 7.36); a way out in a layer above it
  (TV 7.37), or a toggle key the layer leaves transparent (TV 7.44), is
  enough to silence it.
- The analysis is linear in the number of elements, so a program with
  forty layers is checked as easily as one with three (TV 7.18), as
  Principle 1.12 asks.
- Every approximation adds edges, never removes them. So a warning's
  "no way back" is real: no behavior can turn the element back once the
  stuck node is reached. Whether that node can be reached at all may be
  an artifact of the approximation.
- Writes that depend on the current set, such as a toggle, are
  evaluated element by element instead of being taken as any value.
  Otherwise one toggle anywhere would connect every node, and no layer
  would ever be reported.
- The rule applies to every set-typed shared state, not only to layer
  sets.

## Examples

All syntax is illustrative. The keyboard declares one layout:

```
layout ansi {
  K00 K01 K02 K03 K04 K05
  K10 K11 K12 K13 K14 K15
  _   _   T0  T1  _   _
}
```

and an encoder `E0`.

**Layers, from declaration to keymap.** `game` sits below `nav` in the
chain, so `nav` still works while `game` is on. `K05` toggles `game`,
and `game` is transparent there, so the same key turns it off. `toggle`
decides by the value of `layers`, so pressed while its layer is held it
does nothing lasting; it writes from the base value, so it never turns
a layer held by another key into a toggled one. `lock` decides by the
base value, so pressed while its layer is held it keeps the layer. Set
operators are spelled `∪` and `∖` here; their spelling is ch. 10's.

```
type Layer = nav | sym | game
state layers: Set<Layer> = {}

behavior momentary(l: Layer) ! await, writes {
  scoped layers += {l}
  match await { release(self) => () }
}                                         // the scoped add ends here

behavior toggle(l: Layer) ! reads, writes {
  layers := if l in layers then base_value(layers) ∖ {l}
            else base_value(layers) ∪ {l}
}

behavior to(l: Layer) ! writes { layers := {l} }

behavior lock(l: Layer) ! reads, writes {
  layers := if l in base_value(layers) then base_value(layers) ∖ {l}
            else base_value(layers) ∪ {l}
}

base main_keys {
  grid ansi {
    Q  W  E  R  T  toggle(game)
    A  S  D  F  G  H
    _  _  tap_or_hold(tap: Space, hold: momentary(nav), term: 200ms)  momentary(sym)  _  _
  }
  E0.cw  => VolumeUp
  E0.ccw => VolumeDown
}

layer nav_keys {
  grid ansi {
    none  none  Up    none   none  none
    none  Left  Down  Right  none  none
    _     _     none  none   _     _
  }
  E0.cw  => PageDown
  E0.ccw => PageUp
}

layer sym_keys {
  grid ansi {
    N1    N2    N3    N4    N5    none
    none  none  none  none  none  none
    _     _     none  none  _     _
  }
  _ => none                               // the encoder keeps its base behavior
}

layer game_keys {
  T0 => Space                             // no tap-hold while gaming
  _  => none
}

keymap(src) = chain layers {
  sym  => sym_keys(src)
  nav  => nav_keys(src)
  game => game_keys(src)
} over main_keys(src)
```

`tap_or_hold` is ch. 5's; layer-tap is `tap_or_hold` with a momentary
layer as its hold. The library needs to know nothing about `Layer`.

**A function over keys, as a grid.**

```
type Hand = left | right
fn hand(k: PhysicalKey) -> Hand = match k {
  grid ansi {
    left  left  left  right  right  right
    left  left  left  right  right  right
    _     _     left  right  _      _
  }
}
```

**A tri-layer, written by hand.** `adjust_keys` is used while `nav` and
`sym` are both active, whichever was pressed first. The chain is an
expression, so it is the fallback here.

```
layer adjust_keys { K00 => bootloader(); _ => none }

fn pick(top: Option<Behavior>, rest: Behavior) -> Behavior =
  match top { some(b) => b; none => rest }

keymap(src) = pick(
  if nav in layers && sym in layers then adjust_keys(src) else none,
  chain layers {
    sym  => sym_keys(src)
    nav  => nav_keys(src)
    game => game_keys(src)
  } over main_keys(src))
```

**Switching the base layout with a state of one's own.** The fallback of
a chain is any behavior, so it can depend on state the program declares.
`qwerty_keys` and `colemak_keys` are base blocks like `main_keys`.

```
type Alpha = qwerty | colemak
state alpha: Alpha = qwerty
behavior use_alpha(a: Alpha) ! writes { alpha := a }

keymap(src) = chain layers {
  sym  => sym_keys(src)
  nav  => nav_keys(src)
  game => game_keys(src)
} over match alpha { qwerty => qwerty_keys(src); colemak => colemak_keys(src) }
```

## Negative examples

- A grid with a row of the wrong length, or a cell where the layout has
  a gap (TVs 7.3, 7.4).
- A key given twice in one block, once in a grid and once as an entry
  (TV 7.5).
- A layer block that forgets a key and has no `_` branch (TV 7.10).
- A base block with a `none` branch (TV 7.9).
- A chain whose entry names a layer of another type, a chain that names
  one layer twice, a chain over a state that is not a set (TVs 7.11,
  7.12, 7.13).
- A layer entry from a function that returns `Option<HostKey>` (TV 7.8).
- A scoped add to a variable that is not a set (TV 7.17).
- A misspelled key name in a pattern (TV 7.43); two keymap declarations
  (TV 7.47).
- A layer block whose entries read state (TV 7.21).
- Warned: a layer never used in the chain, a layer block never used
  (TV 7.14); a layer that can be toggled on but never off (TV 7.36).

## Test vectors

Notation as in earlier chapters: `kb{…}` is a keyboard report change,
`cc{…}` a consumer report change, `—` means no output, outputs in one
cell joined by "then" are output in that order, times are in
milliseconds. A static vector shows only the declarations that matter;
blocks it shows are complete unless they end with `…`. `tap_or_hold` is
ch. 5's; `momentary`, `toggle`, `to` and `lock` are as in the Examples.
Unless a vector says otherwise, the keyboard has the keys `K0`–`K9`
and an encoder `E0`, and one layout listing the keys in order.

The dynamic vectors use this program unless they say otherwise:

```
type Layer = nav | sym | num
state layers: Set<Layer> = {}

base main_keys {
  K0 => momentary(nav)
  K1 => momentary(sym)
  K2 => A
  K3 => B
  K4 => toggle(num)
  K5 => momentary(nav)
  K6 => toggle(nav)
  K7 => to(nav)
  K8 => tap_or_hold(tap: Space, hold: momentary(nav), term: 200ms)
  K9 => lock(nav)
  E0.cw  => VolumeUp
  E0.ccw => VolumeDown
}
layer nav_keys { K2 => Left; E0.cw => PageDown; _ => none }
layer sym_keys { K2 => N1; K3 => N2; _ => none }
layer num_keys { K2 => N7; K3 => N8; _ => none }

keymap(src) = chain layers {
  sym => sym_keys(src)
  nav => nav_keys(src)
  num => num_keys(src)
} over main_keys(src)
```

So `K2` shows the highest active layer (`N1` for `sym`, `Left` for
`nav`, `N7` for `num`, `A` for none), and `K3` is transparent in `nav`.

### TV 7.1 — Entries name keys *(static)* `[MVP core]`

```
keymap {
  K0 => A
  K1 => LShift + N1
  K2 => tap_or_hold(tap: Escape, hold: LCtrl, term: 200ms)
  K3 => B; K4 => C; K5 => D; K6 => E; K7 => F; K8 => G; K9 => H
  E0.cw  => VolumeUp
  E0.ccw => VolumeDown
}
```

Expected: **accepted** — `K0` stands for `key(K0)`, and every input
source has an entry. Follows from: Rules 7.1, 7.2, 6.7.

### TV 7.2 — A function over keys as a grid *(static)* `[MVP core]`

The layout and `hand` of the Examples.

Expected: **accepted** — the grid has the layout's shape, and its cells
give one branch for each of the fourteen keys, so the `match` is
exhaustive. Follows from: Rules 7.3, 6.15.

### TV 7.3 — A grid row of the wrong length *(static)* `[MVP core]`

The layout of the Examples, and:

```
base main_keys {
  grid ansi {
    Q  W  E  R  T  Y
    A  S  D  F  G
    _  _  Space  Enter  _  _
  }
  E0.cw => VolumeUp; E0.ccw => VolumeDown
}
```

Expected: **error** — row 2 has five cells where `ansi` has six. Follows
from: Rule 7.3.

### TV 7.4 — A cell where the layout has a gap *(static)* `[MVP core]`

As TV 7.3, with the second row `A S D F G H` and the third row
`Tab _ Space Enter _ _`.

Expected: **error** — row 3 has a cell, `Tab`, where `ansi` has a gap.
Follows from: Rule 7.3.

### TV 7.5 — A key in a grid and in an entry *(static)* `[MVP core]`

As TV 7.3, with the second row `A S D F G H`, and one more branch
`K12 => Escape` after the grid.

Expected: **error** — `K12` has two keymap entries in `main_keys`: the
grid's cell `D` and `Escape`. Follows from: Rules 7.3, 6.17.

### TV 7.6 — A grid and a later branch in a function *(static)*

```
fn hand2(k: PhysicalKey) -> Hand = match k {
  grid ansi { … }                       // as `hand` in the Examples
  K00 => right
}
```

Expected: **warning** `unreachable` — the grid already has a branch for
`K00`. Follows from: Rules 7.3, 6.15.

### TV 7.7 — An entry coerces to an option *(static)* `[MVP stretch]`

```
layer nav_keys { K2 => Left; K3 => LCtrl + C; K4 => momentary(sym); _ => none }
```

Expected: **accepted** — `Left` and `LCtrl + C` coerce through `Output`
and `Behavior` to `Option<Behavior>`, and so does the behavior value
`momentary(sym)`. Follows from: Rules 7.4, 7.6, 6.7.

### TV 7.8 — An option already built is not converted *(static)* `[MVP stretch]`

```
fn maybe_left() -> Option<HostKey> = some(Left)
layer nav_keys { K2 => maybe_left(); _ => none }
```

Expected: **error** — the entry has type `Option<HostKey>`, which is not
`Option<Behavior>`, and no coercion applies inside a value already
built. Follows from: Rules 7.4, 6.7.

### TV 7.9 — A base block with `none` *(static)* `[MVP core]`

```
base main_keys { K0 => none; _ => A }
```

Expected: **error** — the branch has type `Option<…>`, but a base block
gives a `Behavior`. Follows from: Rule 7.5.

### TV 7.10 — A layer block that forgets a key *(static)* `[MVP stretch]`

```
layer nav_keys { K0 => none; K1 => none; K2 => Left; K3 => none; K4 => none
                 K5 => none; K6 => none; K7 => none; K8 => none
                 E0.cw => PageDown; E0.ccw => none }
```

Expected: **error** — the `match` does not cover `K9`. Follows from:
Rules 7.6, 6.15.

### TV 7.11 — A chain entry of another type *(static)* `[MVP stretch]`

```
type Layer = nav | sym
type Mode = mac | win
state layers: Set<Layer> = {}
keymap(src) = chain layers { nav => nav_keys(src); mac => mac_keys(src) } over main_keys(src)
```

Expected: **error** — `mac` is not a variant of `Layer`. Follows from:
Rules 7.10, 6.6.

### TV 7.12 — A layer listed twice *(static)* `[MVP stretch]`

```
keymap(src) = chain layers {
  nav => nav_keys(src)
  sym => sym_keys(src)
  nav => num_keys(src)
} over main_keys(src)
```

Expected: **error** — `nav` is the layer of two entries. Follows from:
Rule 7.10.

### TV 7.13 — A chain over a state that is not a set *(static)* `[MVP stretch]`

```
type Layer = nav | sym
state current: Layer = nav
keymap(src) = chain current { nav => nav_keys(src) } over main_keys(src)
```

Expected: **error** — `current` is not of a `Set` type. Follows from:
Rule 7.10.

### TV 7.14 — A layer the keymap never looks at *(static)* `[MVP stretch]`

```
type Layer = nav | sym | num
state layers: Set<Layer> = {}
layer draft_keys { K2 => Home; _ => none }
keymap(src) = chain layers { sym => sym_keys(src); nav => nav_keys(src) } over main_keys(src)
```

Expected: **warning** `unused_layer`, twice — at the chain, for `num`,
which no entry names, and at `draft_keys`, which nothing uses. Follows
from: Rule 7.10.

### TV 7.15 — A marker layer, intended *(static)* `[MVP stretch]`

```
type Layer = nav | sym | caps
state layers: Set<Layer> = {}
bind CapsInd = caps in layers           // K9 => toggle(caps) in main_keys
@expect(unused_layer, reason: "caps only lights the indicator")
keymap(src) = chain layers { sym => sym_keys(src); nav => nav_keys(src) } over main_keys(src)
```

Expected: **accepted**, with no warning. Follows from: Rules 7.10, 6.25.

### TV 7.16 — No layers at all *(static)* `[MVP core]`

```
base main_keys { … }                    // complete
keymap(src) = main_keys(src)
```

Expected: **accepted** — a keymap needs no layer set or chain. Follows
from: Rules 7.1, 7.5.

### TV 7.17 — A scoped add to a variable that is not a set *(static)* `[MVP stretch]`

```
type Mode = mac | win
state mode: Mode = mac
behavior hold_win() ! await, writes { scoped mode += {win}; match await { release(self) => () } }
```

Expected: **error** — `mode` is of type `Mode`, not of a `Set` type. Follows from:
Rule 7.8.

### TV 7.18 — Forty layers *(static)*

```
type Layer = l0 | l1 | … | l39
state layers: Set<Layer> = {}
// layer blocks k0 … k39, each transparent except for K2
keymap(src) = chain layers { l0 => k0(src); …; l39 => k39(src) } over main_keys(src)
// main_keys: K0 => toggle(l39); K1 => momentary(l0); …
```

Expected: **accepted**, with no warning. There is no limit on layers,
and Rule 7.11 checks each of the forty elements alone (eighty nodes),
not the 2⁴⁰ values of the set: `l39` can be turned off by `K0`, which
every layer leaves transparent, and the other layers are only held.
Follows from: Rules 7.7, 7.11, 6.2.

### TV 7.19 — A tri-layer written by hand *(static)* `[MVP stretch]`

The tri-layer of the Examples.

Expected: **accepted** — `pick` and the layer blocks are pure functions,
`else none` is a coercion site of type `Option<Behavior>`, and the chain
is an expression of type `Behavior`. Follows from: Rules 7.1, 7.6, 7.7,
6.7, 5.5.

### TV 7.20 — A mapping returns its result without `some` *(static)*

```
mapping shift_bspc(c, mods) =
  if c == kb(Backspace) && LShift in mods then kb(Delete) else c
```

Expected: **accepted** — the result type is `Option<Output>`, and both
branches coerce: `kb(Delete)` to `some(kb(Delete))`, `c` to `some(c)`.
Follows from: Rules 7.4, 6.19.

### TV 7.21 — A block that reads state *(static)* `[MVP stretch]`

```
state mac: bool = false
base main_keys { K0 => if mac then LGui else LCtrl; _ => A }
keymap(src) = main_keys(src)
```

Expected: **error** — `main_keys` reads `mac`, so it has the effect
`reads`, and the keymap may call only pure functions. Follows from:
Rules 7.1, 7.5, 5.5 (compare TV 5.6).

### TV 7.22 — A fallback that reads state *(static)* `[MVP stretch]`

The base switching of the Examples.

Expected: **accepted** — `alpha` is read in the keymap itself, and
`qwerty_keys` and `colemak_keys` are pure. Follows from: Rules 7.1, 7.7.

### TV 7.23 — Transparent to the base *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K2   | kb{Left}        |
| 20     | release K2 | kb{}            |
| 30     | press K3   | kb{B}           |
| 40     | release K3 | kb{}            |
| 50     | release K0 | —               |

`nav` gives `none` for `K3`, and no other layer is active. Follows from:
Rules 7.6, 7.7.

### TV 7.24 — Transparent to the next active layer *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K4   | —               |
| 10     | release K4 | —               |
| 20     | press K0   | —               |
| 30     | press K3   | kb{N8}          |
| 40     | release K3 | kb{}            |
| 50     | press K2   | kb{Left}        |
| 60     | release K2 | kb{}            |
| 70     | release K0 | —               |

`num` is toggled on, `nav` held. For `K3`, `nav` is transparent and the
lookup goes on to `num`, which is below it in the chain. Follows from:
Rules 7.7, 7.8.

### TV 7.25 — Priority does not depend on press order *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K1   | —               |
| 20     | press K2   | kb{N1}          |
| 30     | release K2 | kb{}            |
| 40     | release K0 | —               |
| 50     | release K1 | —               |
| 60     | press K1   | —               |
| 70     | press K0   | —               |
| 80     | press K2   | kb{N1}          |
| 90     | release K2 | kb{}            |
| 100    | release K0 | —               |
| 110    | release K1 | —               |

`sym` is above `nav` in the chain, whichever was pressed first. Follows
from: Rule 7.7.

### TV 7.26 — Two layer keys at the same timestamp *(dynamic)* `[MVP stretch]`

| t (ms) | input              | expected output |
|-------:|--------------------|-----------------|
| 0      | press K0, press K1 | —               |
| 20     | press K2           | kb{N1}          |
| 30     | release K2         | kb{}            |

Whatever order Rule 3.14 gives the two presses, both layers are active
at 20 and `sym` wins. Follows from: Rules 7.7, 3.14.

### TV 7.27 — Two keys hold one layer *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K5   | —               |
| 20     | release K0 | —               |
| 30     | press K2   | kb{Left}        |
| 40     | release K2 | kb{}            |
| 50     | release K5 | —               |
| 60     | press K2   | kb{A}           |
| 70     | release K2 | kb{}            |

At 20, `K0`'s scoped add ends, but `K5`'s still holds `nav`. Follows
from: Rule 7.8.

### TV 7.28 — Releasing a held layer that is also toggled on *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K6   | —               |
| 10     | release K6 | —               |
| 20     | press K0   | —               |
| 30     | release K0 | —               |
| 40     | press K2   | kb{Left}        |
| 50     | release K2 | kb{}            |

At 0, `toggle(nav)` puts `nav` in the base value. `K0`'s scoped add of
`nav` ends at 30; `nav` is still in the base value. Follows from:
Rule 7.8.

### TV 7.29 — `to` while a layer is held *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K4   | —               |
| 10     | release K4 | —               |
| 20     | press K1   | —               |
| 30     | press K7   | —               |
| 40     | release K7 | —               |
| 50     | press K2   | kb{N1}          |
| 60     | release K2 | kb{}            |
| 70     | release K1 | —               |
| 80     | press K3   | kb{B}           |
| 90     | release K3 | kb{}            |

At 30, `to(nav)` sets the base value to `{nav}`, removing `num`; `K1`'s
scoped add of `sym` is untouched, so at 50 the layers are `{nav, sym}`.
At 80 only `nav` is active, which is transparent for `K3`, and `num` is
gone. Follows from: Rules 7.7, 7.8.

### TV 7.30 — A key held while its layer goes away *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K2   | kb{Left}        |
| 20     | release K0 | —               |
| 30     | release K2 | kb{}            |

The release of `K2` goes to the activation of `Left`, which ends its
claim; `A` is never involved. Follows from: Rules 7.9, 2.9.

### TV 7.31 — A key pressed during a layer-tap's term *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K8   | —               |
| 50     | press K2   | —               |
| 200    | (timer)    | kb{Left}        |
| 260    | release K2 | kb{}            |
| 300    | release K8 | —               |

At 200, `K8` becomes `momentary(nav)`, which adds `nav`; only then does
the deferred press of `K2` go on and reach the keymap. Follows from:
Rules 7.9, 7.8, 4.7, 4.10.

### TV 7.32 — A layer-tap released exactly at its term *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output                 |
|-------:|------------|---------------------------------|
| 0      | press K8   | —                               |
| 50     | press K2   | —                               |
| 200    | release K8 | kb{Space} then kb{} then kb{A}  |
| 210    | release K2 | kb{}                            |

The release at exactly 200 comes before the timer (Rule 4.4), so `K8`
taps `Space`. No layer was added, and the deferred press of `K2` is
looked up with no layer active. Follows from: Rules 7.9, 4.4, 4.7,
4.11.

### TV 7.33 — A quick layer-tap leaves no layer *(dynamic)* `[MVP stretch]`

Setup: a layer-tap that holds its layer from the start, as ch. 5's
`layer_tap` does, and `K8 => layer_tap(nav, tap: Space, term: 200ms)`.

```
behavior layer_tap(l: Layer, tap t: Behavior, term d: Duration) ! await, writes, t {
  scoped layers += {l}
  match await {
    release(self) => tap t
    after(d)      => match await { release(self) => () }
  }
}
```

| t (ms) | input      | expected output     |
|-------:|------------|---------------------|
| 0      | press K8   | —                   |
| 50     | press K2   | kb{Left}            |
| 60     | release K2 | kb{}                |
| 100    | release K8 | kb{Space} then kb{} |
| 150    | press K2   | kb{A}               |
| 160    | release K2 | kb{}                |

At 50, `nav` is active. At 100, `tap Space` replaces `layer_tap`'s
behavior, which ends its scoped add before `Space` is tapped. Follows
from: Rules 7.8, 4.11.

### TV 7.34 — A release and a press at the same timestamp *(dynamic)* `[MVP stretch]`

| t (ms) | input                | expected output |
|-------:|----------------------|-----------------|
| 0      | press K0             | —               |
| 100    | release K0, press K2 | kb{A}           |
| 150    | release K2           | kb{}            |

The release comes first (Rule 3.14), so `K0`'s scoped add ends before
`K2` is looked up. Follows from: Rules 7.9, 7.8, 3.14.

### TV 7.35 — Locking the layer being held *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K0   | —               |
| 10     | press K9   | —               |
| 20     | release K9 | —               |
| 30     | release K0 | —               |
| 40     | press K2   | kb{Left}        |
| 50     | release K2 | kb{}            |

At 10, `lock(nav)` reads the base value, `{}`, and adds `nav` to it.
`toggle(nav)` would have seen `nav` in the value of `layers` and written
the base value without it, which changes nothing. Follows
from: Rule 7.8.

### TV 7.36 — A layer with no way out *(static)*

```
type Layer = nav | game
state layers: Set<Layer> = {}
base main_keys { K0 => momentary(nav); K1 => toggle(game); _ => A }
layer nav_keys { K2 => Left; _ => none }
layer game_keys { K1 => Space; _ => none }
keymap(src) = chain layers { game => game_keys(src); nav => nav_keys(src) } over main_keys(src)
```

Expected: **warning** `stuck_state`, at `layers`, naming `game`. At
"out", `toggle(game)` can be selected and may put `game` in. At "in",
`game`'s entry is tried first, and it gives `Space` for `K1`, so
`toggle(game)` cannot be selected, and no other behavior removes
`game`. (`nav` is not stuck: its only write is a scoped add.) Follows
from: Rule 7.11.

### TV 7.37 — A way out from a layer above *(static)*

As TV 7.36, with the chain `{ nav => nav_keys(src); game => game_keys(src) }`
and `nav_keys` given `K1 => toggle(game)`.

Expected: **accepted**, with no warning. At "in", `nav`'s guard may be
true and its entry is above `game`'s, so `toggle(game)` can be selected
there, and its write, evaluated at "in", is **out**. Follows from:
Rule 7.11.

### TV 7.38 — No input *(dynamic)* `[MVP core]`

With the dynamic vectors' program and no input events, there is no
output, and `layers` stays `{}`. Follows from: Rules 7.1, 7.8.

### TV 7.39 — An encoder under a layer *(dynamic)* `[MVP stretch]`

| t (ms) | input         | expected output          |
|-------:|---------------|--------------------------|
| 0      | press K0      | —                        |
| 10     | step(E0, cw)  | kb{PageDown} then kb{}   |
| 20     | step(E0, ccw) | cc{VolumeDown} then cc{} |
| 30     | release K0    | —                        |

Encoder directions are input sources like keys: `nav` gives `PageDown`
for `E0.cw` and is transparent for `E0.ccw`. Follows from: Rules 7.2,
7.7, 2.9.

### TV 7.40 — A toggle while another layer is held *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | —               |
| 10     | press K4   | —               |
| 20     | release K4 | —               |
| 30     | release K1 | —               |
| 40     | press K2   | kb{N7}          |
| 50     | release K2 | kb{}            |

At 10, `toggle(num)` writes the base value with `num` added, `{num}`;
`sym`, held by `K1`, is not written into it. At 40 only `num` is active.
Follows from: Rule 7.8.

### TV 7.41 — A second scoped add replaces the first *(dynamic)* `[MVP stretch]`

Setup:

```
behavior shift_layer() ! await, writes {
  scoped layers += {nav}
  match await {
    release(self) => ()
    after(100ms)  => { scoped layers += {num}; match await { release(self) => () } }
  }
}
```

`K9 => shift_layer()`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K9   | —               |
| 50     | press K2   | kb{Left}        |
| 60     | release K2 | kb{}            |
| 150    | press K2   | kb{N7}          |
| 160    | release K2 | kb{}            |
| 200    | release K9 | —               |

At 100 the second scoped add ends the first, so `nav` is no longer
active and `num` is. Follows from: Rule 7.8.

### TV 7.42 — An entry that is never transparent *(dynamic)* `[MVP stretch]`

Setup: the chain's first entry is `sym => main_keys(src)`.

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K1   | —               |
| 10     | press K0   | —               |
| 20     | press K2   | kb{A}           |
| 30     | release K2 | kb{}            |

`main_keys(src)` is a `Behavior`, made `some` of it, so `sym` gives a
behavior for every key and hides `nav`. Follows from: Rules 7.7, 7.4.

### TV 7.43 — An unknown key name *(static)* `[MVP core]`

```
base main_keys { K2 => A; K99 => B; _ => C }
```

Expected: **error** — `K99` is not a physical key, and its branch does
not use it as a variable. Follows from: Rule 7.2.

### TV 7.44 — A toggle key the layer leaves transparent *(static)*

As TV 7.36, with `layer game_keys { K2 => Space; _ => none }`.

Expected: **accepted**, with no warning. At "in", `game`'s entry is
transparent for `K1`, `nav`'s may be skipped, and `toggle(game)` in
`main_keys` can be selected; its write, evaluated at "in", is **out**.
Follows from: Rule 7.11.

### TV 7.45 — A layer key and another key at the same timestamp *(dynamic)* `[MVP stretch]`

| t (ms) | input              | expected output |
|-------:|--------------------|-----------------|
| 0      | press K0, press K2 | kb{Left}        |
| 10     | release K2         | kb{}            |
| 20     | release K0         | —               |
| 30     | press K5, press K2 | kb{A}           |
| 40     | release K2         | kb{}            |
| 50     | release K5         | —               |

Presses at one timestamp are taken in the order the keys are declared
(Rule 3.14): `K0` before `K2`, so `nav` is active when `K2` is looked
up; `K2` before `K5`, so it is not. Follows from: Rules 7.9, 3.14.

### TV 7.46 — A key pressed exactly at a layer-tap's term *(dynamic)* `[MVP stretch]`

| t (ms) | input      | expected output |
|-------:|------------|-----------------|
| 0      | press K8   | —               |
| 200    | press K2   | kb{Left}        |
| 260    | release K2 | kb{}            |
| 300    | release K8 | —               |

At 200 the press comes before the timer (Rule 4.4), and `K8`'s
deferring wait defers it; then the timer makes `K8` become
`momentary(nav)`, and the press is looked up with `nav` active. Follows
from: Rules 7.9, 4.4, 4.7, 4.10.

### TV 7.47 — Two keymap declarations *(static)* `[MVP core]`

```
keymap { … }                            // complete
keymap(src) = main_keys(src)
```

Expected: **error** — a program has exactly one keymap declaration.
Follows from: Rule 7.1.

### TV 7.48 — A value where an option is expected *(static)* `[MVP core]`

```
fn home_key() -> Option<HostKey> = Home
```

Expected: **accepted** — `Home` coerces to `some(Home)`. Follows from:
Rule 7.4.

## MVP

Core: keymap declarations, keys as patterns, grids, the coercion to
options and base blocks (Rules 7.1–7.5): a fixed keymap is written with
them. Stretch: layer blocks, layer chains, scoped adds, the account of
layer changes and the checks on chains (Rules 7.6–7.10). Not in the
MVP: the stuck-element warning (Rule 7.11), like Rule 6.22.

## Decisions and Claude's calls

*Decided with the owner:*

- **Layers are a set, with priority by position** (Rules 7.7, 7.8).
  Considered: one layer variable whose newest scoped write wins (the
  examples of ch. 5); a set with fixed priority; one `bool` per layer;
  a stack with a set view. The set was chosen because the same keys
  held give the same layer whatever the order or timing of their
  presses, which is what a keymap as a function of state means; the
  union of scoped adds keeps every case ch. 5 fixed with scoped writes.
  Its cost is one new form, the scoped add, which ch. 5 foresaw.
  Priority is the order of a chain, not a number and not the order of
  an enumeration's variants.
- **Layer blocks are ordinary exhaustive `match`es** (Rule 7.6). The
  owner preferred not to give layers a special, partial `match`, since
  writing every key is not a burden. Transparency is `none`, through a
  new coercion row *T* → `Option<T>` (Rule 7.4), chosen for the
  simplicity of the language over a dedicated type with a clearer name.
  `none` means transparent, which is the opposite of what a "none" key
  means in some existing firmware; the behavior that does nothing gets
  another name (`noop`, ch. 8). Transparency falls to the next active layer.
- **The base is fixed** (Rule 7.7). There is no default-layer notion and
  no second state. A program that switches its base layout matches on
  its own state in the chain's fallback (Examples).
- **No conditional layers in this revision.** A tri-layer is written by
  hand around a chain (Examples). Adding conditions later must not break
  programs, which this chapter ensures by keeping blocks as ordinary
  functions separate from the chain, and by defining the guard as a term
  (Rule 7.7).
- **The behaviors that write layers are user code.** A library cannot
  name a program's layer type or layer set without generics or module
  parameters, and the owner preferred not to make layers special
  (predefined names) to work around that. `momentary`, `toggle`, `to`
  and `lock` are short (Examples). The standard library (ch. 8) provides
  behaviors that take behaviors as arguments, such as `tap_or_hold`,
  which need nothing from layers. A one-shot layer is writable with
  existing features (the behavior lets the next press pass, so it is
  looked up with the layer, and ends when that key is released); ch. 8
  writes one as an example rather than a library behavior.
- **Grids are a general form of `match`** (Rule 7.3), so they also
  write functions over keys (ch. 6 left this to ch. 7).
- **A dedicated syntax for chains** (Rule 7.7). Considered: lists in the
  language, compile-time-only lists, the source order of blocks, numeric
  priorities, and writing every chain by hand. Ordinary lists were
  declined in ch. 6. Compile-time lists would not make layer chains
  shorter, since each layer must be paired with its map, and their other
  uses are small (fixed sequences are behavior bodies; tap dances nest;
  combo keys are sets). If compile-time lists come later, the chain can
  be redefined as sugar over a library function without breaking
  programs.
- **Chain entries pair a layer and a map explicitly** (`nav =>
  nav_keys(src)`). A block named like its variant would clash with the
  variant (Rule 6.17), and matching names would be an implicit rule.
- **No combo declarations in this revision.** Combos are written as
  behaviors in blocks (ch. 4's `combo2`); ch. 4's "translation of combo
  declarations" is left open.
- **Checks** (Rules 7.10, 7.11). Three errors (a non-set layer set, a
  layer of another type, a layer listed twice; grid shapes in Rule 7.3)
  and the warning `unused_layer`. Rule 6.22 is refined for sets: one
  graph per element, with writes evaluated element by element. Checking
  the values of the set would grow as 2ⁿ, and taking a toggle's write as
  "any value" would never report anything.

*Claude's calls:*

- The keymap forms (Rule 7.1), and the chain as an **expression** with
  `(src)` in each entry. The approved sketch, `keymap = layers [nav =>
  nav_keys, …] over main_keys`, named functions; but a function that
  reads state cannot be called by the keymap (Rule 5.5), so a base
  switched by the program's own state could not be named there. With
  expressions, the fallback can be `match alpha { … }` and the chain can
  be combined with other expressions.
- A physical key name as a pattern on `InputSource` (Rule 7.2), as a
  general rule of patterns, not of keymaps.
- Grid details (Rule 7.3): gaps written in the grid where the layout has
  them; a grid gives only branches, mixed freely with others; the layout
  named, optional when there is one.
- Scoped adds take a set (`+= {l}`), live as scoped writes do, and one
  per behavior and variable (Rule 7.8).
- Base and layer blocks are spelled `base` and `layer`, as functions
  with fixed signatures (Rules 7.5, 7.6).
- `unused_layer` covers both unused variants and unused blocks; it is
  reported at the chain and at the block (Rule 7.10).
- Rule 7.9 restates earlier rules for layers instead of adding any.
- A chain is allowed only in the keymap, so that it never performs an
  effect and every chain is seen by Rules 7.10 and 7.11 (Rule 7.7).
- A name in a pattern on keys that is not a key and is not used as a
  variable is an error (Rule 7.2), so that a misspelled key does not
  silently match everything.
- The Examples' `toggle` decides by the value of the set and writes
  from the base value, so it never turns a held layer into a toggled
  one; `lock` decides by the base value (Examples, TVs 7.35, 7.40).
- Rule 7.11 distinguishes writes made before a behavior's first
  `await` (they happen with the state the behavior was selected in)
  from later ones (they may happen in any state), and reads `x` at "in"
  as possibly hiding *e* only if the program has a scoped write of *x*.
- The translation of a chain is shown as nested `match`es; an
  implementation may compile it in any way with the same results, and
  findings are reported at the blocks and chains as written, not at the
  translation.
- MVP tags: everything needed for a fixed keymap is core, including
  grids and the coercion to options; layers are stretch.
- Revisions to earlier chapters: Rule 5.7 refers to scoped adds; Rule
  6.7 gains the row of Rule 7.4; Rule 6.15 refers to Rules 7.2 and 7.3;
  Rule 6.20 gains the new checks; Rule 6.22 refers to Rule 7.11. Ch. 2's
  tri-layer with one `bool` per layer remains valid code and is left as
  it is; ch. 5's and ch. 6's examples with one layer variable remain
  valid as examples of scoped writes.

## Open questions left

- Conditions on layers (for example `layer adjust when nav in layers &&
  sym in layers`), extending the guard (Rule 7.7). If the condition is
  introduced with a keyword such as `when`, ch. 10 should reserve it now
  or make it contextual, so that adding it breaks no program.
- Combo declarations, translated into nested behaviors (ch. 4), and
  whether they can be limited to some layers.
- Compile-time lists, and a chain redefined as sugar over a library
  function (Decisions).
- Module parameters (ch. 9), with which the standard library could
  provide `momentary`, `toggle`, `to` and `lock` for a program's own
  layer type and set.
- Whether the standard library offers a one-shot layer, and the name of
  the behavior that does nothing: settled in ch. 8 (an example, not a
  library behavior; `noop`).
- Spellings: `grid`, `base`, `layer`, `chain … over`, `scoped +=`, set
  operators, the gap marker (ch. 10).
- Choosing among several layouts in a grid when a keyboard has more than
  one (ch. 9, with Rule 3.8).
