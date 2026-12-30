# 7. Types and static analysis

## Overview

Chapters 3–6 used values, functions and types informally: durations,
key intents, `Bool` state, behaviors passed as arguments, effect lists.
This chapter fixes the core language they rest on, and lists every
check the compiler makes with its verdict (Principle 1.12).

The design in a few sentences:

- **Few types, all finite.** Four primitive types (`Bool`, `Int`,
  `Duration`, `()`), built-in types for what keyboards output, types
  generated from the hardware declaration, user-defined enumerations and
  records, and two built-in containers, `Set<T>` and `Option<T>`. There
  are no lists, no strings and no recursive types, so every value has a
  size known at compile time.
- **Values, not references.** Assigning or passing a value behaves as a
  copy. Nothing can change a value behind its owner's back; the only
  thing shared between parts of a program is declared shared state.
- **Types are inferred; interfaces are written.** Local variables and
  functions private to a module need no annotations. Exported functions
  and behaviors write their full signature, effects included. Where a
  body does not determine a single type, the compiler asks for an
  annotation instead of guessing.
- **No run-time errors in user code.** Integer and duration arithmetic
  saturates; division is only by a non-zero value known at compile time;
  there is no indexing. Every remaining kind of failure is a static
  error.
- **Functions are values known at compile time.** A function can be
  passed to a library, like a behavior, but cannot capture local
  variables and cannot be stored in shared state.
- **A catalog of analyses.** Each check has a scope that keeps it
  tractable and a verdict: error, warning, or resolved by rule. Warnings
  have names, can be silenced where they are intended, and can be
  promoted to errors.
- **Partial implementations reject what they lack.** An implementation
  that leaves out part of the language rejects programs that use that
  part, so it never compiles a program with part of its meaning
  dropped.
- **Memory is known at compile time.** Since values, behaviors and
  claims are bounded, the memory a program needs is known when it is
  built, and firmware built from an accepted program never runs out of
  memory.

The chapter also revises output mappings (ch. 5) to a simpler form: a
mapping turns one claim into at most one claim, and reads the modifiers
the current claims put in the keyboard report.

## Concepts

Terms from earlier chapters (behavior, activation, claim, output item,
key intent, shared state, effect list, keymap, output mapping, run, …)
are used as defined there.

- **Type** — a set of values together with the operations allowed on
  them. Every expression has exactly one type (Rule 7.6).
- **Primitive type** — `Bool`, `Int`, `Duration` or the unit type `()`
  (Rule 7.1).
- **Enumeration** — a user-defined type whose values are a fixed list of
  *variants*, each optionally carrying values (Rule 7.2).
- **Record** — a user-defined type whose values have named fields
  (Rule 7.2).
- **Enumerable type** — a type with few enough values to be used as the
  element type of a set: `Bool`, an enumeration whose variants carry no
  values, `HostKey`, `Modifier`, `ConsumerControl` and the hardware
  types (Rule 7.11).
- **Value semantics** — the rule that a value is never shared between two
  variables: assigning or passing it behaves as a copy (Rule 7.5).
- **Coercion** — the conversion of a value of one type to another, made
  by the language at a coercion site, from a fixed table (Rule 7.7).
- **Coercion site** — a position whose type is fixed by a written
  type, such as an argument of a function or behavior; Rule 7.7 lists
  them.
- **Exported** — visible to other modules (Rule 10.4); written `export`.
- **Compile-time evaluable** — an expression whose value the compiler
  computes (Rule 7.10).
- **Compile-time parameter** — a parameter whose argument must be
  compile-time evaluable (Rule 7.10); written `const`.
- **Saturation** — clamping a result that falls outside a type's range to
  the nearest end of the range (Rules 7.8, 7.9).
- **Finding** — the result of a check: an error, a warning, or "resolved
  by rule" (Principle 1.12).
- **Warning name** — the identifier of a kind of warning, used to silence
  or promote it (Rule 7.25).
- **Build report** — information the compiler gives about a program that
  is not a finding (Rule 7.24).

## Rules

### Rule 7.1: Types

Every type is one of:

| group | types | rule |
|-------|-------|------|
| primitive | `Bool`, `Int`, `Duration`, `()` | 7.1, 7.8, 7.9 |
| built-in key types | `HostKey`, `Modifier`, `ConsumerControl`, `KeyIntent`, `Output` | 7.3 |
| generated from keysets | `PhysicalKey`, `InputSource`, `Half`, and each keyset's `K.PhysicalKey`, `K.InputSource`, `K.Half` | 7.4, 10.8 |
| behaviors | `Behavior` | ch. 5, 6 |
| user-defined | enumerations, records | 7.2 |
| built-in containers | `Set<T>`, `Option<T>` | 7.11 |
| functions | `(T₁, …, Tₙ) -> T` | 7.13 |

`Bool` has the values `false` and `true`, listed in that order (the
order `for x in s` visits them, Rule 7.11); `()` has the single value
`()`, returned by functions that return nothing else. Types are
*nominal*: two user-defined types with the same structure are different
types. There is no subtyping. A program cannot define types with type
parameters; only `Set` and `Option` take one.

*Reading:* the language has a small, closed set of type forms. Two
records with the same fields are not interchangeable, and no type is a
special case of another. The only conversions are the few of Rule 7.7.

*Consequences:* every type a program uses is one of these forms, so the
size of every value is known (Rule 7.2) and every check in this chapter
works on a fixed set of cases. Generics can be added later: a program
that uses none is unaffected (Rule 7.6). Spellings are ch. 11's
(Rule 11.10).

### Rule 7.2: Enumerations and records

A program may declare:

- an **enumeration**, a type with a list of variants, each with a name
  and zero or more values of given types
  (`type Layer = Base | Nav | Sym;`;
  `type Step = Idle | Counting(Int);`);
- a **record**, a type with a list of named fields of given types
  (`type Tap = { count: Int, last: Option<KeyIntent> };`).

A type must not contain itself, directly or through other types
(through fields, variant values, `Set` or `Option`); a type that does is
a static error. A variant or field of type `Behavior` or of a function
type makes the enumeration or record a *compile-time type* (Rule 7.18).

*Reading:* enumerations are sum types, records are product types, as in
Rust, Swift or OCaml. No type may refer to itself, so there are no
linked lists or trees.

*Consequences:* every value of every type has a size bounded at compile
time and finitely many possible values, which is what Rule 5.17 asks of
a behavior's local data and Rule 3.6 of shared state (TV 7.33). A
variant carrying a value is matched like `Some(x)` (Rule 7.15).

### Rule 7.3: Built-in key types and the output item catalog

- `HostKey` has one value for each usage the HID Usage Tables 1.7
  define on the Keyboard/Keypad page (0x07), except the error usages
  0x01–0x03 and the modifier usages 0xE0–0xE7. Its values are the host
  keys of Rule 3.11.
- `Modifier` has eight values: `LCtrl`, `LShift`, `LAlt`, `LGui`,
  `RCtrl`, `RShift`, `RAlt`, `RGui` (usages 0xE0–0xE7).
- `ConsumerControl` has one value for each consumer control in the table
  below (Consumer page, 0x0C).
- `HostLed` has five values, the host LEDs of the LED page (0x08):
  `Num` (Num Lock, 0x01), `Caps` (Caps Lock, 0x02), `Scroll` (Scroll
  Lock, 0x03), `Compose` (0x04) and `Kana` (0x05). Host events and host
  state name them (Rules 3.4, 4.24).
- `KeyIntent` is a built-in record of Rule 3.12's triple: `key:
  Option<HostKey>`, `add: Set<Modifier>`, `suppress: Set<Modifier>`.
  It is built by the forms of Rule 3.12, and cannot be built field by
  field. A key intent whose *add* and *suppress* would share a modifier,
  and a `+` of two key intents that both have a key, are static errors
  when formed in a compile-time context (Rule 7.10), as Rule 3.12 says;
  formed at run time, the shared modifiers are removed from *suppress*
  (an addition wins) and the right operand's key is kept, so forming a
  key intent never fails.
- `Output` is a built-in enumeration with the variants `Kb(KeyIntent)`
  and `Consumer(ConsumerControl)`: the value of a claim. The types
  "of an output item or key intent" in earlier chapters (for example,
  Rule 5.11) are `HostKey`, `Modifier`, `ConsumerControl`, `KeyIntent`
  and `Output`.

| consumer control | usage | | consumer control | usage |
|------------------|------:|-|------------------|------:|
| `VolumeUp` | 0xE9 | | `Calculator` | 0x192 |
| `VolumeDown` | 0xEA | | `Mail` | 0x18A |
| `Mute` | 0xE2 | | `MyComputer` | 0x194 |
| `PlayPause` | 0xCD | | `MediaSelect` | 0x183 |
| `NextTrack` | 0xB5 | | `WwwSearch` | 0x221 |
| `PrevTrack` | 0xB6 | | `WwwHome` | 0x223 |
| `Stop` | 0xB7 | | `WwwBack` | 0x224 |
| `Eject` | 0xB8 | | `WwwForward` | 0x225 |
| `FastForward` | 0xB3 | | `WwwStop` | 0x226 |
| `Rewind` | 0xB4 | | `WwwRefresh` | 0x227 |
| `BrightnessUp` | 0x6F | | `WwwFavorites` | 0x22A |
| `BrightnessDown` | 0x70 | | | |

Each host key is named after its usage name in UpperCamelCase (`A`,
`Backspace`, `KeypadEnter`); the exact names are listed in ch. 11's
appendix. There are no
short aliases such as `Bspc`: a program that wants one declares a
constant (ch. 9). The names of host keys, modifiers,
consumer controls and host LEDs are built-in constants, not literals.

*Reading:* the output items are exactly the standard keyboard keys, the
eight modifiers and a list of widely supported media and application
controls. A key intent is an ordinary value that the language checks
when it is built.

*Consequences:* any host key — including keypad keys with large usage
numbers — is a value like any other, so it can be a tap, a hold or a
combo result (Rule 3.11; TV 7.1). Combining a consumer control with a
modifier is a type error, since `+` takes two key intents, or host keys
or modifiers standing for them (Rule 3.12; TV 7.41). Consumer controls can be added in a later revision
without changing existing programs.

### Rule 7.4: Types generated from keysets

Each keyset (Rule 10.6), including the one a hardware declaration that
declares its own keys is (ch. 4, Rule 10.9), defines three enumerations:

- `PhysicalKey`, with one variant for each declared physical key;
- `InputSource`, with a variant `Key(k)` for each physical key *k* and
  one variant for each direction of each encoder (`e.cw` and `e.ccw`,
  Rule 4.9);
- `Half`, with one variant for each half of a split keyboard; it has no
  variants on a keyboard that is not split.

Unqualified, `PhysicalKey`, `InputSource` and `Half` are the types of
the program's keyset; a keyset *K*'s own are written `K.PhysicalKey`,
`K.InputSource` and `K.Half`, and Rule 10.8 says how the two relate.

The built-in pure function `half(k: PhysicalKey) -> Half` gives the half
a key belongs to, and is defined likewise on each keyset's types. Using
`half` on a keyset's types when that keyset declares no halves is a
static error; using it on the program's types when the program's keyset
declares no halves is a static error of the program (Rule 10.11).

Facts about keys that the hardware does not determine — which hand
presses a key, which finger, whether it is a thumb key — are not part of
the language. A program states them as ordinary pure functions over
`PhysicalKey`.

*Reading:* key names become the variants of an enumeration, so a
function from keys to anything is a `match` that the compiler checks
for completeness.

*Consequences:* a function that says which hand presses each key is
rejected if it forgets a key (TV 7.40), and can be passed to a library
policy as a function value (Rule 7.13). On a split keyboard it can be
written with `half` (TV 7.39). Ch. 4's place for key
attributes is replaced by this rule; such a function can be written as
a grid in the shape of a layout (Rule 8.3).

### Rule 7.5: Value semantics

Assigning a value to a variable, passing it as an argument, returning
it, storing it in a field or in shared state, and reading it from any of
these, each behave as if the value were copied. Changing a local
variable, or a field of it (`s.count := 1`), changes that variable only.
There are no references: no value can name a variable or another value
that it does not contain.

A local variable is declared with `let x = e`, after which it is never
assigned, or with `var x = e`, after which it may be assigned with
`x := e` (Rule 11.13). Assigning a variable declared with `let`, a field
of one, or a parameter is a static error. Shared state variables are the
only variables that several activations see, and only through the
`reads` and `writes` effects (ch. 6).

An implementation may avoid copies — by passing values by reference,
updating them in place when no one else can observe it, or sharing
values that are never changed — as long as no program can tell.

*Reading:* every value behaves like an `int` in C or a `struct` in
Swift: if you give someone a copy, what they do with it never changes
yours.

*Consequences:* effect lists are complete: a function without `writes`
cannot change anything its caller can see, whatever it does to its
arguments (TV 7.7). Which shared state a piece of code reads or writes
is found from names alone, without alias analysis (ch. 6). Since values
contain no references, they never form cycles; if a later revision adds
values whose size is decided at run time, reference counting reclaims
them exactly (for example, as in A. Reinking, N. Xie, L. de Moura and
D. Leijen, "Perceus: Garbage free reference counting with reuse,"
*PLDI* 2021). Such a revision must then define running out of memory as
an observable effect; this one has no such values, so memory is bounded
at compile time (Principle 1.11).

### Rule 7.6: Well-typed programs and annotations

A program is well typed when every expression has exactly one type that
satisfies the typing rules of this chapter and of chapters 3–6.

- **Determined by the body.** The types of a function's or behavior's
  parameters, result and local variables must be determined by its own
  declaration and body, given the types of everything it refers to. If
  no assignment of types satisfies the rules, or more than one does, the
  program has a static error, and an annotation removes the ambiguity.
  The types of a function do not depend on how it is called.
- **Required annotations.** An exported function or behavior writes the
  types of all its parameters and its result (and its effect list,
  Rule 7.14). Annotations elsewhere are optional; where present, they
  must agree with the body.
- A local variable has one type for its whole scope.
- An integer literal has type `Int`; a duration literal (Rule 3.3) has
  type `Duration`. A literal outside its type's range is a static error.

The specification does not prescribe how types are found.

*Reading:* you may leave out types wherever the code itself shows what
they are. Two places need them: what other modules see, and code that
would make sense with more than one type — for example a parameter the
body never uses, or `s.count` when two record types have a field
`count`.

*Consequences:* the types of a function are visible to its callers in
its declaration if exported, and from tools (for example, as editor
hints) otherwise. A change to the body of an exported function cannot
silently change its type: the written signature must still agree
(TV 7.5). Since no function calls itself (Rule 7.16), every function can
be typed after those it calls. A program with no annotations except the
required ones stays well typed if generics are added later and
inference generalizes undetermined types instead of rejecting them
(TVs 7.3, 7.4, 7.6).

### Rule 7.7: Coercions

The **coercion sites** are the positions whose type a written type
fixes:

- an argument of a function or behavior, and the value of a variant
  whose value type is declared (such as `Kb`);
- a function's result: the value of its body and the operand of
  `return`;
- a field value of a record;
- a keymap entry and an entry of a layer chain (Rules 8.1, 8.7);
- the right-hand side of an assignment to a variable whose type is
  written, and the initializer of a `let`, `var` or `const` whose type is
  written and of a `state`.

At a coercion site, an expression whose type differs from the type the
site requires is converted if the table below, applied one or more
times, leads from the one to the other:

| from | to | meaning | source |
|------|----|---------|--------|
| `HostKey` | `KeyIntent` | *x* is (*x*, ∅, ∅) | Rule 3.12 |
| `Modifier` | `KeyIntent` | *m* is (nothing, {*m*}, ∅) | Rule 3.12 |
| `KeyIntent` | `Output` | `Kb(x)` | Rule 7.3 |
| `ConsumerControl` | `Output` | `Consumer(x)` | Rule 7.3 |
| `Output` | `Behavior` | the behavior that claims *x* (Rule 3.7) | Rule 3.7 |
| *T* (any type) | `Option<T>` | `Some(x)` | Rule 8.4 |
| `K.PhysicalKey`, `K.InputSource`, `K.Half` | the same type of a keyset extending *K*, or the program's | the same value | Rule 10.8 |

Coercions are decided after types: an expression's type is the one Rule
7.6 determines without coercions, and a coercion applies only where
that type differs from the site's. The site's type is passed inward:

- when an `if`, a `match` or a block stands at a coercion site, the value
  of each branch (the last expression of the block) is a coercion site
  of the same type;
- when a construction — `Some(e)`, a variant or record value, a set
  literal — stands at a coercion site, its components are coercion
  sites for the component types.

A coercion never applies inside the type of a value already built: an
`Option<HostKey>` held in a variable is not an `Option<Output>`. The branches of an `if` or `match`
that is not at a coercion site must have one type without coercions. Programs cannot add coercions.
`bootloader(…)` and `reset()` have no type; at a coercion site of type
`Behavior` they stand for a behavior (Rule 6.9).
Operators are not coercion sites, except that `+` on key intents (Rule
3.12) coerces both operands to `KeyIntent`: when either operand is a
`HostKey`, a `Modifier` or a `KeyIntent`, both are coerced and the
result is a `KeyIntent`. In particular, the operands of `==`
(Rule 7.12) are never coerced.

*Reading:* you can write `A` where a key intent, an output or a behavior
is expected, as earlier chapters do, but the language does this only
from this table and only where a declaration says what type is wanted.

*Consequences:* `tap_or_hold(tap: A, hold: LShift, …)` is typed as
written in earlier chapters (TV 7.8), and so is a function whose result
is `if shifted { LShift + A; } else { A; }` (TV 7.43). A mapping compares a
claim with `c == Kb(Backspace)`, not `c == Backspace` (TV 7.52), so
equality always compares two values of one declared type. A parameter used only where a
`Behavior` is expected has type `Behavior`, not `HostKey`, since without
coercions that is its only type. The conversions are not subtyping, so
type inference is unaffected (TV 7.9). If a later revision adds traits,
the table can be read as built-in conversion implementations.

### Rule 7.8: Integers

`Int` is the set of integers from −2³¹ to 2³¹ − 1, named `Int.MIN` and
`Int.MAX`.

- `+`, `-` (binary and unary) and `*` give the mathematical result,
  saturated: a result above `Int.MAX` is `Int.MAX`, one below `Int.MIN`
  is `Int.MIN`.
- An expression with several operators is evaluated operator by
  operator, left to right for operators of equal precedence, and each
  result is saturated before the next operator is applied. An
  implementation may reorder operations only where the result cannot
  differ.
- `/` (truncating toward zero) and `%` (with the sign of the left
  operand) take a right operand that is compile-time evaluable and not
  zero (Rule 7.10); otherwise the program has a static error. `Int.MIN /
  -1` saturates to `Int.MAX`.
- `<`, `<=`, `>`, `>=` compare integers.

There are no other integer types and no wrapping operators in this
revision.

*Reading:* integers never wrap around and never fail: a counter that
reaches the top stays there. You can divide by `2` or by a constant
`n`, but never by a value that might be zero at run time.

*Consequences:* integer arithmetic has no run-time errors (TVs 7.10,
7.11, 7.13). `+` and `*` are commutative; associativity and
distributivity hold whenever no intermediate result saturates, and
otherwise can fail (`(Int.MAX + 1) + (-1)` is `Int.MAX - 1`, while
`Int.MAX + (1 + (-1))` is `Int.MAX`). Values in keyboard programs are far
from the limits, so this rarely matters. Wrapping operators can be
added later as new operators. How many bits an implementation uses to
store an `Int` variable is the implementation's, within this range.

### Rule 7.9: Durations

This rule fixes what Rule 3.3 left open. The largest duration,
`Duration.MAX`, is 2⁶³ − 1 µs (about 292,000 years). The operations of
Rule 3.3 (adding and subtracting durations, multiplying a duration by an
`Int`) give the mathematical result, saturated to the range from `0us`
to `Duration.MAX`: a result below zero is `0us`, including any duration
multiplied by a negative integer, and a result above the maximum is
`Duration.MAX`. Durations are compared with `<`, `<=`, `>`, `>=`.
`after(0us)` expires at the event time of the wait, after the input
events of that timestamp (Rule 5.4).

*Reading:* time can neither run past its maximum nor go negative: the
time left before a deadline that has passed is zero, which means "now".

*Consequences:* no realistic program can reach `Duration.MAX`, so the
upper limit only exists to make the language total; a timeout counted
in microseconds never wraps (TV 7.14). A computed timeout that would be
negative expires at once (TV 7.15). Dividing a duration is not in this
revision.

### Rule 7.10: Compile-time evaluation and compile-time parameters

An expression is **compile-time evaluable** if it is built only from:
literals; built-in constants; constants (`const Size = …;`, whose right-hand
side must itself be compile-time evaluable); compile-time parameters of
the enclosing function; parameters of the enclosing function or behavior
whose argument, at a given use, is compile-time evaluable; local
variables declared with `let` whose initializer is compile-time
evaluable (at a given use, if it depends on such a parameter); operators;
constructions of enumeration, record, `Set`, `Option` and behavior
values; names of functions; and calls of pure functions with
compile-time evaluable arguments. The compiler evaluates such an
expression where a rule requires its value, with the same meaning it
would have at run time.

A parameter marked as a **compile-time parameter** accepts only
compile-time evaluable arguments; passing any other is a static error.
An exported function or behavior whose body requires a parameter's value
at compile time (for example, as a divisor) must mark it; a function
that is not exported may leave it unmarked, and each of its calls is
then checked.

For a value of a compile-time type (Rule 7.18) — a behavior or a
function — its *structure* is always known at compile time: which
behaviors and functions it is made of, or which of several candidates it
can be when chosen at run time (Rules 6.2, 7.13). Data in it, such as a
duration argument computed from shared state, need not be.

The structures a run can create are therefore finitely many, and a
program must keep them so: a place in the program that makes a behavior
value — a behavior applied to its arguments, an output item used as a
behavior (Rule 3.7), `bootloader(…)` or `reset()` — must never make one
that contains a value made at the same place. Values are followed from
place to place through arguments, function results, local variables,
record fields and `match`, per declaration and whatever branch is taken. A program in
which such a place exists is an **error**, reported at that place.

A **compile-time context** is any of these, outside test blocks and
scenarios: the
right-hand side of a constant; an argument of a compile-time parameter,
marked or not; and any expression that is compile-time evaluable without
depending on a parameter (for example, `200ms * 3` written in a keymap
entry). The compiler evaluates every compile-time context. An arithmetic
operation of Rules 7.8 and 7.9 that saturates during that evaluation,
including inside the functions it calls, is reported as a **warning**
(`constant_saturation`) at the context. A later revision may make it an
error. Test blocks and scenarios are evaluated when the test runs
(Rules 6.12, 6.13), so saturation in them draws no warning.

*Reading:* "compile-time" values are the ones written in the program or
computed from them without looking at the run. A library can require
that a parameter be one of these, the way a Rust `const N: usize`
parameter must be. A `let` names its initializer's value, so giving a
compile-time value a local name keeps it compile-time; a `var` can be
assigned, so it never is.

*Consequences:* a behavior that wraps its own parameter in a value it
then becomes (`become wrap(b: wrap(b: b))`) is rejected, since each
wrap would make the value one level deeper (TV 7.63); nesting written
in the program, such as a tap-hold inside a tap-hold, is accepted
(TV 7.64). Since the check is per declaration, a function that makes a
behavior value is one place for all its calls: with `fn mk(b: Behavior)
-> Behavior { hop(tap: b); }`, the entry `mk(b: mk(b: A))` is rejected,
and the nesting is written where it is used instead. `(i + 1) % n` is accepted when `n` is a constant, a
compile-time parameter or a `let` of one, and rejected when `n` is a
counter or any `var` (TVs 7.12, 7.13, 7.62). For the same reason, `let
n = 8; for i in 0..n { … }` is a bounded loop (Rule 7.16). Compile-time evaluation always ends, since there are no
unbounded loops and no recursion (Rule 7.16). Writing a number that
does not fit, such as `2_000_000_000 * 2` in a constant, gives a warning
and the saturated value (TV 7.16); a project can promote it to an error
now (Rule 7.25). Arithmetic inside a function body, evaluated with run-time
arguments, saturates silently (TV 7.10).

### Rule 7.11: Sets and options

- `Option<T>` has the values `None` and `Some(x)` for each value *x* of
  *T*.
- `Set<T>` has as values the finite sets of values of *T*. *T* must be an
  **enumerable type**: `Bool`, an enumeration whose variants carry no
  values, `HostKey`, `Modifier`, `ConsumerControl`, `PhysicalKey`,
  `InputSource` or `Half`, or a keyset's `K.PhysicalKey`, `K.InputSource`
  or `K.Half` (Rule 10.8). Sets are written `#{a, b}`; `#{}` is the empty
  set. The operations are membership (`x in s`), adding and removing an
  element, union, intersection, difference, emptiness and size, and
  `for x in s` (Rule 7.16), which visits elements in the order the
  element type lists them. They are written `x in s`, `s | #{x}`,
  `s - #{x}`, `s | t`, `s & t`, `s - t`, `s == #{}`, `size(s)` and
  `for x in s { … }` (Rule 11.14).

No operation on a set or an option can fail.

*Reading:* a set of layers or of modifiers is a fixed-size bit set; it
can never be full. An option says "maybe a value". There are no lists
or arrays.

*Consequences:* with Rules 7.8 and 7.9, user code has no run-time
errors: no overflow, no division by zero, no index out of range, no
container that is full (TV 7.17). Lists can be added later without changing existing programs (Open
questions).

### Rule 7.12: Equality

`==` and `!=` compare two values of the same type, by structure: two
records are equal if all their fields are, two variants if they are the
same variant with equal values, two sets if they have the same elements.
They are defined for every type except `Behavior`, function types, and
types that contain either.

*Reading:* equality compares contents, never identity; behaviors and
functions cannot be compared.

*Consequences:* a mapping tests a claim with `c == Kb(Backspace)`: the
argument of `Kb` is a coercion site of type `KeyIntent` (Rule 7.7), and
`c == Backspace` is a type error, since `Output` and `HostKey` are
different types (TV 7.52). Whether two behaviors "are the same" is never
a question a program can ask, so behaviors stay opaque (Rule 5.11;
TV 7.42).

### Rule 7.13: Functions and function values

A function is declared with a name, parameters and a body. A function
name, or an anonymous function, used as a value has a function type
`(T₁, …, Tₙ) -> T`. Function values are **compile-time values**, as
behavior values are:

- every function value a program can produce is known at compile time —
  a local variable may hold one of several, chosen at run time, but the
  candidates are known;
- an anonymous function must not refer to the local variables or
  parameters of the code around it (it must not be a closure); one that
  does is a static error;
- a parameter of function type is named in its function's or behavior's
  effect list, as a behavior parameter is (Rule 6.3), and stands for the
  effects of the argument passed for it; a call through a local
  variable or a field of function type performs the union of the
  effects of its candidates;
- an anonymous function at a coercion site of function type takes its
  parameter and result types from that type;
- a function with compile-time parameters (Rule 7.10), marked or
  implicit, cannot be used as a value;
- shared state cannot hold function values (Rule 7.18).

A parameter of a function type whose result contains `Behavior` remains
excluded (Rule 6.3).

*Reading:* you can pass `is_letter` or `fn(k) { k == A; }` to a library,
and the library calls it, but you cannot build functions at run time,
and an anonymous function sees only its own parameters and names
declared outside any function.

*Consequences:* since every function value is known at compile time,
the effects of a call through a parameter are those of the actual
argument at each use, and no effect subtyping is needed: whether a
function with fewer effects may stand for one with more never arises
(TV 7.18). The compiler always knows which function a call can reach,
so ch. 6's derived read and write sets stay exact. A closure is a
check of its own, not a scope rule: names inside an anonymous function
resolve as everywhere else (Rule 7.17), and only then is a reference to
an enclosing local an error. Were enclosing locals out of scope instead,
such a reference could silently resolve to a module-level declaration
of the same name, and allowing closures later would change what
accepted programs mean (TV 7.54). Capturing compile-time values in
anonymous functions can be allowed later.

### Rule 7.14: Effect lists: written or inferred

An exported function or behavior has the effect list written in its
declaration; writing none declares it pure. A function or behavior that
is not exported may omit it; its effect list
is then the performed effects of its body (Rule 6.2), with behavior and
function parameters written by name. Rule 6.4 applies to written and
inferred lists alike; Rule 6.6 (unused effects) applies only to written
lists.

*Reading:* as with types, effect lists are written where other modules
rely on them and inferred elsewhere.

*Consequences:* a library cannot widen what an exported function does
without changing its signature (TV 7.20). An inferred list is always
exactly what the body does, so it never draws an unused-effect warning
(TV 7.19). Inference needs no search: with no recursion, it is a union
over the body.

### Rule 7.15: Pattern matching

`match e { p₁ => b₁ … pₙ => bₙ }` evaluates the first branch whose
pattern matches the value of *e* and whose guard, if any, is true.
Patterns are: `_`; a variable name, which matches anything and binds
it; a literal or constant; a variant with patterns for its values
(`Counting(n)`, `Some(x)`); a record with patterns for some of its
fields; alternatives `p | q`; and narrowing patterns `K(x)` (Rule 10.8).
In a `match` on an `InputSource`, a physical key name stands for
`Key(k)` (Rule 8.2); a grid stands for a group of branches (Rule 8.3).

A `match` on a value must be **exhaustive**: every value of the type of
*e* must match some pattern of a branch without a guard. A `match` that
is not is a static error. A branch whose pattern matches only values
that earlier branches without guards already match is reported as a
**warning** (`unreachable`).

`match await { … }` is not a match on a value: its branches are the
outcomes of a wait (Rule 5.3), which define what the activation waits
for, so it need not cover every event. A deferring wait must have a
`full` outcome (Rule 5.13).

*Reading:* a `match` on a value must handle every case, as in Rust; a
`match await` lists only the events you wait for, and everything else
passes by.

*Consequences:* forgetting a layer in a `match layer`, or a key in a
function over `PhysicalKey`, is caught at compile time (TVs 7.24,
7.40). A `match await` listing only `release(self)` and a timeout is
complete as written (TV 7.25). Guards do not count toward exhaustiveness,
since the compiler does not decide whether a guard can be false.

### Rule 7.16: Loops and calls

In every function and behavior:

- a loop that does not pass through an `await` on every iteration must be
  `for x in s` over a set (Rule 7.11), or `for i in a..b` where *a* and
  *b* are compile-time evaluable; any other loop without an `await` is
  a static error (a loop through an `await` is allowed in behaviors only,
  Rules 5.17, 6.5);
- no function calls itself, directly or through other functions; a
  program whose call graph has a cycle among functions is a static
  error. Behaviors call other behaviors only by `become`, with or
  without `tap` (Rule 5.17).

`for i in a..b` visits the integers *i* with *a* ≤ *i* < *b* in
increasing order, and none if *a* ≥ *b*. `loop { … }` repeats forever
and `while c { … }` while *c* is true; both are allowed only if they
pass through an `await` on every iteration. `return e` ends a function
with the value *e* (`return` alone with `()`); in a behavior, `return`
finishes it (Rule 5.12). A block's value is that of its last expression,
or `()` if it has none.

*Reading:* every loop has a number of iterations known at compile time,
or waits on every iteration; nothing recurses.

*Consequences:* every function call and every reaction ends, and its
stack depth is bounded at compile time (TVs 7.22, 7.23). This states for
the core language what Rule 5.17 says for behaviors and Rule 6.5 for
functions.

### Rule 7.17: Names and scopes

Names are lexically scoped: a name refers to the nearest enclosing
declaration of it. Within one function or behavior, a parameter or local
variable must not be declared with the name of another parameter or
local variable still in scope (no shadowing); a program that does so has
a static error. A name declared twice in one module, and two keymap
entries for the same input source in one `match` (Rule 8.1), are static
errors. A declaration must not reuse a key, encoder or indicator name
of a keyset in scope in its module (Rule 10.5).

The built-in constants of Rule 7.3 (`A`, `LShift`, `VolumeUp`, …) form a
**prelude**: names usable in every module, which a declaration of the
module may **shadow**. A module that declares an upper name equal to a
built-in constant's (a constant, a variant, a key, encoder, indicator
or half, a matrix) means its own declaration by that name; the
built-in constant stays usable qualified by its type (`HostKey.Comma`,
`Modifier.LShift`, `ConsumerControl.Mute`). Shadowing is reported as a
**warning** (`shadowed_builtin`) at the declaration. Other modules use
such a declaration qualified (`us.Comma`); importing it by name (form 2
of Rule 10.3) is a static error. The same holds for the key, encoder
and indicator names of a keyset declared in another module: when such a
keyset is in scope (Rule 10.5), a name of it equal to a built-in
constant's is not usable unqualified; the unqualified name means the
built-in, and the key is written qualified by its keyset (`Pad.Z`). So
only a module's own declarations hide a built-in. Built-in types and the vocabulary of chapters
3–8 cannot be shadowed (Rule 10.14).

A variant name may be written without its type when exactly one type in
scope has a variant of that name; otherwise it must be qualified
(`Layer.Nav`), and an unqualified use is a static error. How names cross
modules is Rule 10.5's.

*Reading:* every name means one thing where it is used; a short variant
name is fine until it becomes ambiguous.

*Consequences:* reading a function, a name never silently refers to
something other than what its nearest declaration says (TVs 7.26, 7.27).
Shadowing of local names can be allowed later without changing
existing programs. A
key declared twice in one keymap is rejected (TV 7.28).

### Rule 7.18: What shared state and local data can hold

A **compile-time type** is `Behavior`, a function type, or a type that
contains one. Shared state variables must not have a compile-time type.
A local variable or a parameter may; its possible values are then known
at compile time (Rule 6.2, Rule 7.13).

*Reading:* behaviors and functions live in code, not in memory that
changes at run time.

*Consequences:* what shared state can hold is finite data, so every
analysis over shared state works on data alone, and Rule 6.2's
computation of a behavior value's effects covers every case (TV 7.21).
Every type is finite (Rule 7.2), so Rule 5.17's condition on local data
holds for every behavior.

### Rule 7.19: Types of the keymap, bindings and mappings

- The keymap gives a `Behavior` for each input source (Rule 3.8): every
  entry is a coercion site of type `Behavior`, except that an entry of a
  layer block is one of type `Option<Behavior>` (Rules 8.1, 8.6).
- An indicator binding is an expression of type `Bool` (Rule 4.25).
- An output mapping (Rule 5.16) is a pure function
  `(c: Output, mods: Set<Modifier>) -> Option<Output>`, which may also use
  shared state values given by the language and call only pure
  functions (Rule 6.5). *mods* holds the modifiers of the keyboard report
  that Rule 3.14 derives from the claims the mapping receives, after the
  mappings that come before it (in declaration order, and across modules
  in module order, Rules 5.16, 10.13). `None` removes the claim, `Some(x)`
  replaces it by *x*.
- In a wait (Rule 5.3), the outcomes `began(x)` and `ended(x)` bind *x*
  of type `Output`; an outcome for a press or release of an input source
  other than the activation's own may bind that source, of type
  `InputSource`, or match it with a pattern (Rule 7.15), such as
  `press(other Key(k))`; such an outcome is one only for the sources the
  pattern matches. An outcome `press(p)` or `release(p)` matches its input
  source with a pattern *p* on `InputSource` (Rule 11.17); a physical key
  *k* in it stands for `Key(k)` (Rule 8.2). Outcomes are not values
  otherwise (there is no event type), so this is not a coercion.
- In a behavior, `self` is an expression of type `InputSource`: the
  activation's own input source (Rule 5.3). A behavior that a resident
  activation can run, directly or through `become`, must not use `self`;
  a program in which one does is a static error (a resident has no input
  source of its own, Rule 3.10).

*Reading:* a mapping looks at one claim at a time, together with the
modifiers the claims it receives put in the keyboard report, and says
what should stand in its place.

*Consequences:* key overrides, Caps Word shifting, layout fixes and
modifier swaps need nothing beyond `Option` and `Set` (Examples;
TV 7.38). Replacing one claim by several, and rewriting that depends on
the order of claims, are not expressible in a mapping; behaviors and
shared state cover them.

### Rule 7.20: The analysis catalog

Every check the compiler makes is in the table below, with its verdict.
Each analysis works within the scope stated, so its cost grows at most
polynomially with the program (Principle 1.12); a finding outside these
scopes is not promised.

| check | verdict | scope | rule |
|-------|---------|-------|------|
| a syntax error | error | one module | 11.22 |
| assigning a parameter, or a variable declared with `let` | error | one function or behavior | 7.5 |
| a type error, or a type not determined by the body | error | one function or behavior | 7.6 |
| a missing parameter or result type on an exported declaration | error | one declaration | 7.6 |
| an argument that is not compile-time evaluable for a compile-time parameter; an exported declaration that needs an unmarked one; a `const` whose value, or a field of `main` whose value, is not compile-time evaluable | error | one call; one declaration | 7.10, 10.11 |
| a call with a missing, duplicate or unknown argument, or a positional argument after a named one | error | one call | 11.12 |
| a function with compile-time parameters used as a value | error | one use | 7.13 |
| `half` on a keyboard or keyset that is not split | error | one use | 7.4 |
| a non-exhaustive `match` on a value | error | one `match` | 7.15 |
| a closure | error | one anonymous function | 7.13 |
| a loop without `await` and without a compile-time bound; recursion | error | one body; the call graph | 7.16, 5.17 |
| a loop without a compile-time bound that can go round with a total timeout of zero | error | one loop, per use for its arguments | 5.17 |
| a loop without a compile-time bound that can carry a claim into its next iteration | error | one behavior and the functions it calls | 5.17 |
| a cycle of `become` or `become tap` within one reaction | error | the program | 5.17 |
| a place that makes a behavior value containing one made at the same place | error | the program | 7.10 |
| division by a value not compile-time evaluable, or by zero | error | one operation, per use | 7.8 |
| a recursive type; a compile-time type in shared state | error | type declarations | 7.2, 7.18 |
| shadowing of a local name, a duplicate name or keymap entry, an ambiguous variant; an import by name of a declaration that shadows a built-in constant | error | one module | 7.17 |
| a grid whose shape differs from its layout, that names no layout where its keyset has several, or that names an unknown one | error | one grid | 8.3 |
| a value path in a pattern that names no variant, constant, physical key, encoder direction or keyset | error | one pattern | 11.16, 8.2 |
| `main` without hardware or keymap, or naming a keymap with further parameters or of another input type; a board missing from or superfluous in `main`, or one that does not implement the connector; used declarations that widen or narrow for a keyset the program's keyset neither is nor extends; `half` on the program's types without halves; a half name in `bootloader` given or left out contrary to the program's keyset | error | the program | 6.10, 7.4, 10.8, 10.10–10.12 |
| a package named `std` other than the standard library; two packages of one name; an import of a missing package, module or name, of a private declaration or of an entry module; a cyclic import | error | one import; the packages and imports of the program | 10.2, 10.3 |
| an import after a declaration | error | one module | 10.1 |
| a name made usable by an import and declared, made usable by two imports, or also a key name in scope; two qualifiers of one name; an unqualified name shared by unrelated keysets | error | one module | 10.5 |
| a declaration that cannot be exported marked `export`; an exported declaration without its written types, or with a private type in them | error | one declaration | 10.4 |
| a keyset extension that redeclares a name of its base, declares halves its base lacks, or leaves a key without a half its base requires; a cycle of extensions; a key in none of its keyset's layouts | error | keyset declarations | 10.7, 4.8 |
| hardware that does not wire exactly its keyset, wires a key on the wrong half, declares layouts while implementing a keyset, or is split when its keyset is not (or the reverse) | error | one hardware declaration | 10.9 |
| a keymap declaration that calls itself, directly or through others, or is called by something other than a keymap declaration | error | the keymap declarations of the program | 10.12 |
| two bindings of one indicator | error | the program | 10.13, 4.25 |
| a scenario outside an entry module without a keyset and keymap, or with a keymap of another input type; a scenario in an entry module that states a keyset | error | one test block | 10.15 |
| a layer chain over a state that is not a set, naming one layer twice, or outside a keymap declaration | error | one chain | 8.7, 8.10 |
| an effect not in the effect list | error | one body | 6.4 |
| an effect, or a `become`, where none may occur | error | one body | 6.5 |
| a statement after `become` (with or without `tap`), `bootloader` or `reset` in the same block; `bootloader` or `reset` where neither a statement nor a behavior can stand | error | one behavior | 5.17, 6.9 |
| a deferring wait without `full`; a cycle in `full` chains | error | the behaviors reachable by `become` | 5.13 |
| two activations possible for one input source | error | one behavior the keymap can start | 5.14 |
| a guard of a wait that performs an effect other than `reads` | error | one wait, at each use for its arguments | 5.3 |
| beginning a claim in reaction to a claim-change event | error | one behavior and those it becomes or taps | 5.15 |
| a resident behavior, or one it can reach by `become`, that defers or taps a behavior | error | the behaviors reachable from a resident by `become` | 5.6, 5.10 |
| `self` in a behavior that a resident activation can run | error | the behaviors reachable from a resident by `become` | 7.19 |
| a key intent that adds and suppresses one modifier, formed in a compile-time context | error | one evaluation | 3.12, 7.3 |
| a feature the implementation leaves out | error | one use | 7.26 |
| the other static checks stated in chapters 3–6: keymap coverage (3.8), hardware declarations (ch. 4), effect kinds and lists (6.1, 6.3), halves (6.10), test blocks and scenarios (6.12, 6.13) | error | as stated there | — |
| a tap-hold key that is also part of a combo | resolved by rule | — | 5.2, 5.5 |
| output mappings that rewrite the same claim | resolved by rule | — | 5.16 |
| an unused effect in a written list | warning `unused_effect` | one declaration | 6.6 |
| a declaration that shadows a built-in constant | warning `shadowed_builtin` | one module | 7.17 |
| a local variable never read | warning `unused_variable` | one declaration | 7.21 |
| saturation in compile-time evaluation | warning `constant_saturation` | one evaluation | 7.10 |
| an unreachable branch | warning `unreachable` | one use of a function or behavior | 7.15, 7.21 |
| a mapping that never changes anything | warning `ineffective_mapping` | one mapping | 7.21 |
| a stuck state | warning `stuck_state` | one shared state variable (one element, for a set) | 7.22, 8.11 |
| a layer of a chained set that no chain names | warning `unused_layer` | the program | 8.10 |
| a layer block, not exported, that its module never uses | warning `unused_layer` | one module | 8.10 |
| a deferring wait with no `after` outcome | warning `defer_without_timeout` | one wait | 5.8, 5.13 |
| sustained report overproduction | warning `sustained_overproduction` | one loop | 7.23 |
| an `expect` that suppresses nothing | warning `unfulfilled_expect` | one annotation | 7.25 |

Where several verdicts apply to one finding, the most severe applies
(Principle 1.12). A finding inside a library that arises only from the
arguments one use passes to it is reported at that use, not in the
library.

*Reading:* this table is the complete list of what the compiler checks
and what each finding means.

*Consequences:* a program never fails to compile for a reason not in
this table, and a library author is never told about a problem that only
a particular user's arguments create (TV 7.29). Adding a check in a later
revision adds a row; adding an error row is an incompatible change,
which applies to every program (Rule 10.16).

### Rule 7.21: Unreachable code, ineffective mappings and unused variables

A branch is **unreachable** in the cases below, each reported as a
**warning** (`unreachable`):

- a `match` branch covered by earlier branches (Rule 7.15);
- a branch of an `if` or `match` whose condition or matched value is
  compile-time evaluable for a given use of the function or behavior
  that contains it, and excludes the branch.

An output mapping is **ineffective** if, for every claim the program can
make, every set of modifiers and every value of the shared state it
reads, it returns `Some(c)` for the claim `c` it receives (after the
mappings declared before it). It is reported as a **warning**
(`ineffective_mapping`). The claims the program can make are the values
of its *claim operands*: the operand of each `tap` of an output item or
key intent, and each value of an output-item or key-intent type that is
coerced to `Behavior` (Rule 7.7), in every function and behavior, taken
at each use with its compile-time arguments. If a claim operand is not
compile-time evaluable at some use, the check is not made.

Unreachability that depends on the timing of behaviors nested in one
another (for example, a branch of a tap-hold that a surrounding combo
would always pre-empt) is not analyzed in this revision. Under ch. 5's
composition, where a fallback behavior starts as of the key's press
(Rule 5.10), a combo around a tap-hold leaves both of its branches
reachable.

A local variable — one declared with `let` or `var`, or bound by a
pattern — that is never read in its scope is **unused**, reported as a
**warning** (`unused_variable`), unless its name begins with `_`.
Parameters are not reported, since their names are labels callers may
write (Rule 11.12).

*Reading:* code that no run can reach, a mapping that never does
anything, and a variable that is never used are probably mistakes.

*Consequences:* a library policy with a feature switched off by a
compile-time argument gets a warning at the keymap entry that switches
it off, not in the library (TV 7.29). A mapping whose input an earlier
mapping always rewrites is reported (TV 7.30). A key name written in
lower case in a `match` on keys is a variable that matches every input
source; if its branch does not use it, it is reported as unused (TV
7.58), and `_` or a name beginning with `_` says that matching anything
is meant. The check of mappings is
exhaustive, but within one mapping, as Principle 1.12 allows.

### Rule 7.22: Stuck states

For a shared state variable *x* of an enumerable type (Rule 7.11), build
a graph whose nodes are the values of *x*. There is an edge from *v* to
*w* if some behavior *B* can make a plain write giving *x* the value *w*
while the base value of *x* is *v*, where *B* is a resident behavior or
a behavior the keymap can select when *x* is *v* or any value a scoped
write in the program can give *x*. In deciding this:

- conditions on other shared state variables are taken as possibly true
  (each variable is analyzed alone);
- *B* includes the behaviors it can become or tap and the functions it
  calls, with the arguments of each use;
- a written value that is not compile-time evaluable can be any value.

Scoped writes make no edges: they end by themselves (Rule 6.7). A value
reachable from the initial value from which the initial value is not
reachable is a **stuck state**, reported as a **warning**
(`stuck_state`) at the declaration of *x*. For a variable of a set type,
Rule 8.11 extends this rule with one graph per element.

*Reading:* if a key can switch the keyboard into a mode that no key
switches back from, that is probably a mistake, unless you meant it
(for example, a keyboard lock released by power-cycling).

*Consequences:* a toggle into a layer that has no key back is reported
(TV 7.31); a program that means it says so with `expect` (TV 7.32). Every
approximation above adds edges, never removes them, so a warning's "no
way back" is real as far as this variable goes; whether the stuck value
can be reached may be an artifact of the approximation. Since each
variable is analyzed alone, a mode that is stuck only through a
combination of variables is not reported, and the analysis stays
polynomial (Principle 1.12).

### Rule 7.23: Sustained report overproduction

A loop in a behavior is **timer-paced** if every path that goes round it
again waits only for timeouts, so that no input can make it go round
faster. For a timer-paced loop whose number of iterations is not bounded
at compile time, let *n* be the largest number of claim changes on one
iteration (an upper bound on its report changes) and *d* the shortest
total timeout on one iteration, which is more than zero (Rule 5.17). If
*n* > 0 and *n* / *d* exceeds the delivery rate *R* (Rule 4.23), the
loop is reported as a **warning** (`sustained_overproduction`).

A **burst** is the report changes the program commits at one
timestamp: in reaction to every input event and timer of that
timestamp, including the replay of deferred events, the hand-overs of
`become` (bounded by Rule 5.17), loops bounded at compile time, and
the timers that catch up (Rule 5.8), except the second and later
iterations of a loop not bounded at compile time: what such a loop
commits beyond its first iteration when it catches up is counted like
sustained overproduction, and can fill the backlog. The
largest burst is bounded at compile time, since the input events of one
timestamp are: each physical key has at most one (Rule 4.14), each
encoder the steps one scan can see (Rule 4.15), and the host the host
events of one message (Rule 4.12). The compiler computes it, and it
sizes the output backlog (Rule 4.23). A burst is never reported.

*Reading:* a key that keeps sending reports faster than the host link
can carry them, for as long as it is held, will make the keyboard
discard reports and resynchronize.

*Consequences:* an auto-repeat that taps every millisecond on a link
that carries 1000 report changes per second is reported, since each tap
is two changes (TV 7.34); one that taps every 10 ms, or a macro that
taps a fixed sequence, is not (TV 7.35). Several loops that together
exceed *R* are not reported, since that would need the combination of
behaviors (Principle 1.12). A macro that taps a fixed sequence is one
burst, whatever its length (TV 4.44). What happens when the backlog fills is
defined by Rule 4.23 whether or not the warning appears.

### Rule 7.24: Build report

Besides its findings, the compiler reports, for every program:

- the bounds of the layer-boundary contract: *P* (Rule 4.12), *L*
  (Rule 4.13), the fastest encoder rotation read without loss (Rule
  4.15), *P_idle* (Rule 4.17), *L_out* (Rule 4.20);
- the delivery rate *R* and the output backlog capacity (Rule 4.23);
- the deferral capacity (Rule 5.13) and, as far as the compiler can
  tell from the debounce of each key and the timeouts of deferring
  waits, whether `full` can occur.

It may report more, such as the memory the program uses.

These are information, not findings: they never change whether a
program is accepted, and how precise the second item is, is the
implementation's.

*Reading:* the build report tells you how close your program comes to
its limits; it is not a list of mistakes.

*Consequences:* a library policy that always handles `full` draws no
warning; a user who wants to know whether `full` can happen reads the
build report (TV 7.36).

### Rule 7.25: Warning control

Every warning has a name (Rule 7.20). An **expect annotation** on a
declaration, a keymap entry or an expression names one or more warnings,
for example `@expect(stuck_state)`; a reason, if any, is written as a
comment beside it. Warnings of those names whose finding lies within the annotated
construct are not reported. If no warning of a named kind arises there,
the annotation is reported as a **warning** (`unfulfilled_expect`).

A program may promote warnings to errors by annotations of `main`
(Rules 10.11, 11.9): all of them (`@promote(all)`), or the ones named
(`@promote(unused_effect)`). Warnings that arise
inside modules of other packages the program depends on are not
reported to it, except those reported at a use (Rule 7.20).

*Reading:* you silence a warning exactly where you meant it, and if the
code later changes so that the warning no longer arises, you are told to
remove the annotation. A project that wants no warnings at all can make
them errors.

*Consequences:* an intended stuck state does not hide unintended ones
elsewhere (TV 7.32); a stale annotation is reported (TV 7.37). Since
promotion is opt-in, turning a warning into an error is not an
incompatible change for programs that do not opt in; a later revision
that makes `constant_saturation` an error by default is an incompatible
change, which applies to every program (Rule 10.16).

### Rule 7.26: Features an implementation leaves out

An implementation may leave out features of the language. A
**feature** is a construct, a library declaration or a build setting
that a program can use, each with the rules that give it meaning. A
program that uses a feature the implementation leaves out is an
**error** in that implementation; the error should name the feature,
but may be reported as not understood when the implementation cannot
tell an unknown construct from a mistyped one. An implementation may
also leave out any warning of Rule 7.20 and the build report (Rule
7.24); the expect annotations and warning promotion of Rule 7.25 are
then features it leaves out, and a definition that another rule takes
from a left-out warning still applies (such as the burst of Rule 7.23,
which sizes the output backlog of Rule 4.23). Nothing else may be left
out: every rule that gives meaning to a program it accepts applies in
full, including those on delivery and capacities (ch. 4), and the MCU
description `Virtual` (Rule 10.10) is always provided. An
implementation states in its documentation which features it leaves
out.

*Reading:* an implementation that is still being built, or one made
for small chips, may support only part of the language, but it never
compiles a program it does not fully understand.

*Consequences:* a program is never compiled with part of its meaning
silently dropped (TV 7.55), and an accepted program runs as this
specification says, down to what happens when a queue fills. A program
that an implementation leaving out features accepts has the meaning
this specification gives it, since leaving out features removes
programs and changes the meaning of none: an implementation has no
dialect of its own. What a first
implementation leaves out is a matter of planning, not of this
specification.

### Rule 7.27: Memory bound

The memory a program needs is bounded at compile time:

- every value has a size bounded at compile time (Rule 7.2), and so has
  shared state (Rules 3.6, 7.18);
- every behavior is a finite-state machine, with one timer at most and
  a number of claims bounded at compile time (Rules 5.3, 5.17, 3.13),
  and calls nest to a depth bounded at compile time (Rule 7.16);
- activations are at most one per input source, with the resident
  activations the program declares (Rules 5.14, 3.10), and scoped
  writes at most one per variable per activation (Rule 6.7);
- deferred events and the output backlog have capacities fixed at
  compile time (Rules 5.13, 4.23); events let through and waiting for
  their replay (Rule 5.7) are bounded by the deferral capacity and by
  the `become tap` hand-overs one reaction can make, which Rule 5.17
  bounds; and items waiting to enter a report
  are bounded by the finite set of output items (Rule 4.22).

Input events waiting to be processed and data in transit between
halves are held by the implementation, which bounds them as Rules 4.13
and 4.19 require. The firmware reserves memory for all of these when
it is built.

*Reading:* firmware built from an accepted program can never run out of
memory while it runs.

*Consequences:* memory exhaustion is not a run-time event and needs no
semantics (Principle 1.8). How much memory a given program needs is the
implementation's, as long as it is enough for every reachable state.
Whether that memory fits the chip is not a rule of the language: MCU
descriptions (ch. 4) give no memory figures. An implementation normally
reserves this memory statically, so code and constants too large for
the flash, or data too large for the RAM, are found when the firmware
is linked, outside the language. No verdict in this specification
depends on the board.
A program that is accepted can still be too large for a given chip,
for example with a very large deferral capacity (Rule 5.13). The build
report may give the amounts used (Rule 7.24).

## Examples

`type` declares an enumeration or a record, `const` a constant or a
compile-time parameter, `export` an exported declaration, `@expect` an
expect annotation.

**A counter that cannot overflow or fail.** A tap dance counts taps in
an `Int`; saturation means it can never wrap, and the counter stays
local to the activation.

```
behavior count_dance(once a: Behavior, twice b: Behavior, more c: Behavior, window w: Duration) {
  var n = 1;
  loop {
    match await {
      press(self) => { take; n := n + 1; };
      after(w)    => match n { 1 => become a; 2 => become b; _ => become c; };
    };
  };
}
```

Types and the effect list (`await, a, b, c`) are inferred, since
`count_dance` is not exported.

**A tap dance by nesting.** Each step waits for another press within
its window; on one, it takes the press and becomes the next step, which
starts as of that press (Rule 5.10). Any number of steps is written without lists.

```
behavior dance(once a: Behavior, again next: Behavior, window w: Duration) {
  match await {
    press(self) => { take; become next; };
    after(w)    => become a;
  };
}

keymap keys {
  K0 => dance(once: Escape, again: dance(once: CapsLock, again: F12, window: 200ms), window: 200ms);
}
```

**Cycling through modes with a compile-time divisor.**

```
type Os = Win | Mac | Linux;
const OsCount = 3;
state os: Os = Win;

fn os_index(o: Os) -> Int { match o { Win => 0; Mac => 1; Linux => 2; }; }
fn os_of(i: Int) -> Os { match i { 0 => Win; 1 => Mac; _ => Linux; }; }
behavior next_os() { os := os_of((os_index(os) + 1) % OsCount); }
```

**Which hand presses a key, as a function.** `Hand` and `chordal` are
the standard library's (Rule 9.5).

```
fn hand(k: PhysicalKey) -> Hand {
  match k {
    L00 | L01 | L02 | L10 | L11 | L12 => LeftHand;
    R00 | R01 | R02 | R10 | R11 | R12 => RightHand;
  };
}

keymap keys {
  L11 => tap_or_hold(tap: S, hold: LAlt, term: 200ms,
                     decide: fn(me, o) { chordal(hand, me, o); });
  …
}
```

On a split keyboard whose halves are declared as `LeftHalf` and `RightHalf`, the
same function can be written from the wiring:
`fn hand(k: PhysicalKey) -> Hand { match half(k) { LeftHalf => LeftHand; RightHalf => RightHand; }; }`.

**Output mappings in the revised form.** A key override, Caps Word and an
OS-dependent modifier swap.

```
mapping bspc_del(c, mods) {
  if c == Kb(Backspace) && (LShift in mods || RShift in mods) {
    Some(intent(Delete, suppress: #{LShift, RShift}));
  } else {
    Some(c);
  };
}

state caps_word: Bool = false;
mapping caps(c, mods) { if caps_word { Some(shift_letter(c)); } else { Some(c); }; }

mapping swap(c, mods) { if os == Mac && c == Kb(LCtrl) { Some(LGui); } else { Some(c); }; }
```

**An intended stuck state.**

```
@expect(stuck_state)                    // power-cycle to unlock
state locked: Bool = false;
behavior lock_keyboard() { locked := true; }
```

## Negative examples

Each is rejected statically or warned about; the test vectors give the
verdicts.

- A parameter the body never uses, without an annotation (TV 7.3), and a
  field name two record types share, without an annotation (TV 7.4).
- An exported function without its signature (TV 7.5).
- A set where a set of another element type is expected (TV 7.9).
- Division by a run-time value or by zero (TVs 7.12, 7.13).
- A set of integers (TV 7.17).
- A closure (TV 7.21), a function value in shared state (TV 7.21).
- A loop without a bound or recursion through functions (TVs 7.22,
  7.23).
- A non-exhaustive `match` (TV 7.24).
- Shadowing, an ambiguous variant name, a key declared twice (TVs
  7.26–7.28).
- A recursive type (TV 7.33).
- `half` on a keyboard that is not split (TV 7.39), a hand function that
  forgets a key (TV 7.40).
- A consumer control with a modifier (TV 7.41); comparing behaviors
  (TV 7.42).
- Branches of different types where no type is required (TV 7.43); an
  indicator binding that is not a `Bool` (TV 7.45); a function with a
  compile-time parameter used as a value (TV 7.51).
- A feature the implementation leaves out (TV 7.55).
- Warnings: an unreachable branch (TVs 7.25, 7.29), an ineffective
  mapping (TV 7.30), a stuck state (TV 7.31), saturation in a
  compile-time context (TVs 7.16, 7.50), overproduction (TV 7.34),
  deferring without a timeout (TV 7.47), an unfulfilled `expect`
  (TV 7.37); a warning promoted to an error (TV 7.46).

## Test vectors

Vectors are read as the [Notation guide](02-notation.md#test-vectors) says. A keymap shown in a
static vector lists only the entries that matter. `tap_or_hold` is as
in ch. 6's Examples, and so are `momentary` and `toggle`. `Layer` is
`Base | Nav | Sym` unless a vector declares it. Unless a setup says
otherwise, a vector's program is in one module and nothing in it is
exported.

### TV 7.1 — Any output item as tap or hold *(static)*

```
keymap keys {
  K0 => tap_or_hold(tap: VolumeUp, hold: RGui, term: 200ms);
  K1 => tap_or_hold(tap: KeypadEqual, hold: LCtrl + LShift, term: 200ms);
  K2 => tap_or_hold(tap: LShift + N1, hold: RAlt, term: 200ms);
}
```

Expected: **accepted** — every output item and key intent coerces to
`Behavior`; no item is excluded because of its usage number or kind.
Follows from: Rules 7.3, 7.7, 3.11.

### TV 7.2 — Any layer anywhere *(static)*

```
type Layer = Layer0 | Layer1 | Layer2 | … | Layer39;    // forty variants
state layer: Layer = Layer0;
keymap keys { K0 => tap_or_hold(tap: A, hold: momentary(Layer39), term: 200ms); }
```

Expected: **accepted** — an enumeration has no limit on its variants,
and a variant is a value like any other. Follows from: Rules 7.2, 7.7.

### TV 7.3 — A parameter the body never uses *(static)*

```
fn pick(a, b) { a; }
```

Expected: **error** — nothing determines the type of `b` (nor of `a`,
whose type only needs to equal the result's); an annotation is needed.
Follows from: Rule 7.6.

### TV 7.4 — A field two records share *(static)*

```
type TapState = { count: Int, last: Option<KeyIntent> };
type ComboState = { count: Int, window: Duration };
fn bump(s) { s.count + 1; }
```

Expected: **error** — both `TapState` and `ComboState` satisfy the body,
so the type of `s` is not determined.
`fn bump(s: TapState) { s.count + 1; }` is accepted. Follows from: Rule 7.6.

### TV 7.5 — An exported function without a signature *(static)*

```
export fn shifted(k) { LShift + k; }
```

Expected: **error** — an exported function writes its parameter and
result types and its effect list.
`export fn shifted(k: HostKey) -> KeyIntent { LShift + k; }` is accepted (its effect list is empty, written
by writing none). Follows from: Rules 7.6, 7.14.

### TV 7.6 — Inference inside a module *(static)*

```
fn shifted(k: HostKey) -> KeyIntent { LShift + k; }
fn pair(x) { let y = shifted(x); y; }
```

Expected: **accepted** — `x` is `HostKey` (the parameter of `shifted`),
`y` and the result of `pair` are `KeyIntent`, and `pair` is pure.
Follows from: Rules 7.6, 7.14.

### TV 7.7 — A copy is not an alias *(test block)*

```
type Counter = { n: Int };
fn changed_copy() -> Int {
  let r = Counter { n: 0 };
  var s = r;
  s.n := 1;
  r.n;
}
test copies { assert changed_copy() == 0; }
```

Expected: the test passes — changing `s` does not change `r`. Follows
from: Rule 7.5.

### TV 7.8 — Coercions at sites *(static)*

```
fn tap_of(k: HostKey) -> Behavior { k; }
const Shifted = LShift + A;
keymap keys {
  K0 => tap_of(B);
  K1 => tap_or_hold(tap: Shifted, hold: Mute, term: 200ms);
}
```

Expected: **accepted** — `k` is returned where `Behavior` is required;
`Shifted` (a `KeyIntent`) and `Mute` (a `ConsumerControl`) are arguments
where `Behavior` is required. Follows from: Rule 7.7.

### TV 7.9 — No coercion inside a type *(static)*

```
fn first_or_esc(o: Option<Output>) -> Output { match o { Some(x) => x; None => Escape; }; }
const MaybeA = Some(A);
const First = first_or_esc(MaybeA);
```

Expected: **error** — `MaybeA` is an `Option<HostKey>`, and an option
of one type is never coerced to an option of another.
(`first_or_esc(Some(A))` is accepted: the component of a construction
written at the argument is itself a coercion site.) Follows from: Rules
7.7, 7.1 (no subtyping).

### TV 7.10 — Saturating arithmetic *(test block)*

```
fn inc(x: Int) -> Int { x + 1; }
fn sum3(a: Int, b: Int, c: Int) -> Int { a + b + c; }
test saturation {
  assert inc(Int.MAX) == Int.MAX;
  assert sum3(Int.MAX, 1, -1) == Int.MAX - 1;
  assert sum3(Int.MAX, 0, 0) == Int.MAX;
}
```

Expected: the test passes, and there is no warning — test blocks are not
compile-time contexts, and the bodies of `inc` and `sum3` take run-time
arguments. The second
assertion shows left-to-right saturation: `Int.MAX + 1` saturates first.
Follows from: Rules 7.8, 7.10.

### TV 7.11 — Division by a constant *(test block)*

```
const MODES = 3;
fn next(i: Int) -> Int { (i + 1) % MODES; }
fn half_of(i: Int) -> Int { i / 2; }
test division {
  assert next(2) == 0;
  assert next(-5) == -1;
  assert half_of(-7) == -3;
}
```

Expected: the test passes — `%` takes the sign of its left operand,
`/` truncates toward zero. Follows from: Rules 7.8, 7.10.

### TV 7.12 — Division by a run-time value *(static)*

```
state level: Int = 0;
behavior cycle() { level := (level + 1) % level; }
```

Expected: **error** — the divisor `level` is not compile-time
evaluable. Follows from: Rules 7.8, 7.10.

### TV 7.13 — Compile-time parameters *(static)*

```
fn wrap(i: Int, n: Int) -> Int { i % n; }
export fn wrap_pub(i: Int, n: Int) -> Int { i % n; }
export fn wrap_ok(i: Int, const n: Int) -> Int { i % n; }
const Zero = 0;
const Wrapped = wrap(5, Zero);
```

Expected: **error** (two findings) — `wrap_pub` is exported and
needs `n` as a divisor at compile time, so `n` must be marked; the call
`wrap(5, Zero)` divides by zero. `wrap_ok` is accepted, and so is `wrap(5,
3)`. Follows from: Rules 7.8, 7.10.

### TV 7.14 — Long durations do not wrap *(dynamic)*

Setup: `behavior slow() { match await { release(self) => tap A; after(5000s) => tap B; }; }`;
`K0 => slow()`.

```kdl
at 0 { press K0 }
at 5000000 { expect { kb B; kb } }   // timer
at 5000010 { release K0 }
```

Expected: the timeout expires after 5000 s (more than 2³² µs, about
4295 s), with no wrap-around. Follows from: Rules 7.9, 5.3.

### TV 7.15 — A negative duration is zero *(test block)*

```
fn shorten(d: Duration, by: Duration) -> Duration { d - by; }
fn scaled(d: Duration, k: Int) -> Duration { d * k; }
test clamping {
  assert shorten(100ms, 200ms) == 0us;
  assert scaled(200ms, -1) == 0us;
  assert scaled(Duration.MAX, 2) == Duration.MAX;
}
```

Expected: the test passes. Follows from: Rule 7.9.

### TV 7.16 — Saturation in a constant *(static)*

```
const BIG = 2_000_000_000 * 2;
const SHORT = 100ms - 200ms;
```

Expected: **warning** `constant_saturation` (twice) — `BIG` is
`Int.MAX` and `SHORT` is `0us`. Follows from: Rules 7.8, 7.9, 7.10.

### TV 7.17 — Sets of enumerable types only *(static)*

```
state held_layers: Set<Layer> = #{};
state seen_counts: Set<Int> = #{};
```

Expected: **error** — `Int` is not an enumerable type. `Set<Layer>` is
accepted. Follows from: Rule 7.11.

### TV 7.18 — A function passed to a behavior *(static)*

```
state caps: Bool = false;
fn is_letter(k: HostKey) -> Bool { … }
fn letter_when_caps(k: HostKey) -> Bool { caps && is_letter(k); }

export behavior when_key(test p: (HostKey) -> Bool, key k: HostKey, then t: Behavior) involves claim, p, t {
  if p(k) { become t; } else { tap k; };
}
keymap keys {
  K0 => when_key(test: is_letter, key: A, then: B);
  K1 => when_key(test: letter_when_caps, key: A, then: B);
}
```

Expected: **accepted**. The effects of `K0`'s behavior are `claim,
await` (from `B`); those of `K1`'s are `claim, reads, await`: `p` stands
for the effects of each argument. Follows from: Rules 7.13, 6.2, 6.3.

### TV 7.19 — An inferred effect list draws no warning *(static)*

```
fn show(k: HostKey) { tap k; }
```

Expected: **accepted**, with no warning — the inferred effect list is
`claim`, exactly what the body does. Follows from: Rules 7.14, 6.6.

### TV 7.20 — An exported function's effects are fixed *(static)*

```
state caps: Bool = false;
export fn current(k: HostKey) -> KeyIntent { if caps { LShift + k; } else { k; }; }
```

Expected: **error** — the written effect list is empty, but the body
reads `caps`. Follows from: Rules 7.14, 6.4.

### TV 7.21 — Closures and function values in state *(static)*

With `when_key` as in TV 7.18:

```
fn is_letter(k: HostKey) -> Bool { … }
fn equals(k: HostKey) -> (HostKey) -> Bool { fn(x) { x == k; }; }
state check: (HostKey) -> Bool = is_letter;
keymap keys { K0 => when_key(test: fn(x) { x == A; }, key: A, then: B); }
```

Expected: **error** (two findings) — the anonymous function in `equals`
refers to the parameter `k`; `check` is shared state of a function
type. The anonymous function in the keymap refers to nothing around it
and is accepted. Follows from: Rules 7.13, 7.18.

### TV 7.22 — A loop without a bound *(static)*

```
fn count_to(n: Int) -> Int {
  var i = 0;
  while i < n { i := i + 1; };
  i;
}
```

Expected: **error** — the loop has no `await` and is neither over a set
nor over a range with compile-time bounds. `for i in 0..8 { … }` is
accepted. Follows from: Rule 7.16.

### TV 7.23 — Recursion through two functions *(static)*

```
fn even(n: Int) -> Bool { if n == 0 { true; } else { odd(n - 1); }; }
fn odd(n: Int) -> Bool { if n == 0 { false; } else { even(n - 1); }; }
```

Expected: **error** — the call graph has a cycle. Follows from: Rule
7.16.

### TV 7.24 — A non-exhaustive match *(static)*

```
type Layer = Base | Nav | Sym;
fn color(l: Layer) -> Int { match l { Base => 0; Nav => 1; }; }
```

Expected: **error** — `Sym` matches no branch. Follows from: Rule 7.15.

### TV 7.25 — Waits and unreachable branches *(static)*

```
behavior hold_b() { match await { release(self) => tap A; after(200ms) => become B; }; }
fn f(l: Layer) -> Int { match l { _ => 0; Nav => 1; }; }
```

Expected: **warning** `unreachable` — in `f`, the branch `Nav` is
covered by `_`. `hold_b`'s wait lists only two outcomes and is
accepted: a `match await` need not cover every event. Follows from:
Rule 7.15.

### TV 7.26 — Shadowing *(static)*

```
fn f(x: Int) -> Int { let y = x + 1; y; }      // accepted
fn g(x: Int) -> Int { let x = 2; x; }          // a new declaration of x
fn h(x: Int) -> Int { x := 2; x; }             // assigning a parameter
fn k(x: Int) -> Int { let y = x; y := 2; y; }  // assigning a let variable
```

Expected: **error** (three findings) — in `g`, a local variable is
declared with the name of a parameter in scope; in `h`, a parameter is
assigned; in `k`, a variable declared with `let` is assigned (declared
with `var`, it is accepted). Follows from: Rules 7.17, 7.5.

### TV 7.27 — An ambiguous variant name *(static)*

```
type Layer = Base | Nav;
type Mode = Base | Game;
state layer: Layer = Base;
```

Expected: **error** — `Base` is a variant of both `Layer` and `Mode`;
`Layer.Base` is accepted. Follows from: Rule 7.17.

### TV 7.28 — A key declared twice *(static)*

```
keymap keys {
  K0 => A;
  K0 => B;
}
```

Expected: **error** — `K0` has two entries in one `match`.
Follows from: Rule 7.17.

### TV 7.29 — A branch unreachable for one use *(static)*

```
export behavior th(tap t: Behavior, hold h: Behavior, quick q: Bool) involves await, t, h {
  match await {
    release(self) => become tap t;
    after(200ms)  => if q { become tap t; } else { become h; };
  };
}
keymap keys { K0 => th(tap: A, hold: LCtrl, quick: false); }
```

Expected: **warning** `unreachable`, reported at the keymap entry for
`K0`, not in `th` — with `q` false, `become tap t` in the timeout branch cannot
run. Follows from: Rules 7.20, 7.21.

### TV 7.30 — A mapping that never takes effect *(static)*

```
mapping first(c, mods) { if c == Kb(Backspace) { Some(Delete); } else { Some(c); }; }
mapping second(c, mods) { if c == Kb(Backspace) { Some(Escape); } else { Some(c); }; }
keymap keys { K0 => Backspace; }
```

Expected: **warning** `ineffective_mapping` for `second` — every claim
it receives has passed `first`, which never leaves a `Backspace`.
Follows from: Rule 7.21.

### TV 7.31 — A layer with no way back *(static)*

```
type Layer = Base | Game;
state layer: Layer = Base;
keymap keys {
  K0 => match layer { Base => toggle_to(Game); Game => A; };
}
behavior toggle_to(l: Layer) { layer := l; }
```

Expected: **warning** `stuck_state`, at the declaration of `layer` —
`Game` is reachable from `Base`,
and no behavior the keymap selects with `layer` = `Game` writes
`Base`. Follows from: Rule 7.22.

### TV 7.32 — An intended lock *(static)*

```
@expect(stuck_state)                    // power-cycle to unlock
state locked: Bool = false;
behavior lock_keyboard() { locked := true; }
keymap keys { K0 => lock_keyboard(); }
```

Expected: **accepted**, with no warning. Follows from: Rules 7.22, 7.25.

### TV 7.33 — A recursive type *(static)*

```
type Node = { key: HostKey, next: Option<Node> };
```

Expected: **error** — `Node` contains itself through `Option`. Follows
from: Rule 7.2.

### TV 7.34 — A loop that sends too fast *(static)*

Setup: the build report gives *R* = 1000 report changes per second.

```
behavior spam(k: HostKey) {
  loop {
    tap k;
    match await { release(self) => return; after(1ms) => (); };
  };
}
```

Expected: **warning** `sustained_overproduction` — the loop goes round
again only by the timeout, so it is timer-paced; each iteration makes 2
claim changes in at least 1 ms, 2000 per second, above *R*. Follows
from: Rule 7.23.

### TV 7.35 — A burst and a slow repeat *(static)*

Setup: as TV 7.34.

```
behavior word() { tap H; tap E; tap L; tap L; tap O; }
behavior repeat(k: HostKey) {
  loop { tap k; match await { release(self) => return; after(10ms) => (); }; };
}
```

Expected: **accepted**, with no warning — `word` is a burst (it only
sizes the backlog); `repeat` makes 200 claim changes per second.
Follows from: Rule 7.23.

### TV 7.36 — `full` is information *(static)*

Setup: a deferral capacity of 2;
`K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms)`, where
`tap_or_hold` defers and handles `full`.

Expected: **accepted**, with no finding, however many keys can be
pressed within the term. What the build report says about `full` is
information whose precision is the implementation's. Follows from: Rule 7.24.

### TV 7.37 — An annotation that expects nothing *(static)*

```
@expect(unreachable)
fn f(l: Layer) -> Int { match l { Base => 0; _ => 1; }; }
```

Expected: **warning** `unfulfilled_expect` — no `unreachable` finding
arises in `f`. Follows from: Rule 7.25.

### TV 7.38 — A mapping removes a claim *(dynamic)*

Setup: `mapping no_caps(c, mods) { if c == Kb(CapsLock) { None; } else { Some(c); }; }`;
`K0 => CapsLock`, `K1 => A`.

```kdl
at 0 { press K0 }
at 10 {
    press K1
    expect { kb A }
}
at 20 {
    release K1
    expect { kb }
}
at 30 { release K0 }
```

Expected: `CapsLock` is claimed but removed by the mapping, so it never
reaches a report. Follows from: Rules 7.19, 5.16.

### TV 7.39 — `half` without halves *(static)*

Setup: a keyboard that is not split.

```
type Hand = LeftHand | RightHand;
fn hand(k: PhysicalKey) -> Hand { match half(k) { _ => LeftHand; }; }
```

Expected: **error** — `half` exists only on a split keyboard. On a split
keyboard it is accepted. Follows from: Rule 7.4.

### TV 7.40 — A hand function that forgets a key *(static)*

Setup: the hardware declares `L0`, `L1`, `R0`, `R1`.

```
type Hand = LeftHand | RightHand;
fn hand(k: PhysicalKey) -> Hand { match k { L0 | L1 => LeftHand; R0 => RightHand; }; }
```

Expected: **error** — `R1` matches no branch. Follows from: Rules 7.4,
7.15.

### TV 7.41 — A consumer control with a modifier *(static)*

```
keymap keys { K0 => LShift + VolumeUp; }
```

Expected: **error** — `+` on key intents coerces both operands to
`KeyIntent`, and `ConsumerControl` does not coerce to `KeyIntent`. Follows from: Rules
7.3, 7.7, 3.12.

### TV 7.42 — Comparing behaviors *(static)*

```
behavior pick(x b: Behavior) { if b == A { tap B; } else { become tap b; }; }
```

Expected: **error** — `==` is not defined on `Behavior`. Follows from:
Rule 7.12.

### TV 7.43 — Branches at a coercion site *(static)*

```
fn pick(shifted: Bool) -> KeyIntent { if shifted { LShift + A; } else { A; }; }
const Picked = if true { A; } else { LShift; };
```

Expected: **error** — `Picked`'s declaration has no written type, so it
is not a coercion site, and its
branches must have one type, and `A` (`HostKey`) and `LShift`
(`Modifier`) do not. `pick` is accepted: its result is a coercion site
of type `KeyIntent`, so each branch is coerced. Follows from: Rule 7.7.

### TV 7.44 — A key intent formed at run time *(test block)*

```
fn plus_shift(x: KeyIntent) -> KeyIntent { LShift + x; }
const NoShift = intent(Delete, suppress: #{LShift});
test addition_wins {
  assert plus_shift(NoShift) == LShift + Delete;
}
```

Expected: the test passes — formed at run time, adding `LShift` removes
it from *suppress*. `const Bad = LShift + intent(Delete, suppress:
#{LShift});` is an **error**, since it is formed in a compile-time
context. Follows from: Rules 7.3, 7.10, 3.12.

### TV 7.45 — An indicator binding of the wrong type *(static)*

```
state level: Int = 0;
bind StatusInd = level;
```

Expected: **error** — a binding has type `Bool`. `bind StatusInd = level
> 0` is accepted. Follows from: Rule 7.19.

### TV 7.46 — A warning promoted to an error *(static)*

Setup: `main` is annotated `@promote(unused_effect)`.

```
fn pick(x: Bool) -> HostKey involves reads { if x { A; } else { B; }; }
```

Expected: **error** — the unused `reads` is a warning promoted by the
annotation. Without it, it is a **warning**. Follows from: Rules
7.25, 6.6.

### TV 7.47 — Deferring without a timeout *(static)*

```
behavior wait_other() {
  match await deferring {
    press(other)  => become A;
    release(self) => tap B;
    full          => tap B;
  };
}
```

Expected: **warning** `defer_without_timeout` — the deferring wait has no
`after` outcome. Follows from: Rules 7.20, 5.8.

### TV 7.48 — Structural equality *(test block)*

```
type Tap = { count: Int, last: Option<HostKey> };
test equality {
  assert Tap { count: 1, last: Some(A) } == Tap { count: 1, last: Some(A) };
  assert #{LShift, LCtrl} == #{LCtrl, LShift};
  assert LShift + A != LShift + B;
}
```

Expected: the test passes. Follows from: Rule 7.12.

### TV 7.49 — A zero timeout *(dynamic)*

Setup: `behavior zero() { match await { release(self) => tap A; after(0us) => tap B; }; }`;
`K0 => zero()`.

```kdl
at 0 {
    press K0
    expect { kb B; kb }
}
at 10 { release K0 }
```

Expected: the timeout expires at the event time of the wait, 0, once the
press has been processed. Follows from: Rules 7.9, 5.4.

### TV 7.50 — Saturation in a keymap entry *(static)*

```
keymap keys { K0 => tap_or_hold(tap: A, hold: LCtrl, term: 1000000s * 2_000_000_000); }
```

Expected: **warning** `constant_saturation` — the duration is
compile-time evaluable without depending on a parameter, so it is a
compile-time context; it saturates to `Duration.MAX`. Follows from:
Rules 7.9, 7.10.

### TV 7.51 — A function with a compile-time parameter as a value *(static)*

```
fn wrap(i: Int, const n: Int) -> Int { i % n; }
const WrapFn = wrap;
```

Expected: **error** — a function with a compile-time parameter cannot be
used as a value. Follows from: Rule 7.13.

### TV 7.52 — Equality does not coerce *(static)*

```
mapping wrong(c, mods) { if c == Backspace { Some(Delete); } else { Some(c); }; }
mapping right(c, mods) { if c == Kb(Backspace) { Some(Delete); } else { Some(c); }; }
```

Expected: **error** for `wrong` — `c` is an `Output` and `Backspace` a
`HostKey`, and the operands of `==` are not coerced. `right` is
accepted: the argument of `Kb` is a coercion site of type `KeyIntent`.
Follows from: Rules 7.7, 7.12.

### TV 7.53 — A physical key in a wait *(static)*

```
behavior after_k1() {
  match await { press(K1) => tap A; release(self) => tap B; };
}
fn is_k1(s: InputSource) -> Bool { s == K1; }
```

Expected: **error** for `is_k1` — `K1` is a `PhysicalKey`, not an
`InputSource`; `s == Key(K1)` is accepted. `after_k1` is accepted: an
outcome names its input source by a physical key directly. Follows
from: Rules 7.4, 7.12, 7.19.

### TV 7.54 — A closure is not resolved to an outer name *(static)*

```
state k: HostKey = Escape;
fn equals(k: HostKey) -> (HostKey) -> Bool { fn(x) { x == k; }; }
```

Expected: **error** — inside the anonymous function, `k` refers to the
parameter of `equals`, its nearest enclosing declaration, so the
anonymous function is a closure. It is not accepted with `k` read as
the shared state variable `k`. Follows from: Rules 7.13, 7.17.

### TV 7.55 — A feature the implementation leaves out *(static)*

Setup: an implementation whose documentation states that it leaves out
resident behaviors.

```
resident typing = track_typing(idle: 150ms);
```

Expected: **error** in that implementation — the program uses a
feature the implementation leaves out; the message should name resident
behaviors. In an implementation that has them, the declaration is
accepted. Follows from: Rules 7.26, 3.10, 9.8.

### TV 7.56 — Shadowing a built-in constant *(static)*

```
const X = LShift + HostKey.X;
@expect(shadowed_builtin)               // deliberate
const Z = HostKey.Z;
keymap keys { K0 => X; K1 => Z; K2 => HostKey.X; }
```

Expected: **warning** `shadowed_builtin`, once, at `X`; the one at `Z` is
expected and not reported. In this module `X` is the constant and
`HostKey.X` the host key, so `K0` taps Shift with `X`, `K1` taps `Z` and
`K2` taps `X`. Follows from: Rules 7.17, 7.25.

### TV 7.57 — Importing a shadowing constant by name *(static)*

```
import std.us.{Comma};
```

Expected: **error** — `us.Comma` shadows the built-in `Comma` in its own
module and can be used only qualified elsewhere. (`import std.us;` and
`us.Comma` are accepted.) Follows from: Rules 7.17, 9.3.

### TV 7.58 — A key name written in lower case *(static)*

```
keymap keys { K0 => A; k1 => B; }
```

Expected: **warning** `unused_variable` — `k1` is a variable that matches
every input source but `K0`, and its branch does not use it. (With `_k1`
or `_`, no warning.) Follows from: Rules 7.21, 11.16.

### TV 7.59 — Positional and named arguments *(static)*

Setup: `tap_or_hold` and `by_term` are the standard library's (Rules
9.5, 9.6), imported for this vector.

```
keymap keys {
  K0 => tap_or_hold(A, LCtrl, decide: by_term, term: 200ms);
  K1 => tap_or_hold(tap: A, LCtrl, term: 200ms, decide: by_term);
  K2 => tap_or_hold(A, LCtrl, 200ms, decide: by_term, tap: B);
}
```

Expected: **error** (two findings) — `K0` is accepted: the positional
arguments fill `tap` and `hold`, and the named ones may come in any
order. `K1` gives a positional argument after a named one, and `K2`
gives `tap` twice. Follows from: Rule 11.12.

### TV 7.60 — Coercion at a typed initializer *(static)*

```
const Esc: Behavior = Escape;
const Plain = Escape;
keymap keys { K0 => Esc; K1 => Plain; }
```

Expected: **accepted** — the initializer of `Esc` has a written type, so
`Escape` is coerced to `Behavior`; `Plain` is a `HostKey`, coerced at the
keymap entry. Follows from: Rule 7.7.

### TV 7.61 — A keyset key named like a host key, used from another module *(static)*

Setup: module `p.keysets` declares `export keyset Pad { keys { K0 K1 Z; }; }`
(and draws `shadowed_builtin` there); the module below imports it.

```
import p.keysets.{Pad};
keymap keys { K0 => A; Z => B; Pad.Z => C; }
```

Expected: **error** — in this module the unqualified `Z` is the host key
`Z`, not an input source, so the entry `Z => B` does not type-check
(Rule 8.2). `Pad.Z => C` maps the key, and the import itself is
accepted. Follows from: Rules 7.17, 10.5.

### TV 7.62 — A local variable as a divisor *(static)*

```
fn per_row(i: Int) -> Int { let cols = 4; i % cols; }
fn scaled(i: Int, n: Int) -> Int { let m = n * 2; i / m; }
const S = scaled(10, 5);
fn counter(i: Int) -> Int { var c = 4; i % c; }
```

Expected: **error** — `c` is declared with `var`, so it is not
compile-time evaluable, although nothing assigns it. `per_row` is
accepted: `cols` is a `let` of a literal. The call in `S` is accepted:
`m` is a `let` of `n * 2`, and the argument of `n` there is
compile-time evaluable. Follows from: Rules 7.8, 7.10.

### TV 7.63 — A behavior value that grows *(static)*

```
behavior wrap(b: Behavior) {
  match await {
    press(other)  => { take; become wrap(b: wrap(b: b)); };
    release(self) => become tap b;
  };
}
keymap keys { K0 => wrap(b: A); }
```

Expected: **error**, at `wrap(b: b)` — its value ends up inside the
value it makes, one level deeper with each press of another key.
Follows from: Rules 7.10, 7.20.

### TV 7.64 — Nesting written in the program *(static)*

```
behavior hold_or(tap t: Behavior, hold h: Behavior) {
  match await {
    release(self) => become tap t;
    after(200ms)  => become h;
  };
}
keymap keys { K0 => hold_or(tap: hold_or(tap: A, hold: B), hold: LCtrl); }
```

Expected: **accepted** — the inner value is made at another place than
the outer one, so no value contains one made at its own place. Follows
from: Rule 7.10.

### TV 7.65 — A loop that goes round with no time passing *(static)*

```
behavior zero() {
  loop {
    tap A;
    match await { release(self) => become nothing(); after(0us) => (); };
  };
}
behavior repeat(k: HostKey) {
  loop { tap k; match await { release(self) => return; after(1ms) => (); }; };
}
keymap keys { K0 => zero(); K1 => repeat(B); }
```

Expected: **error** at `zero()` in the keymap — its loop goes round
through `after(0us)` alone, so a press would make a step that never
ends. `repeat` is accepted: its loop waits at least 1 ms (it may draw
Rule 7.23's warning). Follows from: Rules 5.17, 7.20.

## Decisions and Claude's calls

*Decided with the owner:*

- **A `let` of a compile-time value is compile-time** (Rule 7.10). The
  owner found it unnatural that `let k = 4; x / k` was rejected as a
  division by a run-time value, when `k` can never be anything but 4.
  A `let` is now compile-time evaluable when its initializer is; a
  `var` stays excluded, since it can be assigned, and so does a `for`
  variable, which takes a different value on each iteration (TV 7.62).
- **Value semantics** (Rule 7.5). No references; implementations may
  avoid copies. The owner asked whether this fits Perceus-style
  reference counting (it does: no references, no cycles, in-place reuse
  of unshared values) and whether copying is affordable on slow
  microcontrollers (it is: values are a few bytes, and large data —
  keymaps, tables — are constants that are never copied). Relaxing the
  memory bound later is a matter of adding values whose size is decided
  at run time, not of copying versus sharing. A Swift-style `inout`
  parameter can be added later.
- **Inference with written interfaces** (Rule 7.6). The owner wanted
  inference rather than annotations everywhere. Exported declarations
  write their signatures; elsewhere annotations are needed only where
  the body does not determine one type. Undetermined types are errors
  now, so generics can later generalize them.
- **One `Int`, saturating** (Rule 7.8). Saturation in compile-time
  evaluation is a warning (the owner's choice), with room to become an
  error: projects can promote it now, and a later revision can change
  the default (Rule 10.16). Division only by compile-time non-zero values, with
  compile-time parameters marked in exported declarations. No wrapping
  operators for now.
- **Durations up to 2⁶³ − 1 µs, clamped at 0 and the maximum** (Rule
  7.9). Floating-point durations were considered and rejected (precision
  that depends on magnitude, unstable boundaries, no FPU on small
  microcontrollers). Dividing a duration is not added for now.
- **`Set` and `Option` only** (Rule 7.11), so user code has no run-time
  errors. Lists can come later. While drafting, ch. 6 turned out to use
  a fixed-length list of behaviors for a tap dance's steps; the owner
  confirmed no lists after weighing their costs (lengths in types push
  toward generics; failing operations; copies of large values under
  value semantics; analyses that cannot enumerate values). Tap dance
  steps nest instead, each step becoming the next on a press (Examples),
  and ch. 5's and ch. 6's examples and TV 6.19 are revised.
- **Function values known at compile time** (Rule 7.13), named in effect
  lists like behavior parameters. Effect subtyping therefore does not
  arise and stays undecided; no closures.
- **Effect lists inferred like types** (Rule 7.14).
- **The analysis catalog** (Rules 7.20–7.24): unreachable code warned
  at the use that causes it; stuck states per variable; mapping
  conflicts resolved by order, ineffective mappings warned; sustained
  overproduction per loop; `full` reachability in the build report.
- **Expect annotations and promotion** (Rule 7.25).
- **Key attributes are functions** (Rule 7.4), not a separate concept.
- **Output mappings revised** (Rule 7.19, Rule 5.16): one claim to at
  most one claim, reading the report's modifiers. The owner asked
  whether the cost was weighed: what is lost (several replacements,
  order-dependent rewriting, conditions on non-modifier claims) has no
  known use or is written with behaviors; reading report modifiers
  instead of the claim `LShift` is more accurate; no test vector's
  expected output changes.
- **Coercions from a fixed table** (Rule 7.7). Trait-based conversion
  (as Rust's `Into`) was considered; it needs generics and traits, and
  the table can later be read as built-in trait implementations. After
  the draft, the owner asked whether dropping coercions altogether would
  be simpler. Without them every keymap entry needs wrappers
  (`Key(Kb(A))`); binding-site sugar in ch. 8 alone leaves arguments
  such as `tap_or_hold(tap: …)` wrapped, merging the key types loses
  type errors such as a modifier added to a consumer control, and
  Go-style untyped constants need a table and context rules of their
  own. The owner kept the table but removed two things around it: `==`
  no longer coerces its operands (mappings write `c == Kb(Backspace)`),
  and `PhysicalKey` no longer coerces to `InputSource` (waits accept a
  physical key directly, Rule 7.19).
- **Spelling of compile-time parameters**: `const`, which in Jobo means
  only "known at compile time" (ch. 11).

*Claude's calls:*

- Primitive types are only `Bool`, `Int`, `Duration` and `()`; there is
  no type for output items as such (claims are `Output`), no event type
  (events exist only in `match await`), and no string or character type
  (Rule 3.12). `KeyIntent` is a built-in record checked at construction.
  `Layer` is not built in (ch. 8).
- `InputSource`, with a variant `Key(k)` for each physical key, so that
  waits can name input sources while key functions cover physical keys
  only (Rule 7.4).
- The consumer control list: widely supported media and application
  controls; it can grow.
- Host keys are the Keyboard/Keypad page of HID Usage Tables 1.7, minus
  error and modifier usages; names follow usage names, listed in
  ch. 11's appendix.
- A type that contains itself is an error, which keeps every value
  finite and bounded.
- No shadowing of local names; ambiguous variant names must be
  qualified; built-in types and vocabulary cannot be redeclared (the
  built-in constants became shadowable in the consistency review).
- `for` over sets and compile-time ranges are the only bounded loops.
- `match await` is not subject to exhaustiveness; the plan's "non-
  exhaustive match on awaited events" is covered by Rule 5.13's `full`
  requirement and by exhaustiveness of matches on values.
- `/` truncates toward zero; `%` takes the sign of its left operand;
  `Int.MIN / -1` saturates.
- Hardware faults (brownout, watchdog, a processor fault) are outside
  the language: the run ends, as on power loss, and recovery is the
  implementation's.
- Earlier chapters revised: ch. 3's open questions point here, and
  Rule 3.12's clash is an error only in compile-time contexts; ch. 4's
  key attributes are replaced by Rule 7.4; ch. 5's Rule 5.16 takes the
  mapping form of Rule 7.19, with its examples and TV 5.35; ch. 6's
  examples use the types of this chapter (`HostKey`, `KeyIntent`,
  `Modifier`, `Output` instead of an informal `Key`), and TV 6.7 and
  the mapping of TV 6.30 take the new form; ch. 6's list-of-behaviors
  examples (Rule 6.3, TV 6.19) and ch. 5's loop example (Rule 5.17) no
  longer use lists; ch. 1–6 open questions that
  pointed to ch. 7 now point to its rules.

- *After a fresh-reader review:*
  - `if`, `match` and blocks pass a coercion site's type to their
    branches (Rule 7.7); without this, the key-override and modifier-
    swap mappings and several ch. 6 vectors did not type.
  - A key intent formed at run time never fails: an added modifier wins
    over a suppressed one; the static error of Rule 3.12 applies in
    compile-time contexts (Rule 7.3). `Output`'s variant is `Kb`, so that
    `intent(…)` names only Rule 3.12's constructor.
  - Parameters cannot be assigned, so a parameter named in an effect
    list or marked compile-time always stands for its argument.
  - Compile-time contexts are defined (Rule 7.10): constants, arguments
    of compile-time parameters, and parameter-free compile-time
    evaluable expressions outside test blocks; `constant_saturation`
    applies to all of them. Of a behavior or function value, only the
    structure is known at compile time, not data such as a computed
    duration.
  - The catalog gained the compile-time parameter and `half` errors;
    an exported declaration without an effect list is pure, not an
    error.
  - Claim operands, the stuck-state graph (conditions on other
    variables taken as possibly true, so the analysis stays polynomial;
    keys under scoped values included) and zero-length loop iterations
    are defined. Timing-dependent unreachability is not analyzed; under
    Rule 5.10 a combo does not make a nested tap-hold's branch
    unreachable, so Principle 1.12's example does not arise.
  - Function values: an anonymous function takes its types from the
    site; calls through variables or fields perform the union of the
    candidates; functions with compile-time parameters are not values.
  - Defined `for … in a..b`, `loop`, `while`, `return`, block values,
    the types bound by wait outcomes, and which types count as "an
    output item or key intent".
  - Test vectors added for branch coercions, run-time key intents,
    bindings, promotion, deferring without a timeout, accepted
    equality, a zero timeout, saturation in a keymap entry and
    functions with compile-time parameters; TV 7.14 now exceeds 2³² µs.
- *Revised with ch. 9:* Rule 7.19 makes `self` an expression of type
  `InputSource` (an error in a behavior a resident can run) and lets a
  wait outcome match another input source with a pattern such as
  `Key(k)`; Rule 7.20 gains the rows for `self` in residents and for
  guards of waits that do more than read, and the row of Rule 5.14
  covers behaviors the keymap can start; Rule 7.3 has no short
  aliases. No expected output or verdict of a test vector of this
  chapter changes.
- *Revised when the MVP left the specification:* the owner decided that
  the order of implementation is a plan, not part of the language, so
  the MVP tags and sections are gone from every chapter and the order
  is planned outside the specification
  (`docs/implementation/order.md`). A language rule that
  discussion found is kept here: Rule 7.26 (the owner chose that an
  implementation leaving out a feature must reject programs that use
  it, naming the feature only as a recommendation). Rule 7.20 gains its
  row. *Claude's calls:* a feature is a construct, a library
  declaration or a build setting; warnings and the build report may be
  left out, but no rule that gives meaning to an accepted program may
  (so an implementation keeps the output backlog of Rule 4.23); an
  accepted verdict assumes no left-out feature.
- *Revised with the memory bound:* the memory a program needs is
  bounded at compile time (Rule 7.27), which Principle 1.11 promised
  and the existing rules nearly gave. Writing the rule down showed that
  claims were not bounded, so Rules 3.13 and 5.17 bound them (see
  ch. 5's decisions), and Rule 7.20 gains a row for that check. The
  owner chose not to check a program against the memory of its chip:
  that would put memory figures in every MCU description and repeat a
  check that linking the firmware already makes: code and constants too
  large for the flash, or data too large for the RAM, are found at link
  time, outside the language. *Claude's
  call:* memory held for input events and the link is the
  implementation's, within Rules 4.13 and 4.19.
- *In the consistency review of the whole specification:*
  - Decided with the owner: the built-in constants are a prelude that a
    module's declarations may shadow, with the warning
    `shadowed_builtin`; a shadowed constant stays reachable as
    `HostKey.X`, and a shadowing declaration cannot be imported by name,
    so the standard library's host-layout constants need no privilege
    (Rule 7.17; TVs 7.56, 7.57). Likewise a key, encoder or indicator
    of a keyset declared in another module never hides a built-in: it
    is written qualified, as `Pad.Z` (Rules 7.17, 10.5; TV 7.61). A local variable never read draws
    `unused_variable` unless its name begins with `_`, which catches a
    key name written in lower case (Rule 7.21; TV 7.58). The list of
    coercion sites is part of Rule 7.7 and includes behavior arguments,
    `return`, chain entries and typed initializers (TV 7.60).
    `bootloader(…)` and `reset()` have no type (Rules 6.9, 7.7).
    `unused_layer` is split into a check of the program and one of a
    module (Rule 7.20, after Rule 8.10).
  - *Claude's calls:* parameters are not reported as unused, since their
    names are labels callers may write; Rule 7.20 gains the rows the
    rules of chapters 5, 7, 8, 10 and 11 required but the table lacked
    (a `const` not compile-time evaluable, call arguments, a chain
    outside a keymap, a grid's layout name, a resident tapping a
    behavior, a half name in `bootloader`); Rule 7.19 states wait
    outcomes as patterns, as ch. 11 parses them; Rule 7.24 lists ch. 4's
    bounds; vectors that declared constants named like host keys use
    other names; TV 7.48 compares two key intents; TV 7.21 names where
    `when_key` comes from; the examples take the presses Rule 5.14
    requires and use the library's `chordal`.
- *After the consistency review, a look at the whole language for
  missing features:* the owner asked whether lists, parametric
  polymorphism, traits or functors would remove boilerplate across the
  chapters. Lists of the kind in the Open questions would: a tap dance
  as a list of steps, a leader key or a set of combos as a table passed
  to one library behavior, a sequence of taps as one behavior. The owner
  does not use combos or leader keys and does not want string macros
  yet, and a tap dance is already written by nesting steps (Examples)
  or with `linger` (ch. 9), so lists are left for a later revision.
  Parametric polymorphism and traits help library authors more than
  keymap authors, and every place they would fill has a fixed rule
  written so it can be read as their special case later (Rules 7.1,
  7.6, 7.7). Functors are not needed: every module is already written
  against the program's keyset as an abstract type, which the entry
  module fixes once (Rule 10.8), and a program has one keyset.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15, #59, #61), Rule 7.20 gains the row for a cycle of
  `become` within one reaction (Rule 5.17), and Rule 7.27 bounds the events
  waiting for their replay, which that rule makes possible. *Claude's
  call:* the exact number of slots stays the implementation's, as Rule
  7.27 leaves the memory of a program to it.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15), the finiteness of behavior structures is a rule (Rule
  7.10; TVs 7.63, 7.64). Rule 7.10 promised that a value's structure is
  known at compile time, but a behavior that wrapped its own parameter
  made values one level deeper with each press, which also broke Rule
  7.27. The check builds a graph of the places that make behavior
  values, with an edge where one place's value can end up inside
  another's, and rejects a cycle, as Rule 7.2 rejects a type that
  contains itself.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-15), a **burst** is the report changes committed at one
  timestamp, and its largest size sizes the output backlog (Rule 7.23).
  "A bounded number of report changes" did not say how far a burst
  reaches, so the backlog's capacity was not defined. Rule 4.23 now says
  what the backlog promises: one timestamp's burst never fills it.
  Rejected: analyzing the rate of input from the keys and their
  debounce, to promise that no accepted program fills the backlog. Input
  that keeps a program committing faster than *R* fills any finite
  queue, so that promise cannot be kept.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-16, #101), a loop not bounded at compile time that can go
  round with a total timeout of zero is an error (Rule 5.17; TV 7.65).
  Rule 7.23 named it as a warning, but its step never ends, so the
  keyboard would hang and no burst would bound it. Rejected: giving a
  timer due at once another meaning, such as firing in a later step at
  the same timestamp, which would still not end the timestamp.
- *Revised for the device work (milestone 4):* decided with the owner
  (2026-12-16, #104), the burst counts the timers that catch up (Rule
  5.8), except the second and later iterations of a loop not bounded at
  compile time; beyond that, a catch-up is like sustained
  overproduction, and Rule 4.23's resynchronization applies. Rejected:
  firing each timer only once when catching up, which would always lose
  the iterations a stall skipped, and would make their number depend on
  how long a pending activation took to decide (TV 5.7).
- *Revised when `for x in s` was implemented:* decided with the owner
  (2026-12-30, #110), `Bool` lists `false` before `true` (Rule 7.1), so
  a loop over a `Set<Bool>` visits `false` first. Rule 7.11 visits
  elements in the order their type lists them, and Rule 7.1 had named
  the values `true` and `false` without saying that this was an order.
  `false` first is the usual order of truth values, and the one Jobo's
  implementation already uses for `Bool` everywhere else, so no
  evaluator treats `Bool` as a special case. Rejected: `true` first,
  which follows the earlier wording but would make `Bool`'s loop order
  differ from its order everywhere else.

## Open questions left

- How names cross modules, what "exported" means exactly, where build
  settings (warning promotion, deferral capacity) are written, and
  versioning for incompatible changes: settled in ch. 10 (Rules 10.4,
  10.5, 10.11, 10.16).
- Spellings: type names, `const`, `@expect`, literals and the names of
  host keys: settled in ch. 11 (Rules 11.6, 11.9, 11.10 and the
  appendix); hexadecimal literals are left open there.
- Writing a function over keys as a grid in the shape of a layout:
  settled in ch. 8 (Rule 8.3).
- Lists. The design considered after the consistency review (see
  Decisions): `List<T>` is a compile-time type (Rule 7.18), and every
  list a run can hold is a subsequence of a list written in the
  program, so its greatest length is known at compile time and it fits
  a fixed-size representation. The operations only take elements away:
  `for x in xs`, `size(xs)`, the patterns `[]`, `[x]` and `[x, ..rest]`,
  and filtering `[x for x in xs if c]`, whose elements are those of
  `xs`. None can fail, and no generics are needed, since a length is
  never part of a type. List elements become coercion sites (Rule 7.7),
  and a parameter of type `List<Behavior>` is named in an effect list
  as a behavior parameter is (Rule 6.3). With them, a tap dance is
  `dance([Escape, CapsLock, F12], window: 200ms)`, a leader key and a
  set of combos are tables passed to one library behavior, and a
  sequence of taps is `macro([H, E, L, L, O])`. String literals turned
  into key intents through host-layout constants (ch. 9) would follow.
  Lists that grow at run time, such as a history of outputs, would need
  a capacity in their type and are a separate question.
- Generics, traits, wrapping operators, `inout` parameters, dividing
  durations, closures over compile-time values: each can be added later
  without changing existing programs. The
  operator table is closed until then (Rule 11.14); with traits, it
  would be read as their built-in implementations.
- Values whose size is decided at run time, and running out of memory as
  an effect (a later revision, if ever).
- Pointer reports, which would convert integers to report fields
  (saturating, presumably), in a later revision.
