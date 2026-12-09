//! Every diagnostic message, as `code: message`, pinned so that a change
//! to how diagnostics are built cannot change their text.
//!
//! To add a case, add it with `&[]` and run with `JOBO_DUMP_MESSAGES=1`
//! and `--nocapture`: the test prints every row with its actual lines.
//! Read each line before pasting it in.
// Tests may format; the rule (clippy.toml) is for the library.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_syntax::{parse_bytes, parse_expr, parse_fragment, parse_module};

#[derive(Clone, Copy, Debug)]
enum Entry {
    Module,
    Expr,
    Fragment,
    Bytes,
}
use Entry::*;

fn rendered(entry: Entry, src: &str) -> Vec<String> {
    let mut text = src.to_owned();
    let diagnostics = match entry {
        Module => parse_module(src).diagnostics,
        Expr => parse_expr(src).diagnostics,
        Fragment => parse_fragment(src).err().unwrap_or_default(),
        Bytes => {
            let mut bytes = src.as_bytes().to_vec();
            bytes.push(0xff);
            text = String::from_utf8_lossy(&bytes).into_owned();
            parse_bytes(&bytes).diagnostics
        }
    };
    diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code().as_str(), d.render(&text)))
        .collect()
}

const CASES: &[(Entry, &str, &[&str])] = &[
    (
        Module,
        "const A = $;",
        &[
            "unexpected_char: unexpected character '$'",
            "unexpected_token: expected an expression, found `;`",
        ],
    ),
    (
        Module,
        "const A = \";",
        &[
            "unexpected_char: unexpected character '\"'",
            "unexpected_token: expected an expression, found `;`",
        ],
    ),
    (
        Module,
        "const A = ';",
        &[
            "unexpected_char: unexpected character '\\''",
            "unexpected_token: expected an expression, found `;`",
        ],
    ),
    (
        Module,
        "const A = \\;",
        &[
            "unexpected_char: unexpected character '\\\\'",
            "unexpected_token: expected an expression, found `;`",
        ],
    ),
    (
        Module,
        "const A = 1; /* never closed",
        &["unclosed_comment: this block comment is not closed by the end of the file"],
    ),
    (
        Module,
        "const A = é\u{301};",
        &[
            "non_ascii: \"é\\u{301}\" is outside the ASCII range; only comments may contain it",
            "unexpected_token: expected an expression, found `;`",
        ],
    ),
    (
        Module,
        "const A = a\u{200b};",
        &["non_ascii: \"\\u{200b}\" is outside the ASCII range; only comments may contain it"],
    ),
    (
        Module,
        "\u{feff}const A = 1;",
        &[
            "non_ascii: a byte order mark is not allowed; code is ASCII (save the file as UTF-8 without BOM)",
        ],
    ),
    (
        Module,
        "const A = 200m;",
        &["bad_literal: `200m` is not a literal; a duration ends with `us`, `ms` or `s`"],
    ),
    (
        Module,
        "const A = 2147483648;",
        &["literal_too_large: `2147483648` exceeds `Int.MAX`"],
    ),
    (
        Module,
        "const A = 99999999999999s;",
        &["literal_too_large: `99999999999999s` exceeds `Duration.MAX`"],
    ),
    (
        Bytes,
        "const A = 1;",
        &["invalid_utf8: the file is not UTF-8 text"],
    ),
    (
        Module,
        "keymap k() = x;",
        &["unexpected_token: a keymap of the form `keymap k(…) = …;` has a parameter"],
    ),
    (
        Module,
        "base b(x) { _ => None; }",
        &[
            "unexpected_token: the parameter of a keymap, base or layer block is written `(name: Type)`",
        ],
    ),
    (
        Module,
        "bind a.b() = x;",
        &["unexpected_token: `bind` names an indicator: `bind CapsInd = …;`"],
    ),
    (
        Module,
        "keymap k(s) = chain layers { Nav => n(s); } x;",
        &["unexpected_token: expected `over` after a layer chain, found `x`"],
    ),
    (
        Module,
        "fn f() { x += 1; }",
        &["unexpected_token: there is no compound assignment (Rule 11.13): write `x := x + e`"],
    ),
    (
        Module,
        "fn f() { x -= 1; }",
        &["unexpected_token: there is no compound assignment (Rule 11.13): write `x := x - e`"],
    ),
    (
        Module,
        "fn f() { x &= 1; }",
        &["unexpected_token: there is no compound assignment (Rule 11.13): write `x := x & e`"],
    ),
    (
        Module,
        "const A = a < b < c;",
        &["chained_comparison: comparisons do not chain: write `a < b && b < c`"],
    ),
    (
        Module,
        "fn f() { match Tap { count: 1 } { _ => (); }; }",
        &[
            "record_in_head: a record literal here would be read as the start of the body; write it in parentheses: `(Tap { count: 1 })`",
        ],
    ),
    (
        Module,
        "hardware H implements P { keys: [K0] + 1; }",
        &[
            "list_outside_hardware: a list literal is the whole argument or setting value, not an operand",
        ],
    ),
    (
        Module,
        "const A = a.;",
        &["unexpected_token: expected a name after `.`, found `;`"],
    ),
    (
        Module,
        "const A = [1];",
        &[
            "list_outside_hardware: a list literal is allowed only as an argument or a setting value in a hardware, keyset, board or connector declaration",
        ],
    ),
    (
        Module,
        "const A = ;",
        &["unexpected_token: expected an expression, found `;`"],
    ),
    (
        Module,
        "fn f() { for i 0..2 { (); }; }",
        &["unexpected_token: expected `in`, found an integer literal"],
    ),
    (
        Module,
        "fn f() { scoped x = 1; }",
        &["unexpected_token: expected `:=` or `|=` after a scoped place, found `=`"],
    ),
    (
        Module,
        "fn f() { x |= #{a}; }",
        &[
            "unexpected_token: `|=` is only the scoped add `scoped x |= s` (Rule 8.8); to change a variable, write `x := x | s`",
        ],
    ),
    (
        Module,
        "fn f() { 1 := 2; }",
        &["not_a_place: only a variable, or a field of one, can be assigned"],
    ),
    (
        Module,
        ";",
        &["extra_semicolon: unexpected `;`: no item ends here"],
    ),
    (
        Module,
        "const A = 1; import std.mcu;",
        &["import_after_declaration: imports come before every declaration of the module"],
    ),
    (
        Module,
        "const A = 1",
        &["missing_semicolon: expected `;`, found the end of the file"],
    ),
    (
        Module,
        "123",
        &["unexpected_token: expected a declaration, found an integer literal"],
    ),
    (
        Module,
        "behavior b() involves await, { (); }",
        &["unexpected_token: expected an effect after `,`, found `{`"],
    ),
    (
        Module,
        "behavior b() involves { (); }",
        &["empty_effects: `involves` needs at least one effect; a declaration without it is pure"],
    ),
    (
        Module,
        "@foo const A = 1;",
        &[
            "unknown_annotation: unknown annotation `@foo`: the annotations are `@expect` and `@promote`",
            "unexpected_token: expected `(`, found `const`",
        ],
    ),
    (
        Module,
        "@promote const A = 1;",
        &[
            "promote_not_on_main: `@promote` is allowed only on `main`: promotions are build settings of the program",
            "unexpected_token: expected `(`, found `const`",
        ],
    ),
    (
        Module,
        "const F: (Int, Int) Bool = f;",
        &[
            "unexpected_token: expected `->` after the parameter types of a function type, found `Bool`",
            "unexpected_token: expected `=`, found `Bool`",
            "missing_semicolon: expected `;`, found `=`",
        ],
    ),
    (
        Module,
        "const A: a.b = 1;",
        &["wrong_case: `b`: a type has an upper name"],
    ),
    (
        Module,
        "type A = { x Int };",
        &["unexpected_token: expected `:`, found `Int`"],
    ),
    (
        Expr,
        "1 2",
        &["unexpected_token: expected the end of the expression, found an integer literal"],
    ),
    (
        Fragment,
        "match x { 1 => () } +",
        &[
            "unexpected_token: expected a declaration, found `match`",
            "unexpected_token: expected a declaration, found `+`",
        ],
    ),
    (
        Module,
        "fn match() { (); }",
        &["reserved_word: `match` is a reserved word; it cannot be a function"],
    ),
    (
        Module,
        "fn () { (); }",
        &["unexpected_token: expected a function, found `(`"],
    ),
    (
        Module,
        "const A = R { 1 };",
        &[
            "missing_semicolon: expected `;`, found an integer literal",
            "unexpected_token: expected a label, found an integer literal",
            "unexpected_token: expected `}`, found an integer literal",
            "extra_semicolon: unexpected `;`: no item ends here",
        ],
    ),
    (
        Expr,
        "((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((1",
        &["nesting_too_deep: nesting deeper than 256 levels"],
    ),
    (
        Module,
        "fn f() {",
        &["unclosed_delimiter: expected `}` before the end of the file"],
    ),
    (
        Module,
        "fn f() { ;; (); }",
        &[
            "extra_semicolon: unexpected `;`: no item ends here",
            "extra_semicolon: unexpected `;`: no item ends here",
        ],
    ),
    (
        Module,
        "type A = { x: Int } { }",
        &[
            "missing_semicolon: expected `;`, found `{`",
            "unexpected_token: expected a declaration, found `{`",
        ],
    ),
    (
        Module,
        "keyset P { K0 K1; }",
        &[
            "row_outside_section: `K0 K1` is not a setting (`name: value;`), a wiring (`name = value;`) or a section, and a row stands only inside a section",
        ],
    ),
    (
        Module,
        "fn f() { match x { if => (); }; }",
        &["reserved_word: `if` is a reserved word; it cannot be a pattern"],
    ),
    (
        Module,
        "fn f() { match x { + => (); }; }",
        &[
            "unexpected_token: expected a pattern, found `+`",
            "unexpected_token: expected `=>`, found `+`",
            "unexpected_token: expected an expression, found `+`",
            "unexpected_token: expected an expression, found `=>`",
        ],
    ),
    (
        Module,
        "fn f() { match x { a.b => (); }; }",
        &["wrong_case: a value path in a pattern names an upper-case value"],
    ),
    (
        Module,
        "fn f() { match x { _ => let y = 1; }; }",
        &["let_in_branch: a branch cannot declare a variable; write the branch as a block"],
    ),
    (
        Module,
        "fn f() { match await { led(CapsInd, x) => (); }; }",
        &[
            "unexpected_token: expected `on`, `off` or `_`, found `x`",
            "unexpected_token: expected `)`, found `x`",
            "unexpected_token: expected `=>`, found `x`",
            "unexpected_token: expected an outcome (`press`, `release`, `after`, `full`, `began`, `ended`, `led`, `suspend`, `resume`), found `)`",
        ],
    ),
    (
        Module,
        "fn f() { match await { foo(self) => (); }; }",
        &[
            "unexpected_token: expected an outcome (`press`, `release`, `after`, `full`, `began`, `ended`, `led`, `suspend`, `resume`), found `foo`",
        ],
    ),
    (
        Module,
        "fn f() { match await { press(a, b) => (); }; }",
        &["outcome_subject: this outcome takes one subject"],
    ),
    (
        Module,
        "fn f() { match await { after(10ms, 1) => (); }; }",
        &["outcome_subject: this outcome takes one duration"],
    ),
    (
        Module,
        "base b { grid { }; }",
        &["unexpected_token: a grid has at least one row"],
    ),
    (
        Module,
        "base b { grid {  a + b   x; }; }",
        &[
            "grid_cell: `+ b   x` is not a grid cell: a cell is a gap, a name, a literal, a set or a parenthesized expression, with calls and fields; an expression with an operator is parenthesized (row: `a + b   x`)",
        ],
    ),
    (
        Module,
        "test t { deferral_capacity x; }",
        &["unexpected_token: expected an integer literal, found `x`"],
    ),
    (
        Module,
        "test t { foo; }",
        &[
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `foo`",
        ],
    ),
    (
        Module,
        "test t { 10ms foo; }",
        &[
            "unexpected_token: expected an input (`press`, `release`, `step`, `led`, `suspend`, `resume`) or `expect`, found `foo`",
        ],
    ),
    (
        Module,
        "test t { 10ms press K expect foo; }",
        &[
            "unexpected_token: expected an output (`kb{…}`, `cc{…}`, `ind(…)`, `bootloader`, `reset`), found `foo`",
        ],
    ),
    (
        Module,
        "test t { 10ms step(E, x); }",
        &[
            "unexpected_token: expected `cw` or `ccw`, found `x`",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "test t { 10ms led(L, x); }",
        &[
            "unexpected_token: expected `on` or `off`, found `x`",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "test t { 10ms press 1; }",
        &["unexpected_token: expected a key, found an integer literal"],
    ),
    (
        Module,
        "test t { 10ms release 1; }",
        &["unexpected_token: expected a key, found an integer literal"],
    ),
    (
        Module,
        "test t { 10ms step(1, cw); }",
        &[
            "unexpected_token: expected an encoder, found an integer literal",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "test t { 10ms led(1, on); }",
        &[
            "unexpected_token: expected a host LED, found an integer literal",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "test t { 10ms expect ind(1, on); }",
        &[
            "unexpected_token: expected an indicator, found an integer literal",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "test t { 10ms expect bootloader(1); }",
        &[
            "unexpected_token: expected a half, found an integer literal",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "test t { keymap 1; }",
        &["unexpected_token: expected a keymap, found an integer literal"],
    ),
    (
        Module,
        "test t { (); } test t { (); }",
        &[
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `(`",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
            "duplicate_test: a test block named `t` is already in this module",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `(`",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "behavior B() { (); }",
        &["wrong_case: `B`: a behavior has a lower name"],
    ),
    (
        Module,
        "const a = 1;",
        &["wrong_case: `a`: a constant has an upper name"],
    ),
    (
        Module,
        "fn F() { (); }",
        &["wrong_case: `F`: a function has a lower name"],
    ),
    (
        Module,
        "keymap K(s) = x;",
        &["wrong_case: `K`: a keymap has a lower name"],
    ),
    (
        Module,
        "layer L { _ => None; }",
        &["unexpected_token: expected a declaration, found `layer`"],
    ),
    (
        Module,
        "fn f() { for I in 0..2 { (); }; }",
        &["wrong_case: `I`: a loop variable has a lower name"],
    ),
    (
        Module,
        "mapping M(c, m) { c; }",
        &["wrong_case: `M`: a mapping has a lower name"],
    ),
    (
        Module,
        "import std.Mcu;",
        &["wrong_case: `Mcu`: a module has a lower name"],
    ),
    (
        Module,
        "fn f(X: Int) { (); }",
        &["wrong_case: `X`: a parameter has a lower name"],
    ),
    (
        Module,
        "resident R { (); }",
        &["wrong_case: `R`: a resident has a lower name"],
    ),
    (
        Module,
        "state S: Int = 1;",
        &["wrong_case: `S`: a shared state variable has a lower name"],
    ),
    (
        Module,
        "test T { (); }",
        &[
            "wrong_case: `T`: a test block has a lower name",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `(`",
            "unexpected_token: expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found `)`",
        ],
    ),
    (
        Module,
        "type a = B;",
        &["wrong_case: `a`: a type has an upper name"],
    ),
    (
        Module,
        "fn f() { let X = 1; }",
        &["wrong_case: `X`: a variable has a lower name"],
    ),
    (
        Module,
        "type A = b;",
        &["wrong_case: `b`: a variant has an upper name"],
    ),
    (
        Module,
        "@expect(W) const A = 1;",
        &["wrong_case: `W`: a warning has a lower name"],
    ),
    (
        Module,
        "import std.{};",
        &["unexpected_token: expected a name, found `}`"],
    ),
    (
        Module,
        "@expect() const A = 1;",
        &["unexpected_token: expected a warning, found `)`"],
    ),
    (
        Module,
        "type A = B<>;",
        &["missing_semicolon: expected `;`, found `<`"],
    ),
    (
        Module,
        "fn f() { match x { A() => (); }; }",
        &["unexpected_token: expected a pattern, found `)`"],
    ),
    (
        Module,
        "fn f() { match await { began(x, y) => (); }; }",
        &["outcome_subject: this outcome takes one pattern"],
    ),
    (
        Module,
        "keymap k(s) = chain layers { nav => n(s); } over m(s);",
        &["wrong_case: `nav`: a layer has an upper name"],
    ),
    (
        Module,
        "type A = B();",
        &["unexpected_token: expected a type, found `)`"],
    ),
    (
        Module,
        "const X: B<> = 1;",
        &["unexpected_token: expected a type, found `>`"],
    ),
    (
        Module,
        "const A: 1 = 1;",
        &[
            "unexpected_token: expected a type, found an integer literal",
            "unexpected_token: expected `=`, found an integer literal",
            "missing_semicolon: expected `;`, found `=`",
        ],
    ),
    (
        Module,
        "import std.{1};",
        &[
            "unexpected_token: expected a name, found an integer literal",
            "unexpected_token: expected `}`, found an integer literal",
            "missing_semicolon: expected `;`, found an integer literal",
            "unexpected_token: expected a declaration, found an integer literal",
            "extra_semicolon: unexpected `;`: no item ends here",
        ],
    ),
    (
        Module,
        "fn f() { x y; }",
        &["missing_semicolon: expected `;` after this item, found `y`"],
    ),
    (
        Module,
        "layer l { K1 => B K2 => C; }",
        &["missing_semicolon: expected `;` after this item, found `K2`"],
    ),
    (
        Module,
        "const A = @Expect(w) x;",
        &[
            "wrong_case: `Expect`: an annotation has a lower name",
            "unknown_annotation: unknown annotation `@Expect`: the annotations are `@expect` and `@promote`",
            "unexpected_token: expected `(`, found `x`",
            "unexpected_token: expected `)`, found `;`",
        ],
    ),
    (
        Module,
        "const A = @match(w) x;",
        &[
            "reserved_word: `match` is a reserved word; it cannot be an annotation",
            "unknown_annotation: unknown annotation `@match`: the annotations are `@expect` and `@promote`",
            "unexpected_token: expected `(`, found `x`",
            "unexpected_token: expected `)`, found `;`",
        ],
    ),
    (
        Module,
        "fn f() { match x { A.1 => (); }; }",
        &[
            "unexpected_token: expected `=>`, found `.`",
            "unexpected_token: expected an expression, found `.`",
            "unexpected_token: expected a name after `.`, found an integer literal",
        ],
    ),
    (
        Module,
        "hardware h implements P { host: usb(); }",
        &["wrong_case: `h`: a hardware declaration has an upper name"],
    ),
    (
        Module,
        "keyset p { indicator I; }",
        &["wrong_case: `p`: a keyset has an upper name"],
    ),
    (
        Module,
        "board b { mcu: M; }",
        &["wrong_case: `b`: a board has an upper name"],
    ),
    (
        Module,
        "connector c { }",
        &["wrong_case: `c`: a connector has an upper name"],
    ),
];

#[test]
fn every_message() {
    let dump = std::env::var_os("JOBO_DUMP_MESSAGES").is_some();
    let mut failures = Vec::new();
    for &(entry, src, expected) in CASES {
        let actual = rendered(entry, src);
        if dump {
            println!("    ({entry:?}, {src:?}, &{actual:?}),");
        } else if actual != expected {
            failures.push(format!(
                "{entry:?} {src:?}\n  expected {expected:?}\n  actual   {actual:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn render_with_a_foreign_source_does_not_panic() {
    let src = "base b { grid {  a + b   x; }; }\nconst a = 1;\nconst A = é;";
    let diagnostics = parse_module(src).diagnostics;
    assert!(diagnostics.len() >= 3);
    for d in &diagnostics {
        d.render("");
        d.render("x");
    }
}
