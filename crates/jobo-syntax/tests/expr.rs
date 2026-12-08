mod common;
use common::*;
use jobo_syntax::Code;

#[test]
fn tv_11_2_sum() {
    assert_eq!(expr("1 + 2 * 3 - 4"), "(- (+ 1 (* 2 3)) 4)");
}

#[test]
fn tv_11_2_sets() {
    assert_eq!(
        expr("#{A, B} | #{C} & #{A, C} - #{C}"),
        "(| #(A B) (& #(C) (- #(A C) #(C))))"
    );
}

#[test]
fn logic_and_comparison_levels() {
    assert_eq!(expr("a || b && c == d"), "(|| a (&& b (== c d)))");
    assert_eq!(
        expr("sides(m) & mods == #{}"),
        "(== (& (call sides m) mods) #())"
    );
}

#[test]
fn not_in_reads_prefix_first() {
    assert_eq!(expr("!l in layers"), "(in (! l) layers)");
    assert_eq!(expr("!(l in layers)"), "(! (in l layers))");
}

#[test]
fn tv_11_12_chained() {
    assert_eq!(codes("0 < n < 10"), [Code::ChainedComparison]);
}

#[test]
fn calls_and_labels() {
    assert_eq!(expr("f(a, tap: A).x"), "(. (call f a (tap: A)) x)");
    assert_eq!(expr("f(a,)"), "(call f a)");
    assert_eq!(expr("Layer.Nav"), "(. Layer Nav)");
}

#[test]
fn record_literal() {
    assert_eq!(
        expr("Firmware { hardware: Pad, keymap: keys }"),
        "(record Firmware (hardware: Pad) (keymap: keys))"
    );
}

#[test]
fn tv_11_20_list() {
    assert_eq!(codes("[D0, D1]"), [Code::ListOutsideHardware]);
}

#[test]
fn tv_11_7_line_breaks() {
    let one =
        expr("if l in layers { base_value(layers) - #{l}; } else { base_value(layers) | #{l}; }");
    let many = expr(
        "if l in layers\n    { base_value(layers) - #{l}; }\n  else\n    { base_value(layers) | #{l}; }",
    );
    assert_eq!(one, many);
    assert_eq!(
        one,
        "(if (in l layers) {(- (call base_value layers) #(l))} {(| (call base_value layers) #(l))})"
    );
}

#[test]
fn block_value_and_statements() {
    accepts(
        "{ var total = 0; let step: Int = 1; total += step; scoped layers |= #{l}; shared.layers := #{}; return; }",
    );
    accepts("{ tap A; become LShift; claim Backspace; end Backspace; take; return 1; }");
    accepts("{}");
}

#[test]
fn tv_11_6_missing_semicolon() {
    assert_eq!(
        first_error("{\n  { (); }\n  tap A;\n}"),
        (Code::MissingSemicolon, 2)
    );
}

#[test]
fn extra_semicolon() {
    assert_eq!(codes("{ a;; }"), [Code::ExtraSemicolon]);
}

#[test]
fn not_a_place() {
    assert_eq!(codes("{ f(x) := 1; }"), [Code::NotAPlace]);
    assert_eq!(codes("{ K0 := 1; }"), [Code::NotAPlace]);
}

#[test]
fn tv_11_26_reserved() {
    assert_eq!(codes("{ let tap = 1; tap; }")[0], Code::ReservedWord);
}

#[test]
fn else_if() {
    accepts("if a { 1; } else if b { 2; } else { 3; }");
}

#[test]
fn negative_literal_and_unit() {
    assert_eq!(expr("-1"), "(- 1)");
    assert_eq!(expr("()"), "()");
    assert_eq!(expr("1s + 500ms"), "(+ 1s 500ms)");
}

#[test]
fn annotated_paren() {
    accepts("@expect(unreachable) (x)");
}

#[test]
fn anon_fn() {
    accepts("fn (k: HostKey) -> Bool { true; }");
    accepts("fn () { (); }");
}

#[test]
fn loops() {
    accepts("for i in 0..8 { total += i; }");
    accepts("for k in ks { (); }");
    accepts("while n < 3 { n += 1; }");
    accepts("loop { (); }");
}

#[test]
fn head_expression_ends_before_brace() {
    // `Tap {` in a head is not a record literal: the brace begins the body.
    assert_eq!(expr("while Ready { (); }"), "(while Ready {()})");
    assert_eq!(
        expr("while (Tap { count: 1 }) == t { (); }"),
        "(while (== (record Tap (count: 1)) t) {()})"
    );
}

#[test]
fn deep_nesting() {
    let src = "(".repeat(100_000);
    assert!(codes(&src).contains(&Code::NestingTooDeep));
}

#[test]
fn unclosed_paren() {
    assert!(!codes("f(a, b").is_empty());
}
