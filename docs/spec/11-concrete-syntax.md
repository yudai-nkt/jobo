# 11. Concrete syntax

## Overview

Chapters 3–10 say what a Jobo program means. This chapter says how it
is written: which sequences of characters are programs, and how each
one is read as a tree of declarations, expressions and patterns that
the rules of the earlier chapters apply to. Until this chapter, every
example was labeled illustrative; from this chapter on, the examples of
the whole specification are written in the syntax defined here.

The syntax was chosen for three readers: a person editing a keymap, who
reads grids of key names far more often than anything else; the
compiler, which must reject a mistake rather than guess; and editor
tools — a formatter, a language server, syntax highlighting — which
must understand a file, even an unfinished one, without type-checking
it. The design in a few sentences:

- **Braces and semicolons.** Blocks are written in braces. Every item
  inside braces ends with `;`, and line breaks mean nothing, so a
  program's meaning never depends on where a line was broken, and a
  parser can resynchronize at the next `;` or `}` after an error. The
  two places where layout matters are a grid row, where whitespace
  separates cells, and a scenario's timeline, written in a subset of
  KDL, where a line break ends a node as `;` does.
- **Case tells names apart.** A name starting with an upper-case letter
  is a type, a variant, a constant or a key; one starting with a
  lower-case letter is a variable, a function, a behavior, a field or a
  module. In a pattern, a misspelled variant is therefore an error, not
  a new variable, and a tool can tell the two apart from the text
  alone.
- **Few symbols, chosen so that they cannot be confused.** Sets are
  written `#{a, b}` and combined with `|`, `&` and `-`; logic uses `&&`,
  `||` and `!`; effect lists start with the word `involves`. Where a
  symbol has two uses (`|` for union and for alternatives in a pattern,
  `-` for subtraction and set difference), the place or the types tell
  them apart.
- **No strings.** Jobo has no string values (Rule 3.12) and, in this
  revision, no string literals either: test names are identifiers.

The grammar is given in a variant of EBNF (Rule 11.1), with a
plain-English reading after each group of productions. Formatting is not
part of the language; the layout the official formatter produces is
described in a separate, non-normative
[formatting guide](../style/formatting.md).

## Concepts

Terms from earlier chapters (declaration, behavior, keymap, pattern,
grid, keyset, test block, …) are used as defined there.

- **Character** — a Unicode scalar value. A source file is a sequence
  of characters (Rule 11.2).
- **Token** — the smallest unit the grammar is written in: a name, a
  keyword, a literal or a punctuation mark (Rule 11.3).
- **Trivia** — whitespace and comments: characters between tokens that
  separate them but are not themselves tokens (Rule 11.3).
- **Doc comment** — a comment starting with `///`, attached to the
  declaration that follows it (Rule 11.3).
- **Upper name, lower name** — a name starting with an upper-case
  letter, and one starting with a lower-case letter or `_` (Rule
  11.4).
- **Reserved word** — a keyword that cannot be used as a name anywhere
  (Rule 11.5).
- **Contextual keyword** — a word with a special meaning only in
  certain places, and an ordinary name elsewhere (Rule 11.5).
- **Production** — one line of the grammar, defining a symbol as a
  pattern of tokens and other symbols (Rule 11.1).
- **Label** — the name a caller writes before `:` in a named argument,
  and the names of record fields and settings; a reserved word may be
  one (Rule 11.5).
- **Place** — what an assignment can change: a local or shared state
  variable, or a field of one (Rule 11.13).
- **Item** — one entry inside braces: a statement or expression in a
  block, a branch of a `match`, a part of a hardware declaration, an
  assertion of a test block, a part of a scenario block. Every item ends
  with `;` (Rule 11.7).
- **Timeline** — the input events and expected output events of a
  scenario, grouped by time, written in a subset of KDL (Rule 11.21).
- **Node** — one entry of a timeline: a name, its arguments and,
  in braces, its children (Rule 11.21). A node is not an item.
- **Head expression** — the expression after `if`, `match`, `while`,
  `for … in` or `chain`, which is followed directly by a brace
  (Rule 11.14).
- **Cell** — one entry of a grid row, a layout row or a row of names
  (Rule 11.17).
- **Syntax error** — a source file that is not a sequence of tokens
  matching the grammar, or that breaks a rule of this chapter
  (Rule 11.22).

## Rules

### Rule 11.1: Notation of the grammar

The grammar is written in the notation of the W3C XML 1.0
specification (section 6), with these conventions:

| notation | meaning |
|---|---|
| `Symbol ::= …` | defines *Symbol* |
| `"text"` | the token, or in lexical productions the characters, `text` |
| `A B` | *A* followed by *B* |
| `A \| B` | *A* or *B* |
| `A?` | *A* or nothing |
| `A*` | zero or more *A* |
| `A+` | one or more *A* |
| `( … )` | grouping |
| `[a-z]`, `[^"]` | in lexical productions, one character in, or not in, the class |
| `#x0A` | in lexical productions, the character with that code |
| `/* … */` | a comment on the grammar |

Lexical productions (Rules 11.2–11.6) define tokens from characters;
all other productions define the program from tokens, and trivia may
appear between any two tokens. Where a production cannot say something
— which of two readings is taken, or a restriction on what may appear
— the rule states it in prose.

*Reading:* the grammar is the usual "rule ::= pattern" notation found in
many language specifications.

*Consequences:* every production of this chapter can be checked
mechanically against the examples of chapters 3–11 (TV 11.1).

### Rule 11.2: Source text

A source file is UTF-8 encoded text. Outside comments, it contains
only characters of the ASCII range, and of those only the printable
characters, space, tab (`#x09`), line feed (`#x0A`) and carriage return
(`#x0D`). Any other character outside a comment is a syntax error.

*Reading:* code is ASCII; comments can be in any language.

*Consequences:* names, operators and literals can all be typed on any
keyboard layout, and no two characters that look alike can make two
different names (TV 11.3).

### Rule 11.3: Tokens, whitespace and comments

```ebnf
Token        ::= Name | Keyword | Literal | Punct
Whitespace   ::= (#x20 | #x09 | #x0A | #x0D)+
LineComment  ::= "//" [^#x0A]*
DocComment   ::= "///" [^#x0A]*
BlockComment ::= "/*" (BlockComment | CommentText)* "*/"
CommentText  ::= /* any characters that do not start "/*" or "*/" */
Punct        ::= "{" | "}" | "(" | ")" | "[" | "]" | "#{"
               | "," | ";" | ":" | "." | ".." | "=>" | "->" | "@"
               | "=" | ":=" | "|="
               | "==" | "!=" | "<" | "<=" | ">" | ">="
               | "+" | "-" | "*" | "/" | "%" | "!" | "&&" | "||" | "|" | "&"
```

The source is split into tokens and trivia from left to right, taking
at each point the longest sequence of characters that forms a token or
a piece of trivia (so `#{` is one token, and `:=` is not `:` followed
by `=`). Whitespace and comments are trivia. A comment that starts with
exactly three slashes is a doc comment; one with four or more is a line
comment. Block comments nest: `/* a /* b */ c */` is one comment. A
block comment not closed by the end of the file is a syntax error.

A doc comment is attached to the declaration (Rule 11.9), variant,
record field or parameter that directly follows it, ignoring other
trivia; several consecutive doc comments form one. A doc comment
followed by anything else is an ordinary comment. Any other comment is
attached as follows: a comment that ends a line on which a token comes
before it is attached to that token; any other comment (on a line of its
own, or before a token on its line) is attached to the next token. Attachment does not change
the meaning of a program; it says where a tool that rewrites the program
keeps each comment, and what a tool shows as a declaration's
documentation.

*Reading:* `//` comments to the end of the line, `/* … */` comments a
range and may contain another `/* … */`, and `///` documents the next
declaration. Line breaks and indentation mean nothing, except that a
line break ends a node of a scenario's timeline (Rule 11.21).

*Consequences:* a formatter can reflow a file without losing or moving
any comment (TV 11.4), and a language server shows the doc comment of a
declaration wherever it is used. Commenting out a region that already
contains a block comment works.

### Rule 11.4: Names

```ebnf
UpperName ::= [A-Z] NameChar*
LowerName ::= ([a-z] | "_" NameChar) NameChar*      /* not a reserved word */
NameChar  ::= [A-Za-z0-9_]
Name      ::= UpperName | LowerName
```

A lone `_` is not a name: it is the wildcard of patterns and the gap of
grids and layouts. The case of a name's first letter tells what it can
name:

| upper name | lower name |
|---|---|
| types and keysets (`Layer`, `Ortho3x10_6`) | variables and parameters (`l`, `rest`) |
| variants (`Nav`, `Some`, `Key`) | functions and behaviors (`hold_on_other_press`, `momentary`) |
| constants (`Term`, and the built-in `A`, `LShift`, `VolumeUp`) | shared state variables (`layers`) |
| physical keys, encoders, indicators, halves (`K0`, `E0`, `CapsInd`, `LeftHalf`) | keymap declarations, base and layer blocks (`keys`, `main_keys`) |
| boards, connectors and pins (`VirtualBoard`, `FootprintX`, `D2`, `P0_02`) | record fields and encoder directions (`count`, `cw`) |
| hardware declarations (`Pad`) | layouts (`ansi`, `wide`) and connector positions (`p0`, `vcc`) |
| matrices and round-robin matrices (`Mx`, `RR`) | modules and packages (`std`, `tap_hold`) |
| a layout inherited without a name, named after its keyset (`Ortho3x10_6`, Rule 10.7) | test and scenario blocks (`tap_quickly`) |

A declaration whose name has the wrong case for what it declares is a
syntax error. The names of warnings in annotations (Rule 11.9) are lower
names. Layout names are a namespace of their own: a layout is named only
after `grid` and in a keyset's layout declarations, so a layout may share
its name with any other declaration (Rule 10.5).

*Reading:* upper-case names are things you can match against —
values, variants, keys — and types; lower-case names are things that
hold or compute values.

*Consequences:* in a pattern, `Held` is a variant and `held` a new
variable, decided by the text alone (Rule 11.16), so a misspelled
variant is an error (TV 11.17). Built-in key names keep the form
earlier chapters used (`A`, `LShift`). A name such as `Left`, which is
a host key, would shadow it with a warning (Rule 7.17), so halves and
the standard library's hands are named `LeftHalf` and `LeftHand`.

### Rule 11.5: Keywords

The **reserved words** are:

```text
as        await     become    behavior  bind      board     chain
claim     connector const     deferring else      end       export
extends   false     fn        for       grid      hardware  if
implements import   in        involves  keymap    keyset    let
loop      main      mapping   match     over      resident  return
scenario  scoped    self      state     take      tap       test
true      type      var       while     with
```

```ebnf
Keyword      ::= ReservedWord
ReservedWord ::= /* one of the words above */
Label        ::= LowerName | ReservedWord
```

`as` and `with` have no meaning in this revision; they are reserved for
later revisions. A reserved word cannot be used as a name, except as a
**label**: a parameter label or argument name (Rule 11.12), a record
field name (Rules 11.10, 11.14, 11.16) or a setting name in a hardware,
keyset, board or connector declaration (Rule 11.20). So
`Firmware { hardware: Pad, keymap: keys }` and `board: VirtualBoard;` are
written with reserved words as labels.

The **contextual keywords** have a special meaning only where this
chapter says, and are ordinary lower names elsewhere:

| words | special in |
|---|---|
| `base`, `layer` | the start of a top-level declaration (Rule 11.18), so that a shared state variable can be named `layer` |
| `press`, `release`, `after`, `full`, `began`, `ended`, `led`, `on`, `off`, `suspend`, `resume`, `other`, `deferred` | the patterns of a wait (Rule 11.17) |
| `matrix`, `round_robin`, `encoder`, `indicator` | the parts of a hardware, keyset or board declaration (Rule 11.20) |
| `assert` | test blocks (Rule 11.21) |
| `deferral_capacity`, `at`, `expect`, `press`, `release`, `step`, `cw`, `ccw`, `led`, `on`, `off`, `suspend`, `resume`, `kb`, `cc`, `ind`, `bootloader`, `reset` | scenario blocks and their timelines (Rule 11.21) |

*Reading:* the reserved words are the ones you cannot name anything;
the others are special only inside the construct they belong to, so
`keys`, `press` or `step` can still be a parameter's name.

*Consequences:* a later revision can add a contextual keyword without
breaking a program that uses the word as a name (for example `when`
for conditions on layers, ch. 8). Reserving `with` keeps
it free for record updates or handlers (ch. 10, ch. 6 open questions).

### Rule 11.6: Literals

```ebnf
Literal     ::= IntLit | DurationLit | "true" | "false" | "(" ")"
IntLit      ::= Digit ("_"? Digit)*
DurationLit ::= IntLit ("us" | "ms" | "s")
Digit       ::= [0-9]
```

An integer literal is decimal; `_` may separate digits and has no
meaning (`2_000`). A duration literal is an integer literal directly
followed by a unit: microseconds, milliseconds or seconds. A literal
directly followed by a letter, digit or `_` that does not complete it
(`200m`, `5msx`) is a syntax error. There are no fractional literals:
one and a half seconds is `1s + 500ms`. An integer literal whose value
exceeds `Int.MAX`, or a duration literal exceeding `Duration.MAX`, is a
syntax error. A negative number is written with the prefix `-`
(Rule 11.14).

*Reading:* `200ms`, `1s`, `500us`, `42`, `2_000`. There are no
characters or strings.

*Consequences:* units are part of the literal, so `200` and `200ms` can
never be confused (Rule 3.12, TV 11.5).

### Rule 11.7: Items, semicolons and commas

Every item inside braces ends with `;`. This holds for statements and
expressions in a block, branches of a `match` and of a wait, entries of
a layer chain, grids, rows of a grid or layout, parts of a hardware,
keyset, board or connector declaration, assertions of a test block and
the parts of a scenario block before its timeline — also when the item
itself ends with `}`. The same holds for the
declarations that end with an expression (`type`, `const`, `state`,
`keymap … = …`, `resident … = …`, `bind`, `main`) and for imports.
A declaration that ends with its own braces (Rule 11.9) has no `;`
after them. A missing or extra `;` is a syntax error. A scenario's
timeline is not made of items: its nodes end as Rule 11.21 says.

In every list of elements — arguments and parameters, set, list and
record literals, record types, variant values, type arguments, import
lists and annotation arguments — elements are separated by `,`, and a
`,` after the last element is allowed.

*Reading:* braces hold items, each ending with `;`; parentheses and
values hold elements separated by commas. A `}` ending an item inside
other braces is followed by `;`, as in `match await { … };`.

*Consequences:* outside a timeline, whether an item has ended never
depends on a line break or on what comes next, so a formatter can
break any line between two tokens without changing the program, and an item can never run
into the next one by accident (TVs 11.6, 11.7).

### Rule 11.8: Modules and imports

```ebnf
Module     ::= Import* TopItem*
TopItem    ::= Annotation* "export"? Declaration | TestBlock | ScenarioBlock
Import     ::= "import" ModulePath ("." "{" ImportName ("," ImportName)* ","? "}")? ";"
ModulePath ::= LowerName ("." LowerName)*
ImportName ::= Name
```

*Reading:* a file starts with its imports, `import std.us;` or
`import std.tap_hold.{Hand, tap_or_hold};`, and then has its top-level
items: declarations (Rule 11.9), each optionally marked `export` and
preceded by annotations, and test and scenario blocks (Rule 11.21).

*Consequences:* the forms are those of Rule 10.3. Since imports come
first by the grammar, an import after a declaration is a syntax error
(Rule 10.1, TV 10.32).

### Rule 11.9: Declarations

```ebnf
Declaration ::= TypeDecl | ConstDecl | StateDecl | FnDecl | BehaviorDecl
              | KeymapDecl | BaseDecl | LayerDecl | ResidentDecl | BindDecl
              | MappingDecl | MainDecl
              | HardwareDecl | KeysetDecl | BoardDecl | ConnectorDecl
Annotation  ::= "@" LowerName "(" LowerName ("," LowerName)* ","? ")"
```

An annotation names warnings. `@expect(…)` is the expect annotation of
Rule 7.25; `@promote(…)`, allowed only on `main`, promotes the named
warnings to errors, and `@promote(all)` promotes all of them (Rules
7.25, 10.11). Annotations may also stand before an item in braces and
before a parenthesized expression, `@expect(x) (e)` (Rules 11.13,
11.14); at the start of an item, an annotation belongs to the item. Any
other annotation name is a syntax error. The reason for an expect annotation is written as a
comment next to it.

Which declarations may be marked `export` is Rule 10.4's.

*Reading:* a declaration is one of the kinds listed, each with its own
rule below; annotations such as `@expect(unreachable)` stand before it.

A value that is only the result of an expression is named with `const`
at the top level (or `let` in a block), whatever its type: `const HomeA
= hrm(A, LGui);` names a `Behavior`. The other kinds exist because each
does something naming a value cannot:

1. **It makes a type:** `type`, `keyset`.
2. **It holds mutable storage:** `state`.
3. **Its body means something other than a value computed now:** a `fn`
   body is evaluated when called; a `behavior` body runs as a process
   after a press, and only there can `self`, waits and `become` (with
   or without `tap`) be written; a `keymap` receives the shared state from the language
   and stays pure; `base` and `layer` are functions written as grids.
4. **It acts by existing, without being named:** nothing refers to a
   `resident`, a `bind` or a `mapping`, so the language collects them
   from every module of the program, checks how many there are and puts
   them in order; `main` is the one entry point the language looks for.
5. **It describes hardware and has no run-time value:** `hardware`,
   `board`, `connector`.

| declaration | kind | normative rules |
|---|---|---|
| `type` | 1 | 7.2 |
| `keyset` | 1 | 10.6, 10.8 |
| `state` | 2 | 3.6, 7.18 |
| `const` | value | 7.10 |
| `fn` | 3 | 7.13, 7.14 |
| `behavior` | 3 | 3.7, 5.1–5.12 |
| `keymap` | 3 | 3.8, 8.1, 10.12 |
| `base`, `layer` | 3 | 8.5, 8.6 |
| `resident` | 4 | 3.10, 10.13 |
| `bind` | 4 | 4.25, 7.19 |
| `mapping` | 4 | 5.16, 7.19, 10.13 |
| `main` | 4 | 10.11 |
| `hardware` | 5 | 4.1, 10.9 |
| `board`, `connector` | 5 | 4.2, 10.10 |

Listing residents and mappings in `main` instead would need lists, which
Jobo does not have outside hardware declarations, and would stop an
imported library module from contributing a resident (Rule 3.10).

*Consequences:* warnings are named only inside annotations, so warning
names never clash with names in the program.

### Rule 11.10: Types

```ebnf
TypeDecl   ::= "type" UpperName "=" (Variants | RecordType) ";"
Variants   ::= "|"? Variant ("|" Variant)*
Variant    ::= UpperName ("(" Type ("," Type)* ","? ")")?
RecordType ::= "{" (Field ("," Field)* ","?)? "}"
Field      ::= Label ":" Type
Type       ::= TypePath ("<" Type ("," Type)* ","? ">")? | "(" ")" | FnType
FnType     ::= "(" (Type ("," Type)* ","?)? ")" "->" Type
TypePath   ::= (Name ".")* UpperName
```

The built-in types are spelled `Bool`, `Int`, `Duration`, `()`,
`HostKey`, `Modifier`, `ConsumerControl`, `KeyIntent`, `Output`,
`Behavior`, `PhysicalKey`, `InputSource`, `Half`, `Firmware`, `Set<T>`
and `Option<T>`. In a type, `()` followed by `->` begins a function
type; otherwise it is the unit type. `<` and `>` enclose type arguments
only in types, where no expression can stand, so they are never
confused with comparison. By the longest-token rule, `Set<Layer>= …`
reads `>=`; a space before `=` is needed.

*Reading:* `type Layer = Nav | Sym;`, `type Step = Idle |
Counting(Int);` and `type Tap = { count: Int, last: Option<HostKey> };`
declare an enumeration, one with a value in a variant, and a record.
`(HostKey) -> Bool` is a function type, and `Ortho3x10_6.PhysicalKey` a
keyset's type.

*Consequences:* a long enumeration can be written one variant per line,
each line starting with `|` (TV 11.8).

### Rule 11.11: Constants, shared state and `main`

```ebnf
ConstDecl ::= "const" UpperName (":" Type)? "=" Expr ";"
StateDecl ::= "state" LowerName ":" Type "=" Expr ";"
MainDecl  ::= "main" "=" Expr ";"
```

The expression of `main` is a record literal of the built-in record
type `Firmware` (Rule 10.11), with the fields `hardware`, `board`,
`keymap` and `deferral_capacity`. Warning promotions are annotations of
`main` (Rule 11.9).

*Reading:* `const Term = 200ms;`, `state layers: Set<Layer> = #{};`,
`main = Firmware { hardware: Pad, keymap: keys };`.

*Consequences:* a constant has an upper name, so it can be used in a
pattern (Rule 7.15) without being read as a new variable.

### Rule 11.12: Functions and behaviors

```ebnf
FnDecl       ::= "fn" LowerName "(" Params? ")" ("->" Type)? Effects? Block
BehaviorDecl ::= "behavior" LowerName "(" Params? ")" Effects? Block
Params       ::= Param ("," Param)* ","?
Param        ::= "const"? (Label LowerName | LowerName) (":" Type)?
Effects      ::= "involves" Effect ("," Effect)*
Effect       ::= "await" | "claim" | LowerName
AnonFn       ::= "fn" "(" Params? ")" ("->" Type)? Block
```

A parameter may have a **label**, the name a caller writes before `:`
in a named argument, followed by the name the body uses (`tap t:
Behavior`; a call writes `tap: A`). A parameter without a label is
named by its own name. In a call, arguments without a label come
first and fill the parameters in the order they are declared; the
arguments that follow are named, by label or by the name of a
parameter without one, in any order. Every parameter receives exactly
one argument: an argument without a label after a named one, a
parameter given twice or not at all, and a name no parameter has are
static errors (TV 7.59). `const` marks a compile-time parameter (Rule
7.10). An effect list names effect kinds and parameters (Rules 6.3,
7.14); the kinds `await` and `claim` are written as their reserved
words; `involves` with no list cannot be written: a declaration without
`involves` that must write its list declares itself pure.

A function's or behavior's body is a block (Rule 11.13), whose value is
the function's result. An anonymous function (Rule 7.13) has the same
form without a name.

*Reading:*

```
export fn by_term(me: InputSource, o: Observation) -> Verdict {
  match o { SelfReleased => Tapped; TermEnded => Held; _ => Undecided; };
}

export behavior momentary(l: Layer) involves await, writes {
  scoped layers |= #{l};
  match await { release(self) => (); };
}
```

*Consequences:* every function and behavior has one shape, so a tool
finds a body by its braces, and turning a one-line body into several
lines adds lines without rewriting the first (TV 11.9).

### Rule 11.13: Blocks and statements

```ebnf
Block      ::= "{" (Annotation* Stmt ";")* "}"
Stmt       ::= LetStmt | AssignStmt | ScopedStmt | TapStmt | BecomeStmt
             | ClaimStmt | EndStmt | "take" | ReturnStmt | Expr
LetStmt    ::= ("let" | "var") LowerName (":" Type)? "=" Expr
AssignStmt ::= Place ":=" Expr
Place      ::= LowerName ("." Label)*
ScopedStmt ::= "scoped" Place (":=" | "|=") Expr
TapStmt    ::= "tap" Expr
BecomeStmt ::= "become" "tap"? Expr
ClaimStmt  ::= "claim" Expr
EndStmt    ::= "end" Expr
ReturnStmt ::= "return" Expr?
```

A block evaluates its items in order; its value is the value of its
last item if that item is an expression, and `()` otherwise (including
an empty block). `let` declares a local variable that is never assigned
again; `var` declares one that may be (Rule 7.5). There is no compound
assignment: a variable is updated by writing the new value out,
`total := total + i;`. `scoped x := e` is a scoped write (Rule 6.7) and
`scoped x |= s` a scoped add (Rule 8.8), which is not an abbreviation
of an assignment. An assignment is recognized by its operator: the
parser reads an expression and, if `:=` follows, requires the
expression to be a place. The first name of a place is a local variable,
a parameter, a shared state variable, or the qualifier of a module
imported in form 1 (Rule 10.3), so `shared.layers := #{};` writes the
exported state `layers` of that module; which one it is, name resolution
decides, and Rule 10.5 keeps a qualifier from sharing a name with a
declaration. The same holds for the place after `scoped`, and for the
value path of `bind` and of the inputs and expected outputs of a
timeline (Rules 11.19, 11.21): whatever can be named qualified can be
written qualified there.

*Reading:* a block is a sequence of items, each ending with `;`, and
gives the value of its last expression, as in Rust but without Rust's
rule that a final `;` discards the value.

*Consequences:* a `;` never changes a value, so it can be required
everywhere (Rule 11.7). Which variables change is visible at their
declaration (TV 11.10).

### Rule 11.14: Expressions and precedence

```ebnf
Expr        ::= OrExpr
OrExpr      ::= AndExpr ("||" AndExpr)*
AndExpr     ::= CmpExpr ("&&" CmpExpr)*
CmpExpr     ::= UnionExpr (CmpOp UnionExpr)?
CmpOp       ::= "==" | "!=" | "<" | "<=" | ">" | ">=" | "in"
UnionExpr   ::= InterExpr ("|" InterExpr)*
InterExpr   ::= AddExpr ("&" AddExpr)*
AddExpr     ::= MulExpr (("+" | "-") MulExpr)*
MulExpr     ::= PrefixExpr (("*" | "/" | "%") PrefixExpr)*
PrefixExpr  ::= ("-" | "!") PrefixExpr | PostfixExpr
PostfixExpr ::= Primary (Args | "." (Name | Label))*
Args        ::= "(" (Arg ("," Arg)* ","?)? ")"
Arg         ::= (Label ":")? Expr
Primary     ::= Literal | Name | "self" | "(" Expr ")" | SetLit | ListLit
              | RecordLit | Block | IfExpr | MatchExpr | WaitExpr
              | LoopExpr | WhileExpr | ForExpr | ChainExpr | AnonFn
              | Annotation "(" Expr ")"
SetLit      ::= "#{" (Expr ("," Expr)* ","?)? "}"
ListLit     ::= "[" (Expr ("," Expr)* ","?)? "]"
RecordLit   ::= TypePath "{" (Label ":" Expr ("," Label ":" Expr)* ","?)? "}"
LoopExpr    ::= "loop" Block
WhileExpr   ::= "while" HeadExpr Block
ForExpr     ::= "for" LowerName "in" (HeadExpr | HeadExpr ".." HeadExpr) Block
HeadExpr    ::= Expr     /* without a RecordLit not enclosed in (), [] or {} */
```

The operators, from the tightest to the loosest:

| level | operators | operands | associativity |
|---|---|---|---|
| 1 | call `f(…)`, field `x.f` | | left |
| 2 | prefix `-`, `!` | `Int`; `Bool` | — |
| 3 | `*` `/` `%` | `Int`; `*` also a `Duration` and an `Int`, in either order (Rules 7.8, 7.9) | left |
| 4 | `+` `-` | `Int`, `Duration`; `+` also modifier and key intent (Rule 3.12); `-` also sets (difference) | left |
| 5 | `&` | sets (intersection) | left |
| 6 | `\|` | sets (union) | left |
| 7 | `==` `!=` `<` `<=` `>` `>=` `in` | | none: `a < b < c` is a syntax error |
| 8 | `&&` | `Bool` | left |
| 9 | `\|\|` | `Bool` | left |

Applying an operator to operands of other types is a type error
(Rule 7.6); in particular `|` and `&` on `Bool`, and `||` and `&&` on
sets, are errors, which a compiler reports with the other operator as a
hint. "Not in" is written `!(x in s)`; `!x in s` means `(!x) in s`.

The table is closed: a program cannot define new operators or give an
operator a meaning for its own types. An operator's meaning is the row
of the table that matches the types of its operands, which are always
known when the operator is checked (Rule 7.6), so choosing the row needs
no inference.
The size of a set `s` is `size(s)`, a built-in function.

A list literal `[…]` is allowed only in a hardware, keyset, board or
connector declaration, as an argument or as the value of a setting,
where it gives an ordered list of pins (Rule 11.20); anywhere else it
is a syntax error. A head
expression must not contain a record literal unless the literal is
enclosed in `()`, `[]` or `{}`: in `match x { … }`, the brace always
begins the branches. `Int.MIN` has no literal (Rule 11.6 has no
negative literals, and `-2147483648` exceeds `Int.MAX` before the `-`
applies); it is written by its name.

*Reading:* the usual precedence of C-family languages, with set
operators placed as in Python: `ks - #{k}`, `base | #{l}`,
`sides(m) & mods == #{}` all mean what they look like.

*Consequences:* no expression needs parentheses that a reader of C,
Rust or Python would not expect, and the ones that would be ambiguous
are rejected (TVs 11.11, 11.12).

### Rule 11.15: `if`

```ebnf
IfExpr ::= "if" HeadExpr Block ("else" (IfExpr | Block))?
```

`if` is shorthand for `match`:

- `if c B₁ else B₂` means `match c { true => B₁; false => B₂; }`;
- `if c B` means `match c { true => B; false => (); }`;
- `else if c …` is `else { if c …; }`.

No rule of chapters 3–10 mentions `if` separately; each applies to the
`match` it stands for.

*Reading:* `if` exists for readability; to the language, it is a
`match` on a `Bool`.

*Consequences:* type checking, effects, exhaustiveness and the
unreachable-branch warning treat `if` exactly as the `match` it stands
for, with no rules of their own (TV 11.13).

### Rule 11.16: Patterns

```ebnf
Pattern      ::= OnePattern ("|" OnePattern)*
OnePattern   ::= "_" | LowerName | Literal | "-" IntLit
               | ValuePath ("(" Pattern ("," Pattern)* ","? ")")?
               | ValuePath "{" (FieldPattern ("," FieldPattern)* ","?)? "}"
               | "(" Pattern ")"
ValuePath    ::= (LowerName ".")* UpperName ("." Name)*
FieldPattern ::= Label (":" Pattern)?
```

A lower name is a variable pattern, which matches anything and binds
the name (Rule 7.15). A value path is a variant (`Some(x)`, `Key(k)`,
`Layer.Nav`), a constant or built-in constant (`A`, `Term`, `us.Plus`),
a physical key (`K0`, Rule 8.2), an encoder direction (`E0.cw`), or a
narrowing pattern (`Ortho3x10_6(s)`, Rule 10.8); a value path that names
none of these is an error. A field pattern without `:` binds the field
to a variable of the same name.

*Reading:* upper-case names in a pattern are values to match; lower-case
names are new variables.

*Consequences:* Rule 8.2's distinction between a key name and a
variable, and Rule 7.17's no-shadowing rule, are decided without looking
up names: `K99` is a key that must exist, `k` is a variable
(TV 11.14).

### Rule 11.17: `match`, waits and grids

```ebnf
MatchExpr    ::= "match" HeadExpr MatchBody
MatchBody    ::= "{" (Annotation* (Branch | Grid) ";")* "}"
Branch       ::= Pattern ("if" Expr)? "=>" Body
Body         ::= Stmt              /* not a LetStmt */
WaitExpr     ::= "match" "await" "deferring"? "{" (Annotation* WaitBranch ";")* "}"
WaitBranch   ::= Outcome ("|" Outcome)* ("if" Expr)? "=>" Body
Outcome      ::= ("press" | "release") "(" Subject ")"
               | "after" "(" Expr ")" | "full"
               | ("began" | "ended") "(" Pattern ")"
               | "led" "(" Pattern "," ("on" | "off" | "_") ")"
               | "suspend" | "resume"
Subject      ::= "self" | ("other" | "deferred") Pattern? | Pattern
Grid         ::= "grid" Name? "{" Row+ "}"
Row          ::= Cell+ ";"
Cell         ::= "_" | CellExpr
CellExpr     ::= CellPrimary (Args | "." (Name | Label))*
CellPrimary  ::= Literal | Name | "self" | "(" Expr ")" | SetLit
```

The outcomes of a wait are the events and timers of chapters 3 and 5:
`press(self)`, `press(other s)`, `press(other Key(k))`, `release(deferred
_)`, `after(200ms)`, `full`, `began(x)`, and so on. They are not
variants of a type (there is no event type, ch. 7); their words are
contextual keywords. `after` takes an expression, the duration;
everything else in an outcome is a pattern. Directly after `press(` or
`release(`, the words `other` and `deferred` are always the keywords, so
`press(other)` is never a variable pattern named `other`.

In a grid row, cells are separated by whitespace or comments at the top
level: two tokens of a row that are not inside parentheses, brackets or
braces of the cell, and that have trivia between them, belong to
different cells; tokens without trivia between them belong to the same
cell. Each cell must then be a gap or a cell expression: a name, a
literal, a set literal or a parenthesized expression, followed by any
calls and field accesses, with no trivia before their `(` or `.`. Any
other expression in a cell — an operator expression (`LCtrl + C`,
`-1`), a record literal, a block, `if` or `match` — must be
parenthesized, and is otherwise a syntax error. The same holds
for the rows of a layout, of a keyset's keys and of a matrix
(Rule 11.20).

*Reading:* a grid is written as a picture of the keyboard, one row per
line, cells separated by spaces, each row ending with `;`:

```
grid ansi {
  Q  W  E  R  T  toggle(Game);
  _  _  tap_or_hold(tap: Space, hold: momentary(Nav), term: 200ms, decide: by_term)  (LCtrl + C)  _  _;
};
```

*Consequences:* a call with spaces after its commas is still one cell,
since the spaces are inside its parentheses. This is the only place
where whitespace changes how tokens are grouped, and it is confined to
rows, where the reader sees cells by the spaces between them
(TVs 11.15, 11.16).

### Rule 11.18: Keymaps, bases, layers and chains

```ebnf
KeymapDecl ::= "keymap" LowerName (BlockParam? MatchBody | "(" Params ")" "=" Expr ";")
BaseDecl   ::= "base" LowerName BlockParam? MatchBody
LayerDecl  ::= "layer" LowerName BlockParam? MatchBody
BlockParam ::= "(" LowerName ":" Type ")"
ChainExpr  ::= "chain" HeadExpr "{" (UpperName "=>" Expr ";")* "}" "over" Expr
```

`keymap keys { … }` and `keymap keys(src) = e;` are the two forms of
Rule 8.1; `base` and `layer` blocks are those of Rules 8.5 and 8.6, and
a layer chain that of Rule 8.7. A keymap of the first form, a base block
and a layer block may write their parameter with its type
(`layer nav(src: Ortho.InputSource) { … }`). A keymap declaration always has a name.

*Reading:*

```
keymap keys(src) = chain layers {
  Sym => sym_keys(src);
  Nav => nav_keys(src);
} over main_keys(src);
```

*Consequences:* the expression after `over` extends as far as an
expression can, so `over match alpha { … }` needs no parentheses.

### Rule 11.19: Residents, bindings and mappings

```ebnf
ResidentDecl ::= "resident" LowerName (Block | "=" Expr ";")
BindDecl     ::= "bind" ValuePath "=" Expr ";"
MappingDecl  ::= "mapping" LowerName "(" LowerName "," LowerName ","? ")" Block
```

These are the declarations of Rules 3.10, 4.25 and 5.16. A mapping's
two parameters are the claim and the modifiers; their types are given
by Rule 7.19 and are not written.

*Reading:* `resident typing = track_typing(idle: 150ms);`,
`bind CapsInd = host.caps_lock;`, `mapping caps(c, mods) { … }`.

*Consequences:* a mapping, like a function, has a block as its body.

### Rule 11.20: Hardware, keysets, boards and connectors

```ebnf
HardwareDecl  ::= "hardware" UpperName ("implements" TypePath)? Parts
KeysetDecl    ::= "keyset" UpperName ("extends" TypePath)? Parts
BoardDecl     ::= "board" UpperName ("implements" TypePath ("," TypePath)*)? Parts
ConnectorDecl ::= "connector" UpperName Parts
Parts         ::= "{" (Annotation* Part ";")* "}"
Part          ::= Label ":" Expr                              /* a setting */
                | Name "=" Expr                               /* a wiring or mapping */
                | UpperName ":" Cell+                         /* a half and its board or keys */
                | PartKind UpperName ("=" Expr)?              /* a named part */
                | Name Name? Parts                            /* a section */
                | Cell+                                       /* a row */
PartKind      ::= "matrix" | "round_robin" | "encoder" | "indicator"
```

A part is told apart from the others by its first tokens, tried in
this order: a label followed by `:` is a setting; a name followed by
`=` a wiring; an upper name followed by `:` a half; one of the part
kinds followed by an upper name and then `=` or `;` a named part; one
or two names followed by `{` a section; anything else a row. A row
stands only inside a section (keys, a layout, a matrix grid, a keyset's
halves); a row directly in a declaration is a syntax error. The
parts each declaration may contain, and their meaning, are those of
chapters 4 and 10; their spellings are:

| part | form | rule |
|---|---|---|
| board of a keyboard that is not split | `board: VirtualBoard;` or `board: AnyBoardWith(FootprintX);` | 4.2, 10.10 |
| keys | `keys { K0 = direct(D2, active: Low); Mx { K00 K01; K10 K11; }; };` | 4.4–4.7 |
| keys of a keyset | `keys { L00 L01 L02; L10 L11 L12; };` | 10.6 |
| direct-pin key | `direct(P, active: Low)` or `High`, optionally `debounce: …` | 4.5, 4.11 |
| matrix | `matrix Mx = matrix(rows: [R0, R1], cols: [C0, C1], diodes: ColToRow);` (`RowToCol`, `ColToRow`, `PerKey`); a key `Mx(R0, C1)`, in a duplex matrix `Mx(R0, C1, RowToCol)`, or a row-and-column grid `Mx { … };`; a key optionally `debounce: …`, as in `Mx(R0, C1, debounce: …)` | 4.6, 4.11 |
| round-robin matrix | `round_robin RR = round_robin(pins: [P0, P1, P2], interrupt: P3);`; a key `RR(drive: P0, read: P1)`, optionally `debounce: …` | 4.7, 4.11 |
| encoder | `encoder E0 = encoder(a: D6, b: D7, resolution: 4);`, optionally `reversed: true`; in a keyset, `encoder E0;` | 4.9, 10.6 |
| indicator | `indicator CapsInd = led(D9, lit: High);`; in a keyset, `indicator CapsInd;` | 4.25, 10.6 |
| layout | `layout ansi { K0 K1 K2; _ K3 K4; };` or without a name | 4.8 |
| halves | `halves { LeftHalf: VirtualBoard; RightHalf: VirtualBoard; link: serial(LeftHalf.D1, RightHalf.D1); host_half: LeftHalf; };` or `host_half: detected(by: usb_power(D0));`, and optionally `handedness: pin(D5, low: LeftHalf, high: RightHalf);`, whose pins are not qualified (Rule 4.10); in a keyset, `halves { LeftHalf: L0 L1; RightHalf: R0 R1; };` | 4.10, 10.6 |
| debounce | `debounce: debounce(press: eager(5ms), release: deferred(5ms));` | 4.11 |
| host connection | `host: usb();`, optionally with `remote_wakeup: true` (Rule 4.21) and `capacity: 6`, a positive integer that limits host keys and consumer controls alike (Rule 4.22); both values are known at compile time, and either may be left out (no remote wakeup, an unlimited capacity) | 4.21, 4.22 |
| power | `power: power(idle: …, deep_sleep: 1800s);`, the deep-sleep value a duration | 4.17, 4.18 |
| link timeout | `link_timeout: 500ms;` inside `halves` | 4.19 |
| delivery bound | `latency: 20ms;` | 4.13 |
| boot keys | `boot_keys: #{K0};`, at most one key per half | 6.11 |
| a board's MCU, printed names, connector positions, reserved pins and bootloader | `mcu: mcu.Virtual;`, `pins { D2 = P2; };`, `FootprintX { p0 = D2; };`, `reserved: [P10, P11];`, `bootloader: boot.X;` | 4.2, 10.10 |
| a board's on-board parts | `parts { Led = P21; };`, each part named and wired to a pin | 4.3 |
| a connector's positions | `positions { p0: Io; vcc: Power; gnd: Ground; };` | 4.2 |

In a split keyboard, a pin reference is qualified by its half
(`LeftHalf.D2`), except in host-half detection and handedness (Rule
4.10). The parts of a board and of a connector (ch. 4, Concepts) use
the same forms, as the last rows of the table show.

*Reading:* a hardware declaration is a list of settings (`name:
value;`), wirings (`K0 = …;`), named parts (`encoder E0 = …;`) and
sections in braces (`keys { … };`, `layout { … };`).

*Consequences:* all four declarations share one grammar, so a tool
handles them alike, and adding a setting in a later revision changes no
production.

### Rule 11.21: Test blocks and scenario blocks

```ebnf
TestBlock     ::= "test" LowerName "{" ("assert" Expr ";")* "}"
ScenarioBlock ::= "scenario" LowerName "{" (ScenarioPart ";")* Timeline "}"
ScenarioPart  ::= "keyset" TypePath
                | "keymap" (Place | MatchBody)
                | "deferral_capacity" IntLit
Timeline      ::= AtNode*
AtNode        ::= "at" Time "{" (Input End)* ("expect" "{" (Output End)+ "}" End)? "}" End
Time          ::= IntLit ("." Digit Digit? Digit?)?      /* no trivia inside */
Input         ::= ("press" | "release") ValuePath
                | "step" ValuePath ("cw" | "ccw")
                | "led" ValuePath ("on" | "off")
                | "suspend" | "resume"
Output        ::= ("kb" | "cc") ValuePath*
                | "ind" ValuePath ("on" | "off")
                | "bootloader" ValuePath? | "reset"
End           ::= ";" | /* a line break */ | /* before "}" */ | /* the end of the text */
```

A test block has a name and the assertions of Rule 6.12. A scenario
block has a name and the parts of Rule 6.13: first its optional keyset,
keymap and deferral capacity, each an item ending with `;` (Rule 11.7),
then its timeline, which runs to the block's closing `}`. The names of
a module's test blocks and scenario blocks are unique among them.

A **timeline** is written in a subset of KDL version 2
([kdl.dev](https://kdl.dev)), read with the tokens and trivia of this
chapter. Every timeline is a valid KDL document on its own, and KDL
reads it as the same nodes.

- **`at` nodes.** A timeline is a sequence of `at` nodes. An `at` node
  gives a time and, in braces, its children: the input events at that
  time, in the order they are processed, then, optionally and last, one
  `expect` node whose children are the output events expected at that
  time, in order. An `at` node has at least one child.
- **Times** are milliseconds of semantic time since the start of the
  run: a decimal integer literal without `_`, optionally followed by `.`
  and one to three digits, so that a time is a whole number of
  microseconds (`0`, `200`, `25.001`). Its integer part is at most
  `Int.MAX`, as for any integer literal (Rule 11.6), so the latest time
  is just under 2³¹ ms. The `at` times of a timeline are strictly
  increasing (Rule 6.13): everything at one time is in one `at` node.
- **Node ends.** A node ends with `;`, with a line break, or directly
  before the `}` that closes the braces it stands in; the last `at`
  node of a text that holds only a timeline also ends at the end of the
  text. A **line break** is, outside a comment, a line feed, a carriage
  return followed by a line feed (one line break), or a carriage return
  alone; it is also the line feed that ends a line comment, with a
  carriage return directly before it. A newline inside a block comment
  is not a line break. A line break from a node's name up to the `{` of
  its children, or up to its end if it has none, ends the node: so
  `press` followed by a line break and `K0` is a syntax error, and so is
  `at 0` followed by a line break and `{`. Anywhere else in a timeline
  (after a `{`, after a node's end, before a `}`) a line break is
  trivia. Two nodes on one line without `;` between them (`press K0
  release K1`) are a syntax error. Timelines are the one place where a
  line break ends something (Rule 11.7).
- **Spacing.** Whitespace or a block comment separates a node's name
  and each of its arguments, as KDL requires. No trivia stands
  inside a time (`25.001`) or a value path (`HostKey.A`), which KDL
  would read as several values.
- **Comments** are those of Rule 11.3, restricted so that KDL reads
  them alike. A line comment in a timeline contains no character that
  KDL v2 reads as a line break and Rule 11.3 does not: no vertical tab
  (U+000B), form feed (U+000C), next line (U+0085), line separator
  (U+2028) or paragraph separator (U+2029), and no carriage return
  other than one directly before its closing line feed. No comment in a
  timeline contains a code point that KDL v2 disallows in a document:
  U+0000–U+0008, U+000E–U+001F, U+007F, U+200E–U+200F, U+202A–U+202E,
  U+2066–U+2069 and U+FEFF. A comment that does is a syntax error,
  although Rule 11.2 allows these characters in comments elsewhere.
  (Surrogates, which KDL v2 also disallows, cannot occur in UTF-8
  text.) KDL's other forms (strings, properties, type annotations, `/-`,
  `#true`, raw strings) are not part of a timeline, nor is the vector
  notation of ch. 2, which only the specification's test vectors use. Any of them in a scenario block is
  a syntax error; one of ch. 2's vector nodes is reported as vector
  notation.
- **The empty timeline** has no `at` node. The scenario runs to the end
  of timestamp 0 and expects nothing (Rule 6.13).

The input events are `press K1` and `release K1`, an encoder step
`step E0 cw` or `step E0 ccw`, a host LED change `led Caps on` or `led
Caps off`, and `suspend` and `resume`. The output events are a change of
the keyboard report to one with the modifiers and host keys listed,
`kb LShift A`, or to an empty one, `kb`; the same for the consumer
report, `cc VolumeUp` and `cc`; an indicator change `ind CapsInd on` or
`ind CapsInd off`; and the output events of Rules 6.9 and 6.10,
`bootloader`, `bootloader RightHalf` and `reset`. Arguments are value
paths, or the words `cw`, `ccw`, `on` and `off`; the nodes are those of
ch. 2's test vectors.

*Reading:*

```
scenario tap_quickly {
  at 0 { press K1 }
  at 120 {
    release K1
    expect { kb A; kb }
  }
}
```

K1 is pressed at 0 ms and released at 120 ms; at 120 ms the keyboard
report is expected to change to one with `A`, then to the empty one.

*Consequences:* a test vector's timeline that uses no vector notation
can be copied into a scenario block as it is, after the block's parts.
The text from the end of the parts to the block's `}` is KDL, so a tool
that reads KDL reads a scenario, and `jobo run` reads and writes
timelines in the same form. Nodes end at line breaks, as KDL's do,
which only a timeline allows: since a timeline holds only events,
nothing else in the program can change meaning where a line is broken.

### Rule 11.22: Syntax errors

A source file is a syntax error if it is not a `Module` of this
grammar, or if it breaks any restriction this chapter states in prose.
A syntax error is a static error (Rule 7.20) whose scope is one module.
The grammar is unambiguous: every source file that is a `Module` is
one in exactly one way, given the choices this chapter states (the
longest token, the readings of `()`, of head expressions, of grid cells,
of `other` and `deferred` in outcomes, of annotations at the start of an
item, the order in which parts are told apart, the extent of the
expression after `over`, the end of a timeline's nodes, and the
precedence table).

How a compiler or tool recovers from a syntax error to report further
errors is not specified. The grammar is designed for it: every item ends
with `;`, every node of a timeline with `;` or a line break, and every
group is closed by `}`, `)` or `]`, so a parser can skip to the next of
these and continue.

*Reading:* a program either parses one way or is rejected; nothing is
left to the implementation's guess.

*Consequences:* two implementations, a formatter and a language server
all read the same tree from the same file (TV 11.2).

## Examples

The three programs of the design discussion, written in the final
syntax.

**A behavior.** Backspace when tapped, Shift when held with another key,
repeated Backspace when held alone (Rule 5.6):

```
behavior bspc_shift() {
  match await {
    release(self) => tap Backspace;
    press(other)  => become LShift;
    after(200ms)  => {
      claim Backspace;                    // the host repeats it
      match await {
        press(other)  => { end Backspace; become LShift; };
        release(self) => end Backspace;
      };
    };
  };
}
```

**A keymap with a layer.**

```
import std.tap_hold.{tap_or_hold, by_term};

type Layer = Nav;
state layers: Set<Layer> = #{};

behavior momentary(l: Layer) involves await, writes {
  scoped layers |= #{l};
  match await { release(self) => (); };
}

base main_keys {
  grid {
    A  S  bspc_shift();
    _  tap_or_hold(tap: Space, hold: momentary(Nav), term: 200ms, decide: by_term)  (LCtrl + C);
  };
  E0.cw  => VolumeUp;
  E0.ccw => VolumeDown;
}

layer nav_keys {
  grid {
    Left  Down  Right;
    _     None  None;
  };
  _ => None;
}

keymap keys(src) = chain layers { Nav => nav_keys(src); } over main_keys(src);
```

**A hardware declaration, a board and `main`.**

```
export connector FootprintX {
  positions { p0: Io; p1: Io; p2: Io; p3: Io; p4: Io; p5: Io; p6: Io; vcc: Power; gnd: Ground; };
}

export board VirtualBoard implements FootprintX {
  mcu: mcu.Virtual;
  pins { D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6; D7 = P7; D8 = P8; };
  FootprintX { p0 = D2; p1 = D3; p2 = D4; p3 = D5; p4 = D6; p5 = D7; p6 = D8; };
  reserved: [P10, P11];
  parts { Led = P21; };
}

hardware Pad {
  board: VirtualBoard;
  keys {
    K0 = direct(D2, active: Low);
    K1 = direct(D3, active: Low);
    K2 = direct(D4, active: Low);
    K3 = direct(D5, active: Low);
    K4 = direct(D6, active: Low);
  };
  encoder E0 = encoder(a: D7, b: D8, resolution: 4);
  layout {
    K0 K1 K2;
    _  K3 K4;
  };
  debounce: debounce(press: eager(5ms), release: eager(5ms));
  host: usb();
}

@promote(all)
main = Firmware { hardware: Pad, keymap: keys };
```

**A scenario.**

```
scenario hold_for_shift {
  at 0 { press K2 }
  at 50 {
    press K0
    expect { kb LShift; kb LShift A }
  }
  at 80 {
    release K0
    expect { kb LShift }
  }
  at 100 {
    release K2
    expect { kb }
  }
}
```

## Negative examples

- **A set written with plain braces.** `layers := base_value(layers) |
  {l};` — `{l}` is a block whose value is `l`, a `Layer`, not a set, so
  `|` is applied to a set and a `Layer`: a type error. Sets are written
  `#{l}`.
- **A missing `;` after an inner `}`.** In
  `match await { release(self) => () }` inside a block, the block's next
  item runs into the `match`: a syntax error naming the place where `;`
  is expected (TV 11.6).
- **A misspelled variant.** `match v { Tapped => …; Helld => …; }` —
  `Helld` is an upper name, so it must be a variant: an error (unknown
  variant), not a variable that matches everything (TV 11.17).
- **An operator in a grid cell.** `grid { A LCtrl + C B; }` — the row
  has the cells `A`, `LCtrl`, `+`, `C`, `B`, and `+` is not a cell
  expression: a syntax error suggesting `(LCtrl + C)` (TV 11.15).
- **A record literal after `match`.** `match Tap { count: 1 } { … }` —
  the first `{` begins the branches, so `count: 1` is read as a branch:
  a syntax error. Writing `match (Tap { count: 1 }) { … }` is accepted.
- **Chained comparison.** `if 0 < n < 10 { … }` — a syntax error;
  write `0 < n && n < 10`.
- **"Not in" without parentheses.** `if !l in layers { … }` — means
  `(!l) in layers`: a type error, since `!` takes a `Bool`; the compiler
  suggests `!(l in layers)`.
- **Assigning a `let`.** `let n = 1; n := n + 1;` — a static error
  (Rule 7.5): `n` is declared with `let`; declare it with `var`.

## Test vectors

Vectors are read as the [Notation guide](02-notation.md#test-vectors) says. Unless a vector says otherwise,
its program is one module on the hardware `Pad` of ch. 4's first
example; `Layer`, `layers`, `momentary` and the blocks a keymap names
are those of ch. 8's Test vectors; `tap_or_hold` with three arguments
is the simple tap-hold of ch. 5's Examples; and a vector that shows no
keymap has `keymap keys { _ => A; }`.

### TV 11.1 — The examples parse *(static)*

Every code block of chapters 3–11 that is not marked `text`, `ebnf`,
`mermaid` or `kdl`, is not a negative example, and is not a vector whose
expected verdict is a syntax error, read as a `Module` (a fragment as the
item, expression or declaration it stands for, with `…` standing for
omitted code, and a block whose parts are headed by a `// file` comment
as one module per file); and every block marked `kdl` in those
chapters, read not as a module but as a `Timeline` of Rule 11.21
extended with the vector notation of ch. 2.

Expected: **accepted** by the grammar. Follows from: Rules 11.1–11.21.

### TV 11.2 — One reading *(static)*

```
const Sum = 1 + 2 * 3 - 4;
const Keys = #{A, B} | #{C} & #{A, C} - #{C};
```

Expected: **accepted**; `Sum` is `1 + (2 * 3) - 4` = 3, read
`(1 + (2 * 3)) - 4`; `Keys` is `#{A, B} | (#{C} & (#{A, C} - #{C}))` =
`#{A, B}`. Follows from: Rules 11.14, 11.22.

### TV 11.3 — A non-ASCII character in code *(static)*

```
const Térm = 200ms;   // a comment in any language is fine: 日本語
```

Expected: **error** — `é` is outside a comment. Follows from:
Rule 11.2.

### TV 11.4 — Comments are trivia *(static)*

```
/* a /* nested */ comment */
/// The tapping term.
const Term = 200ms; // trailing
const Short = /* inline */ 150ms;
```

Expected: **accepted**; the doc comment is attached to `Term`. Follows
from: Rule 11.3.

### TV 11.5 — Literals *(static)*

```
const A1 = 2_000;
const D1 = 1s + 500ms;
const D2 = 200m;
```

Expected: **error** — `200m` is an integer literal directly followed by
a letter that does not complete a unit. `A1` and `D1` are accepted.
Follows from: Rule 11.6.

### TV 11.6 — `;` after an inner `}` *(static)*

```
behavior b() {
  match await { release(self) => (); }
  tap A;
}
```

Expected: **error** — `;` expected after the `}` of the `match`.
Follows from: Rule 11.7.

### TV 11.7 — Line breaks mean nothing *(static)*

```
behavior toggle(l: Layer) involves reads, writes {
  layers := if l in layers
    { base_value(layers) - #{l}; }
  else
    { base_value(layers) | #{l}; };
}
```

Expected: **accepted**, with the same meaning as the same text on one
line. Follows from: Rules 11.3, 11.7.

### TV 11.8 — A leading `|` *(static)*

```
type Observation =
  | OtherPressed(InputSource)
  | OtherReleased(InputSource)
  | TermEnded
  | SelfReleased;
```

Expected: **accepted**. Follows from: Rule 11.10.

### TV 11.9 — Function bodies are blocks *(static)*

```
fn double(x: Int) -> Int = x * 2;
```

Expected: **error** — a function's body is a block:
`fn double(x: Int) -> Int { x * 2; }`. Follows from: Rule 11.12.

### TV 11.10 — `let` and `var` *(static)*

```
fn sum_to_eight() -> Int {
  var total = 0;
  let step = 1;
  for i in 0..8 { total := total + i * step; };
  total;
}
```

Expected: **accepted**; declaring `total` with `let` is an **error**
(Rule 7.5). Follows from: Rules 11.13, 7.5.

### TV 11.11 — `|` on `Bool` *(static)*

```
fn either(a: Bool, b: Bool) -> Bool { a | b; }
```

Expected: **error** — `|` takes sets; the compiler may suggest `||`.
Follows from: Rule 11.14.

### TV 11.12 — Chained comparison *(static)*

```
fn small(n: Int) -> Bool { 0 < n < 10; }
```

Expected: **error** — comparisons do not associate. Follows from:
Rule 11.14.

### TV 11.13 — `if` without `else` *(static)*

```
type Layer = Nav | Sym;
fn f(l: Layer) -> Int {
  if l == Nav { return 1; };
  0;
}
```

Expected: **accepted**; the `if` stands for
`match l == Nav { true => { return 1; }; false => (); }`. Follows from:
Rule 11.15.

### TV 11.14 — Key names and variables in patterns *(static)*

Setup: a keyboard with keys `K0` and `K1`.

```
fn f(s: InputSource) -> Int {
  match s { K0 => 0; K9 => 9; _ => 1; };
}
```

Expected: **error** — `K9` is an upper name, so it is a key, and the
keyboard has no key `K9` (Rule 8.2). Follows from: Rules 11.16, 8.2.

### TV 11.15 — A grid cell with an operator *(static)*

Setup: a keyboard with one layout of three keys in a row.

```
base main_keys {
  grid { A LCtrl + C; };
}
```

Expected: **error** — `+` is not a cell; `(LCtrl + C)` is. Follows
from: Rule 11.17.

### TV 11.16 — A call with spaces is one cell *(static)*

Setup: a keyboard with one layout of two keys in a row.

```
base main_keys {
  grid { tap_or_hold(tap: A, hold: LCtrl, term: 200ms, decide: by_term)  (LShift + B); };
}
```

Expected: **accepted**, with two cells. Follows from: Rule 11.17.

### TV 11.17 — A misspelled variant *(static)*

```
type Verdict = Tapped | Held | Undecided;
fn f(v: Verdict) -> Int {
  match v { Tapped => 0; Helld => 1; _ => 2; };
}
```

Expected: **error** — `Helld` is not a variant of `Verdict`. Follows
from: Rule 11.16.

### TV 11.18 — Wrong case in a declaration *(static)*

```
type layer = nav | sym;
```

Expected: **error** — a type and its variants have upper names.
Follows from: Rule 11.4.

### TV 11.19 — A reserved word as a label *(static)*

```
behavior pick(tap t: Behavior, keys ks: Set<PhysicalKey>) { become tap t; }
```

Expected: **accepted** — `tap` is reserved but may be a label, and
`keys` is an ordinary name outside a hardware declaration. Follows
from: Rules 11.5, 11.12.

### TV 11.20 — A list outside hardware *(static)*

```
const Pins = [D0, D1];
```

Expected: **error** — a list literal is allowed only as an argument in
a hardware, keyset, board or connector declaration. Follows from:
Rule 11.14.

### TV 11.21 — A record literal in a head expression *(static)*

```
type Tap = { count: Int };
fn f() -> Int { match (Tap { count: 1 }) { Tap { count } => count; }; }
fn g() -> Int { match Tap { count: 1 } { Tap { count } => count; }; }
```

Expected: **error** in `g`; `f` is accepted. Follows from: Rule 11.14.

### TV 11.22 — Test names are identifiers *(static)*

```
scenario tap_quickly {
  at 0 { press K1 }
  at 120 {
    release K1
    expect { kb A; kb }
  }
}
test tap_quickly { assert true; }
```

Expected: **error** — a scenario block and a test block are both named
`tap_quickly` in one module; their names share one namespace. Follows
from: Rule 11.21.

### TV 11.23 — An unknown annotation *(static)*

```
@allow(unreachable)
fn f() -> Int { 0; }
```

Expected: **error** — the annotations are `expect` and `promote`.
Follows from: Rule 11.9.

### TV 11.24 — `@promote` only on `main` *(static)*

```
@promote(all)
fn f() -> Int { 0; }
```

Expected: **error** — promotions are build settings of the program,
and only `main` carries them. Follows from: Rules 11.9, 10.11.

### TV 11.25 — An unclosed block comment *(static)*

```
const Term = 200ms;
/* the rest is commented out
const Short = 150ms;
```

Expected: **error** — the block comment is not closed. Follows from:
Rule 11.3.

### TV 11.26 — A reserved word as a name *(static)*

```
fn f() -> Int { let tap = 1; tap; }
```

Expected: **error** — `tap` is a reserved word; it may be a label, not
a variable. Follows from: Rule 11.5.

### TV 11.27 — One module with many kinds of declaration *(static)*

```
import std.tap_hold.{tap_or_hold, by_term};

type Layer = Nav;
const Term = 200ms;
state layers: Set<Layer> = #{};

keyset Pad {
  keys { K0 K1; };
  indicator NavInd;
  layout { K0 K1; };
}

hardware MacroPad implements Pad {
  board: VirtualBoard;
  keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); };
  indicator NavInd = led(D9, lit: High);
  host: usb();
}

behavior momentary(l: Layer) involves await, writes {
  scoped layers |= #{l};
  match await { release(self) => (); };
}

resident watch { loop { match await { press(other _) => (); }; }; }
bind NavInd = Nav in layers;
mapping swap(c, mods) { if c == Kb(A) { Kb(B); } else { c; }; }

base main_keys {
  grid { momentary(Nav)  tap_or_hold(tap: A, hold: LCtrl, term: Term, decide: by_term); };
}
layer nav_keys { K1 => B; _ => None; }
keymap keys(src) = chain layers { Nav => nav_keys(src); } over main_keys(src);

main = Firmware { hardware: MacroPad, keymap: keys };
```

Expected: **accepted**. Follows from: Rules 11.8–11.20.

### TV 11.28 — A row outside a section *(static)*

```
hardware Pad {
  board VirtualBoard;
}
```

Expected: **error** — `board VirtualBoard` is not a setting (`board:
VirtualBoard;`) and, as a row, stands directly in the declaration. Follows
from: Rule 11.20.

### TV 11.29 — An outcome with two subjects *(static)*

```
behavior b() { match await { press(self, K0) => (); }; }
```

Expected: **error** — `press(…)` takes one subject. Follows from:
Rule 11.17.

## Decisions and Claude's calls

Decided with the owner:

- **Braces (A)**, over indentation and keyword-terminated blocks:
  grids keep their own whitespace, the grammar is context-free, and
  brace matching gives editors and parsers a reliable way to recover
  from errors.
- **EBNF**, over PEG and a tool's grammar file as the normative form:
  EBNF states the language rather than a parsing procedure, and does not
  hide an ambiguity behind an ordering of alternatives; a tree-sitter
  grammar can be derived from it.
- **Semicolons, with no meaning in line breaks**, over Go- or
  Scala-style line rules. The owner asked why not end statements with
  `;` at all, and whether grid rows could end with `;` as well; with
  rows ending in `;`, line breaks mean nothing anywhere, the cases where
  a line rule silently changes a program (a brace or a parenthesis
  starting a line) do not exist, and errors are reported exactly. The
  cost is a `;` at the end of most lines, including after an inner `}`
  (`};`), which the owner accepted over Rust's exemption for items
  ending with `}`.
- **ASCII set operators** `|`, `&`, `-`, over `∪`, `∩`, `∖`.
- **Set literals `#{a, b}`.** Braces alone made `{k}` ambiguous between
  a set and a block whose value is `k` (a problem of brace syntax, not
  of semicolons, as the owner's question brought out). `[a, b]`,
  `Set{a, b}`, `{{a, b}}` (which breaks on `}}` closing two blocks) and
  marking blocks instead were weighed; `#` was chosen over `$`, which
  shells, CI configuration and templates expand. If lists are added, a
  Haskell-style construction from a list (`Set.fromList`) is to be
  considered then.
- **`import` / `export`, `.` in paths, `import P.M.{x}`**, over `use`
  and `pub`, `::` and `from … import`.
- **Case distinguishes values from variables**, over name
  resolution as in Rust (a misspelled variant becomes a variable),
  Swift's `.variant`, and resolution plus `let` for new variables. The
  owner did not find the Swift form hard to read; the reasons were
  fewer kinds of names in a pattern and that tools can tell them apart
  from the text.
- **`if` with blocks, as shorthand for `match`.** Dropping `if`
  altogether was considered and judged too far (every `Bool` test would
  need two branches); defining it as `match` keeps one construct in the
  semantics.
- **`let` and `var`.** Local variables are immutable unless declared
  with `var`. Banning reassignment entirely would need a new loop form
  carrying state, since Jobo has neither recursion nor shadowing, and
  value semantics (Rule 7.5) already removes the aliasing that makes
  mutation hazardous.
- **No compound assignment** (`+=`, `-=`, `|=`, `&=`), decided in the
  review of the first implementation (December 2026). Updating a `var`
  is written out, `total := total + i;`, so that changing a variable
  stays a little more work to write than declaring a new one, which
  nudges a program toward `let`, as `mut` does in Rust. `|=` remains
  only in the scoped add `scoped x |= s` (Rule 8.8), whose meaning is
  its own, not `x := x | s`.
- **`deferring`** stays (`defer` means "run at scope exit" in Go, Swift
  and Zig).
- **`involves` for effect lists**, over `!`, Unison's `->{…}` (no arrow
  for behaviors to attach to), `raise` and `emit` (wrong meanings for
  `reads` or `await`) and `with`, which the owner wanted but which is
  kept free for record updates or handlers. Effect lists are written
  only on exported declarations, so the length matters little.
- **`&&`, `||`, `!`**, once `!` was no longer used for effects; "not
  in" is `!(x in s)`, with no `!in`.
- **Grid cells are separated by whitespace** at the top level, the only
  whitespace-sensitive rule, and operator expressions in a cell need
  parentheses (Rule 8.3 left both to this chapter). Commas between cells
  were compared: they would make whitespace meaningless everywhere and
  let a cell hold any expression, but a row of cells separated by spaces
  reads more cleanly, the exception is confined to rows, and the cost
  to a parser, a formatter or a highlighting grammar is small (one
  restricted production and a check for trivia before `(` and `.`).
- **A closed operator table.** A program cannot define or overload
  operators: the types a program declares (enumerations and records)
  have no arithmetic the domain needs, and a reader can tell what `a + b`
  does from the table and the types alone. The built-in uses of one
  symbol for several types (`+` and `-` on `Int` and `Duration`, `-` on
  sets) stay: operand types are always known, so they cost the type
  checker a table lookup, and separate symbols (OCaml's `+.`) would buy
  nothing in a language without floating-point numbers. If traits are
  added, the table can be read as their built-in implementations, so
  existing programs keep their meaning; a separate mechanism for
  overloading now would have to be withdrawn or kept beside traits.
- **Function bodies are blocks**, compared from the point of view of
  parsers and tools: one shape for every callable, braces delimit every
  body, and a one-line body grows without being rewritten.
- **A formatting guide that is not normative**, with comment attachment
  in the grammar. The guide is kept outside the specification, in
  [`docs/style/formatting.md`](../style/formatting.md), so that a change
  of style is not a revision of the language.
- **No string literals in this revision**: test names are identifiers.
  The owner prefers to add strings for test names later, as a breaking
  change, if they are wanted.

Claude's calls:

- **Reserved and contextual keywords** as listed in Rule 11.5;
  reserved words may be labels, since behavior parameters are labeled
  `tap`, `test` and so on, and `main`'s fields are `hardware` and
  `keymap`. `base` and `layer` are contextual, so that a state variable
  can be named `layer` (ch. 6).
- **The outcomes of a wait are lower-case keywords** (`press(self)`,
  `after(d)`), not variants: there is no event type, and their forms
  match ch. 3's notation and the scenario lines of tests.
- **List literals `[…]` only for pins** in hardware declarations, where
  the order of rows and columns matters; this is not a list type.
- **Hardware, keyset, board and connector declarations share one
  grammar** of settings, wirings, named parts, sections and rows; the
  spellings of ch. 4's parts are fixed in Rule 11.20's table. A
  round-robin key is `RR(drive: P0, read: P1)`, the host half
  `host_half: LeftHalf`, debounce `debounce(press: …, release: …)`.
- **Constants have upper names**, so a constant in a pattern is never
  read as a variable; host keys stay built-in constants.
- **Built-in type names are upper names** (`Bool`), and `true`, `false`
  stay lower-case reserved words.
- **`Firmware` is the record type of `main`**, and warning promotions
  are annotations of `main` (`@promote(…)`), so that warning names
  appear only in annotations; the reason of an expect annotation is a
  comment. Ch. 10's "one board per half left open" is written for now as
  one `board` field for every open half.
- **Host key names** (Rule 7.3) are given in the appendix below,
  including `KeyboardMute`, `KeyboardVolumeUp`, `KeyboardVolumeDown` and
  `KeyboardStop` for the keyboard-page usages whose names a consumer
  control already has.
- **Host-layout constant names** (Rule 9.3) follow the host keys that
  type the characters (`us.Comma`, `us.Plus`, `jis.Yen`); since several
  coincide with host keys, Rule 7.17 exempted the two modules from its
  ban on reusing built-in names and required them to be used qualified
  (revised in the consistency review: they now shadow the built-in
  constants, as any module may, Rule 7.17).
  Unicode character names (`us.FullStop`, `us.Solidus`) were the
  alternative: precise, but unfamiliar to keyboard users, and two of
  them (`Comma`, `Semicolon`) would clash anyway.
- **A behavior without parameters is written with parentheses**
  (`noop()`), like every other behavior value (Rule 9.2 left this to
  this chapter).
- **Renamings forced by case and by host-key names:** the standard
  library's `Hand` is `LeftHand | RightHand`, examples name halves
  `LeftHalf` and `RightHalf`, `Output`'s variants are `Kb` and
  `Consumer`, `InputSource`'s `Key`, `Option`'s `Some` and `None`.
- **Earlier chapters revised** to the final syntax (list below), with
  the "illustrative" labels removed. Where an earlier example used a
  construct no rule defines (tuples in ch. 3, `await { … }` without
  `match`, a bare grid as a function body), it is rewritten with the
  constructs the rules define.

Revisions to earlier chapters:

- **All chapters:** every example and test vector rewritten in the final
  syntax; "illustrative" labels and the status notes about ch. 11
  removed; `Bspc` and `Esc`, which are not host keys, written
  `Backspace` and `Escape`; layers, verdicts, observations, hands,
  halves and other variants renamed with upper-case names; constants
  renamed with upper-case names; every keymap declaration named.
- **Ch. 3:** the examples of Rules 3.8 and 3.10, and TVs 3.22–3.30,
  rewritten without tuples, with `match await`, and with duration
  fragments as constants.
- **Ch. 4:** a round-robin key is `RR(drive: P0, read: P1)` (TV 4.10);
  halves are named `LeftHalf` and `RightHalf`; `host_half: detected()`
  (TV 4.14); debounce is a setting; the open questions on the syntax of
  matrix grids and duplex keys are settled.
- **Ch. 5:** `combo2` takes a `PhysicalKey` and matches its press with
  a guard; `await { … }` written `match await { … }`; `noop()`.
- **Ch. 6:** Rule 6.3's notation uses `involves`; Rule 6.11's boot key
  is `boot_keys: #{K0};`; test names are identifiers.
- **Ch. 7:** Rule 7.1 spells `Bool`; Rule 7.5 distinguishes `let` and
  `var` (assigning a `let` variable is an error, added to TV 7.26); Rule
  7.11 writes sets `#{…}` and their operations; Rule 7.17 exempts the
  host-layout modules; Rule 7.25 drops the written reason and names
  `@promote`; Rule 7.20 gains the syntax-error and assignment rows; TV
  7.54 uses a shared state variable as the outer name, since a constant
  now has an upper name.
- **Ch. 8:** Rule 8.1's forms and consequences use named keymaps; Rule
  8.3 points to Rule 11.17 for cells; Rule 8.8 writes a scoped add
  `scoped x |= s`; the open question on `when` notes that it can be a
  contextual keyword.
- **Ch. 9:** `Hand` is `LeftHand | RightHand`; `noop()` (Rule 9.2);
  Rule 9.3 points to the appendix for names; `one_shot_layer` waits for
  the release of the key it saw with a guard.
- **Ch. 10:** Rule 10.11 names the record type `Firmware`, writes
  promotions as annotations, and its convention no longer covers
  unnamed declarations (every example now names its declarations).
- **README:** the "syntax is illustrative" checklist item is removed.
- **Implementation order** (`docs/implementation/order.md`): the step-1
  program is written in the final syntax.

*In the consistency review of the whole specification:*

- Decided with the owner: hardware declarations have upper names, like
  the keysets they are (Rule 11.4); layout names are a namespace of
  their own (Rule 11.4); a keymap of the first form, a base block and a
  layer block may write their parameter with its type (Rule 11.18);
  whatever can be named qualified can be written qualified, including
  the place of an assignment or `scoped`, the indicator of `bind`, and
  the names in a test line (Rules 11.13, 11.19, 11.21); arguments
  without a label come first and fill parameters in order, and named
  ones follow in any order (Rule 11.12); host-half detection and
  handedness name unqualified pins, and handedness is spelled
  `handedness: pin(…)` (Rule 11.20).
- *Claude's calls:* the operator table allows on durations only what
  Rule 7.9 defines (no negation, no division); `Int.MIN` is explained
  with 32-bit values (Rule 7.8); the trailing comma that Rule 11.7
  allows is in the grammar of expected outputs and mapping parameters;
  any key form may override its debounce (Rule 4.11); only tapping a
  behavior, not tapping an output item, is reserved to behaviors (Rule
  11.9); TV 11.1 excludes `mermaid` blocks and only the vectors whose
  verdict is a syntax error; the Test vectors section states its
  defaults; TV 11.27's mapping changes something, so it draws no
  warning; Rule 11.17's example passes a decision function.

*With plan 3c of the implementation:*

- Decided with the owner: a board's on-board parts are a section of
  wirings, `parts { Led = P21; };`, like its printed names; each part
  has a name, so the warning of Rule 4.3 names the part. A new part
  kind (`led Led = P21;`) and a list of pins (`onboard: [P21];`) were
  considered: the first changes the grammar and covers LEDs only, the
  second cannot name the part. Rule 11.20's table shows the parts of
  boards and connectors, which it had left to the examples.
- Decided with the owner (#42): the host connection's options are
  `usb(remote_wakeup: true, capacity: 6)`. `remote_wakeup` is USB's own
  name for the feature. HID has no term for the report capacity (the
  boot protocol's six keys are a property of its report format, and
  "rollover" names keys only), so the name is the specification's own,
  which also covers consumer controls. A capacity of 0 is an error.

*Revised for timelines in KDL (#77):*

- Decided with the owner (2026-12-19): a scenario is a `scenario` block
  of its own, and its input and expected output are a timeline in a
  subset of KDL version 2, with times in bare milliseconds (`at 200`),
  replacing the scenario lines of test blocks (`200ms release K0 expect
  kb{A}, kb{};`). One syntax then serves the specification's vectors,
  scenarios, the conformance cases and `jobo run`, and any KDL tool can
  read it. TOML, YAML, SOML and the Caddyfile were compared on #77; KDL
  reads best for ordered rows, has a stable specification, and shares
  `{ }`, `;`, `//`, names and numbers with Jobo, so a timeline is read
  with this chapter's tokens. `200ms` would not be KDL, so times are
  bare.
- *Claude's calls:* `scenario` is a reserved word, as `test` is, and
  `at` a contextual keyword. A timeline accepts nothing a KDL parser
  rejects or reads differently: its nodes end at line breaks as KDL's
  do, which is why Rule 11.7's semicolons do not apply to it, and no
  trivia stands inside a time or a value path, which KDL would read as
  two values. An `at` node ends with `;`, a line break or `}` like any
  node, so two `at` nodes on one line need `;` between them, as KDL
  requires.

## Open questions left

- **String literals** for test names, and for reasons of expect
  annotations, if wanted later (a breaking change).
- **Lists**, and whether `[…]` and a construction such as
  `Set.fromList` then replace pin lists and `#{…}` (ch. 7).
- **Different boards for two halves left open** by a connector: `main`
  has one `board` field for now.
- **Record update syntax** (with `with` reserved), for the Firmware
  record and import side effects of ch. 10.
- **Numeric literals beyond decimal** (hexadecimal), if hardware
  declarations need them.
- **User-defined operators**, to be reconsidered together with traits
  (ch. 7): the closed table of Rule 11.14 would become the built-in
  implementations, with no change to existing programs.

## Appendix: host key names

`HostKey`'s values (Rule 7.3) are named after their usage names in the
HID Usage Tables 1.7, Keyboard/Keypad page, in UpperCamelCase: the
prefix "Keyboard" is dropped, "Keypad" is kept, the digits of the main
row are `N0`–`N9`, and a usage with a symbol in its name is named after
its unshifted symbol. The keyboard-page usages Mute, Volume Up, Volume
Down and Stop keep the prefix, since consumer controls of those names
exist (Rule 7.3).

| usage | name | | usage | name |
|---:|---|-|---:|---|
| 0x04–0x1D | `A`–`Z` | | 0x63 | `KeypadPeriod` |
| 0x1E–0x26 | `N1`–`N9` | | 0x64 | `NonUsBackslash` |
| 0x27 | `N0` | | 0x65 | `Application` |
| 0x28 | `Enter` | | 0x66 | `Power` |
| 0x29 | `Escape` | | 0x67 | `KeypadEqual` |
| 0x2A | `Backspace` | | 0x68–0x73 | `F13`–`F24` |
| 0x2B | `Tab` | | 0x74 | `Execute` |
| 0x2C | `Space` | | 0x75 | `Help` |
| 0x2D | `Minus` | | 0x76 | `Menu` |
| 0x2E | `Equal` | | 0x77 | `Select` |
| 0x2F | `LeftBracket` | | 0x78 | `KeyboardStop` |
| 0x30 | `RightBracket` | | 0x79 | `Again` |
| 0x31 | `Backslash` | | 0x7A | `Undo` |
| 0x32 | `NonUsHash` | | 0x7B | `Cut` |
| 0x33 | `Semicolon` | | 0x7C | `Copy` |
| 0x34 | `Quote` | | 0x7D | `Paste` |
| 0x35 | `Grave` | | 0x7E | `Find` |
| 0x36 | `Comma` | | 0x7F | `KeyboardMute` |
| 0x37 | `Period` | | 0x80 | `KeyboardVolumeUp` |
| 0x38 | `Slash` | | 0x81 | `KeyboardVolumeDown` |
| 0x39 | `CapsLock` | | 0x82 | `LockingCapsLock` |
| 0x3A–0x45 | `F1`–`F12` | | 0x83 | `LockingNumLock` |
| 0x46 | `PrintScreen` | | 0x84 | `LockingScrollLock` |
| 0x47 | `ScrollLock` | | 0x85 | `KeypadComma` |
| 0x48 | `Pause` | | 0x86 | `KeypadEqualSign` |
| 0x49 | `Insert` | | 0x87–0x8F | `International1`–`International9` |
| 0x4A | `Home` | | 0x90–0x98 | `Lang1`–`Lang9` |
| 0x4B | `PageUp` | | 0x99 | `AlternateErase` |
| 0x4C | `Delete` | | 0x9A | `SysReq` |
| 0x4D | `End` | | 0x9B | `Cancel` |
| 0x4E | `PageDown` | | 0x9C | `Clear` |
| 0x4F | `Right` | | 0x9D | `Prior` |
| 0x50 | `Left` | | 0x9E | `Return` |
| 0x51 | `Down` | | 0x9F | `Separator` |
| 0x52 | `Up` | | 0xA0 | `Out` |
| 0x53 | `NumLock` | | 0xA1 | `Oper` |
| 0x54 | `KeypadSlash` | | 0xA2 | `ClearAgain` |
| 0x55 | `KeypadAsterisk` | | 0xA3 | `CrSel` |
| 0x56 | `KeypadMinus` | | 0xA4 | `ExSel` |
| 0x57 | `KeypadPlus` | | 0xB0 | `Keypad00` |
| 0x58 | `KeypadEnter` | | 0xB1 | `Keypad000` |
| 0x59–0x61 | `Keypad1`–`Keypad9` | | 0xB2 | `ThousandsSeparator` |
| 0x62 | `Keypad0` | | 0xB3 | `DecimalSeparator` |

| usage | name | | usage | name |
|---:|---|-|---:|---|
| 0xB4 | `CurrencyUnit` | | 0xCB | `KeypadColon` |
| 0xB5 | `CurrencySubunit` | | 0xCC | `KeypadHash` |
| 0xB6 | `KeypadLeftParen` | | 0xCD | `KeypadSpace` |
| 0xB7 | `KeypadRightParen` | | 0xCE | `KeypadAt` |
| 0xB8 | `KeypadLeftBrace` | | 0xCF | `KeypadExclamation` |
| 0xB9 | `KeypadRightBrace` | | 0xD0 | `KeypadMemoryStore` |
| 0xBA | `KeypadTab` | | 0xD1 | `KeypadMemoryRecall` |
| 0xBB | `KeypadBackspace` | | 0xD2 | `KeypadMemoryClear` |
| 0xBC–0xC1 | `KeypadA`–`KeypadF` | | 0xD3 | `KeypadMemoryAdd` |
| 0xC2 | `KeypadXor` | | 0xD4 | `KeypadMemorySubtract` |
| 0xC3 | `KeypadCaret` | | 0xD5 | `KeypadMemoryMultiply` |
| 0xC4 | `KeypadPercent` | | 0xD6 | `KeypadMemoryDivide` |
| 0xC5 | `KeypadLess` | | 0xD7 | `KeypadPlusMinus` |
| 0xC6 | `KeypadGreater` | | 0xD8 | `KeypadClear` |
| 0xC7 | `KeypadAmpersand` | | 0xD9 | `KeypadClearEntry` |
| 0xC8 | `KeypadDoubleAmpersand` | | 0xDA | `KeypadBinary` |
| 0xC9 | `KeypadBar` | | 0xDB | `KeypadOctal` |
| 0xCA | `KeypadDoubleBar` | | 0xDC | `KeypadDecimal` |
| | | | 0xDD | `KeypadHexadecimal` |

The modifiers are `LCtrl`, `LShift`, `LAlt`, `LGui`, `RCtrl`, `RShift`,
`RAlt`, `RGui` (Rule 7.3). The consumer controls are named in Rule
7.3's table.

## Appendix: host-layout constant names

The modules `std.us` and `std.jis` (Rule 9.3) name their constants
after the characters they type, in the style of the host keys: where a
host key types the character on a US host without Shift, the constant
has that key's name. Both modules use the same names; `jis` also has
`Yen`. Several names are also host keys, so the modules are used
qualified (Rule 7.17).

| char | name | | char | name | | char | name |
|:---:|---|-|:---:|---|-|:---:|---|
| `!` | `Exclamation` | | `.` | `Period` | | `]` | `RightBracket` |
| `"` | `DoubleQuote` | | `/` | `Slash` | | `^` | `Caret` |
| `#` | `Hash` | | `:` | `Colon` | | `_` | `Underscore` |
| `$` | `Dollar` | | `;` | `Semicolon` | | `` ` `` | `Grave` |
| `%` | `Percent` | | `<` | `Less` | | `{` | `LeftBrace` |
| `&` | `Ampersand` | | `=` | `Equal` | | `\|` | `Bar` |
| `'` | `Quote` | | `>` | `Greater` | | `}` | `RightBrace` |
| `(` | `LeftParen` | | `?` | `Question` | | `~` | `Tilde` |
| `)` | `RightParen` | | `@` | `At` | | `¥` | `Yen` (`jis` only) |
| `*` | `Asterisk` | | `[` | `LeftBracket` | | | |
| `+` | `Plus` | | `\` | `Backslash` | | | |
| `,` | `Comma` | | `-` | `Minus` | | | |
