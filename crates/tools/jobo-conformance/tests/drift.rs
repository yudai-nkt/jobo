//! The drift check, against a small fixture chapter.

use std::path::PathBuf;

use jobo_conformance::drift::{Drift, check, check_tree};
use jobo_conformance::lists::Pending;
use jobo_conformance::{Case, Kind, SpecNum, SpecVector, read_spec};

fn n(s: &str) -> SpecNum {
    s.parse().unwrap()
}

fn fixture_spec() -> Vec<SpecVector> {
    read_spec(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spec")).unwrap()
}

/// A case read from its KDL text, with a program.
fn case(text: &str) -> Case {
    let mut case = Case::parse(text).unwrap();
    case.program = Some("program".into());
    case.validate().unwrap();
    case
}

fn static_case() -> (String, Case) {
    let text = "id \"3.1\"\nkind static\nfollows_from \"3.8\"\nstatic verdict=accepted\n";
    ("ch03/tv-3-01.kdl".into(), case(text))
}

fn dynamic_case() -> (String, Case) {
    let text = "id \"3.2\"\nkind dynamic\nfollows_from \"3.13\" \"3.14\"\n";
    ("ch03/tv-3-02.kdl".into(), case(text))
}

/// The case of TV 3.3, whose vector has no timeline.
fn words_case(outputs_in_words: bool) -> (String, Case) {
    let (_, mut case) = dynamic_case();
    case.id = n("3.3");
    case.follows_from = vec![n("3.2")];
    case.outputs_in_words = outputs_in_words;
    ("ch03/tv-3-03.kdl".into(), case)
}

fn pending(ids: &[&str]) -> Pending {
    Pending {
        vectors: ids.iter().map(|s| n(s)).collect(),
    }
}

#[test]
fn clean_tree_has_no_drift() {
    let d = check(
        &fixture_spec(),
        &[static_case(), dynamic_case()],
        &pending(&["3.3"]),
    );
    assert_eq!(d, vec![]);
}

#[test]
fn missing_case_is_reported() {
    let d = check(&fixture_spec(), &[static_case()], &pending(&["3.3"]));
    assert_eq!(d, vec![Drift::MissingCase(n("3.2"))]);
}

#[test]
fn pending_and_present_is_reported() {
    let d = check(
        &fixture_spec(),
        &[static_case(), dynamic_case()],
        &pending(&["3.1", "3.3"]),
    );
    assert_eq!(d, vec![Drift::PendingButPresent(n("3.1"))]);
}

#[test]
fn unknown_vectors_are_reported() {
    let (_, mut case) = static_case();
    case.id = n("3.9");
    let d = check(
        &fixture_spec(),
        &[
            static_case(),
            dynamic_case(),
            ("ch03/tv-3-09.kdl".into(), case),
        ],
        &pending(&["3.3", "3.8"]),
    );
    assert_eq!(
        d,
        vec![
            Drift::PendingUnknown(n("3.8")),
            Drift::UnknownVector {
                path: "ch03/tv-3-09.kdl".into(),
                id: n("3.9")
            },
        ]
    );
}

#[test]
fn kind_mismatch_is_reported() {
    let (path, mut case) = static_case();
    case.kind = Kind::TestBlock;
    let d = check(
        &fixture_spec(),
        &[(path, case), dynamic_case()],
        &pending(&["3.3"]),
    );
    assert_eq!(
        d,
        vec![Drift::KindMismatch {
            id: n("3.1"),
            spec: Kind::Static,
            case: Kind::TestBlock
        }]
    );
}

#[test]
fn follows_from_mismatch_is_reported() {
    let (path, mut case) = static_case();
    case.follows_from = vec![n("3.2")];
    let d = check(
        &fixture_spec(),
        &[(path, case), dynamic_case()],
        &pending(&["3.3"]),
    );
    assert_eq!(
        d,
        vec![Drift::FollowsFromMismatch {
            id: n("3.1"),
            spec: vec![n("3.8")],
            case: vec![n("3.2")]
        }]
    );
}

#[test]
fn a_dynamic_vector_without_a_timeline_is_drift() {
    // TV 3.3 has no timeline. Its case must say that the vector states its
    // outputs in words (as TV 8.38 does); otherwise the timeline is
    // missing, and the case would run nothing.
    let d = check(
        &fixture_spec(),
        &[static_case(), dynamic_case(), words_case(false)],
        &pending(&[]),
    );
    assert_eq!(d, vec![Drift::NoTimeline(n("3.3"))]);
    let d = check(
        &fixture_spec(),
        &[static_case(), dynamic_case(), words_case(true)],
        &pending(&[]),
    );
    assert_eq!(d, vec![]);
}

#[test]
fn outputs_in_words_with_a_timeline_is_drift() {
    let (path, mut case) = dynamic_case();
    case.outputs_in_words = true;
    let d = check(
        &fixture_spec(),
        &[static_case(), (path, case)],
        &pending(&["3.3"]),
    );
    assert_eq!(d, vec![Drift::TimelineInSpec(n("3.2"))]);
}

#[test]
fn real_tree_reads() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    check_tree(&root.join("docs/spec"), &root.join("conformance")).unwrap();
}
