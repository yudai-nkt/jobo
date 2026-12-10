// Tests may format; the rule (clippy.toml) is for the library.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]
mod common;
use common::*;
use jobo_syntax::ast::{DeclKind, TopItem};
use jobo_syntax::{Code, parse_bytes, parse_module};

fn decl_type(src: &str) -> String {
    let p = parse_module(src);
    assert!(p.diagnostics.is_empty(), "{:#?}", p.diagnostics);
    match &p.tree.items[0] {
        TopItem::Decl(d) => match &d.kind {
            DeclKind::Const { ty: Some(t), .. } => sexpr_type(t),
            k => panic!("{k:?}"),
        },
        i => panic!("{i:?}"),
    }
}

#[test]
fn tv_11_8_leading_bar() {
    accepts(
        "type Observation =\n  | OtherPressed(InputSource)\n  | OtherReleased(InputSource)\n  | TermEnded\n  | SelfReleased;",
    );
}

#[test]
fn record_type_and_generic() {
    accepts("type Tap = { count: Int, last: Option<HostKey>, };");
    accepts("type Empty = {};");
}

#[test]
fn fn_type() {
    assert_eq!(
        decl_type("const F: (HostKey) -> Bool = f;"),
        "(fn (HostKey) Bool)"
    );
    assert_eq!(decl_type("const U: () = ();"), "()");
    assert_eq!(decl_type("const S: Set<Layer> = #{};"), "(Set Layer)");
    assert_eq!(
        decl_type("const K: Ortho.PhysicalKey = L0;"),
        "Ortho.PhysicalKey"
    );
    assert_eq!(decl_type("const G: () -> Int = g;"), "(fn () Int)");
}

#[test]
fn tv_11_9_body_is_block() {
    assert_eq!(
        first_error("fn double(x: Int) -> Int = x * 2;").0,
        Code::UnexpectedToken
    );
}

#[test]
fn tv_11_18_wrong_case() {
    assert_eq!(codes("type layer = nav | sym;")[0], Code::WrongCase);
    assert_eq!(codes("const term = 200ms;"), [Code::WrongCase]);
    assert_eq!(codes("fn F() { (); }"), [Code::WrongCase]);
}

#[test]
fn tv_11_19_reserved_label() {
    accepts("behavior pick(tap t: Behavior, keys ks: Set<PhysicalKey>) { tap t; }");
}

#[test]
fn tv_11_23_unknown_annotation() {
    assert_eq!(
        codes("@allow(unreachable)\nfn f() -> Int { 0; }"),
        [Code::UnknownAnnotation]
    );
}

#[test]
fn tv_11_24_promote_on_fn() {
    assert_eq!(
        codes("@promote(all)\nfn f() -> Int { 0; }"),
        [Code::PromoteNotOnMain]
    );
}

#[test]
fn promote_on_main() {
    accepts("@promote(all)\nmain = Firmware { hardware: Pad, keymap: keys };");
    accepts("@expect(unreachable)\nfn f() -> Int { 0; }");
}

#[test]
fn imports() {
    accepts("import std.us;\nimport std.tap_hold.{Hand, tap_or_hold,};\nconst A1 = 1;");
}

#[test]
fn import_after_declaration() {
    assert_eq!(
        codes("const A1 = 1;\nimport std.us;"),
        [Code::ImportAfterDeclaration]
    );
}

#[test]
fn effects() {
    accepts(
        "export behavior momentary(l: Layer) involves await, writes { scoped layers |= #{l}; }",
    );
    accepts("fn f(g: () -> Int) -> Int involves claim, g { g(); }");
    assert_eq!(codes("fn f() involves { 0; }"), [Code::EmptyEffects]);
}

#[test]
fn tv_11_4_doc_comment() {
    let src = "/* a /* nested */ comment */\n/// The tapping term.\nconst Term = 200ms; // trailing\nconst Short = /* inline */ 150ms;";
    let p = parse_module(src);
    assert!(p.diagnostics.is_empty(), "{:#?}", p.diagnostics);
    let docs: Vec<Option<&str>> = p
        .tree
        .items
        .iter()
        .map(|i| match i {
            TopItem::Decl(d) => d.doc.map(|s| &src[s.start as usize..s.end as usize]),
            _ => None,
        })
        .collect();
    assert_eq!(docs, [Some("/// The tapping term."), None]);
}

#[test]
fn doc_comment_lines_join_and_attach_to_parts() {
    let src = "/// One.\n/// Two.\ntype T =\n  /// A variant.\n  | A\n  | B;";
    let p = parse_module(src);
    let TopItem::Decl(d) = &p.tree.items[0] else {
        panic!()
    };
    let s = d.doc.unwrap();
    assert_eq!(&src[s.start as usize..s.end as usize], "/// One.\n/// Two.");
    let DeclKind::Type {
        body: jobo_syntax::ast::TypeBody::Variants(vs),
        ..
    } = &d.kind
    else {
        panic!()
    };
    assert!(vs[0].doc.is_some());
    assert!(vs[1].doc.is_none());
}

#[test]
fn doc_comment_not_before_declaration() {
    // A doc comment followed by something other than a declaration is an
    // ordinary comment.
    accepts("fn f() -> Int {\n  /// not a declaration\n  0;\n}");
}

#[test]
fn state_and_const_param() {
    accepts("state layers: Set<Layer> = #{};\nfn f(const n: Int) -> Int { n; }");
}

#[test]
fn base_as_state_name() {
    accepts("state layer: Int = 0;");
}

#[test]
fn empty_module() {
    accepts("");
    accepts("// only a comment\n");
}

#[test]
fn missing_semicolon_after_declaration() {
    assert_eq!(
        first_error("const A1 = 1\nconst A2 = 2;"),
        (Code::MissingSemicolon, 1)
    );
}

#[test]
fn extra_semicolon_after_braces() {
    assert_eq!(codes("fn f() { (); };"), [Code::ExtraSemicolon]);
}

#[test]
fn invalid_utf8() {
    let p = parse_bytes(b"const A = 1;\n\xff");
    assert_eq!(p.diagnostics[0].kind.code(), Code::InvalidUtf8);
    assert_eq!(p.diagnostics[0].span.start, 13);
}

#[test]
fn recovery_skips_nested_braces() {
    // The constant has no name, so recovery starts at the top level and
    // must skip the whole item, nested braces included, reporting nothing
    // more until the next declaration.
    assert_eq!(
        codes("const = { { 1; }; };\nconst B1 = 1;\nconst c = 2;"),
        [Code::UnexpectedToken, Code::WrongCase]
    );
}

#[test]
fn recovery_does_not_stop_at_parentheses() {
    assert_eq!(
        codes("const = f(a) + 1;\nconst c = 2;"),
        [Code::UnexpectedToken, Code::WrongCase]
    );
}

#[test]
fn deep_nesting_of_every_kind() {
    // Each shape nests a different chain of parser functions; none may
    // overflow the stack before the depth limit stops it.
    let n = 100_000;
    let shapes = [
        format!("fn f() {{ {} }}", "{ ".repeat(n)),
        format!("fn f() {{ {} }}", "if a { ".repeat(n)),
        format!("const A = {};", "!".repeat(n)),
        format!("const A = {};", "-(".repeat(n)),
        format!("const A = {};", "f(".repeat(n)),
        format!("const A = {};", "#{".repeat(n)),
        format!("const A = {};", "match a { _ => ".repeat(n)),
        format!("fn f(x: Int) {{ match x {{ {} }}; }}", "(".repeat(n)),
        format!("const A: {} = 1;", "Option<".repeat(n)),
        format!("const A: {} = 1;", "(".repeat(n)),
        format!("hardware H {{ {} }}", "keys { ".repeat(n)),
        format!("fn f() {{ {} }}", "match await { press(self) => ".repeat(n)),
    ];
    for src in &shapes {
        assert!(codes(src).contains(&Code::NestingTooDeep), "{}", &src[..40]);
    }
}
