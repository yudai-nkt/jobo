//! Types and type declarations (Rules 7.1, 7.2, 7.4, 7.11).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(
        a.syntax.is_empty(),
        "syntax errors in {src:?}: {:?}",
        a.lines(src)
    );
    a.lines(src)
        .into_iter()
        .map(|(span, code, _)| (index.line_col(span.start).0, code))
        .collect()
}

#[test]
fn tv_7_33_a_recursive_type() {
    assert_eq!(
        found("type Node = { key: HostKey, next: Option<Node> };"),
        [(1, "recursive_type")]
    );
}

#[test]
fn recursion_through_options_and_variants() {
    assert_eq!(
        found("type T = Leaf | One(Option<T>);"),
        [(1, "recursive_type")]
    );
    assert_eq!(
        found("type A = { b: B };\ntype B = One | Two(A);"),
        [(1, "recursive_type"), (2, "recursive_type")]
    );
    assert_eq!(
        found("type A = { n: Int };\ntype B = { a: A, o: Option<A> };"),
        []
    );
}

#[test]
fn tv_7_17_sets_of_enumerable_types_only() {
    let src =
        "type Layer = Base | Nav;\nconst Held: Set<Layer> = #{};\nconst Counts: Set<Int> = #{};";
    assert_eq!(found(src), [(3, "not_enumerable")]);
}

#[test]
fn enumerable_types() {
    assert_eq!(
        found(
            "const A: Set<HostKey> = #{};\nconst B: Set<Modifier> = #{};\nconst C: Set<Bool> = #{};"
        ),
        []
    );
    assert_eq!(
        found("const A: Set<Option<HostKey>> = #{};"),
        [(1, "not_enumerable")]
    );
    assert_eq!(
        found("type Step = Idle | Counting(Int);\nconst A: Set<Step> = #{};"),
        [(2, "not_enumerable")]
    );
}

#[test]
fn unknown_and_misapplied_types() {
    assert_eq!(found("const A: Nope = 1;"), [(1, "unknown_name")]);
    assert_eq!(found("const A: Set = #{};"), [(1, "type_arguments")]);
    assert_eq!(found("const A: Int<Bool> = 1;"), [(1, "type_arguments")]);
    assert_eq!(found("const A: PhysicalKey = 1;"), [(1, "unknown_name")]);
}
