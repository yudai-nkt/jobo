//! The drift check, against a small fixture chapter.

use std::path::PathBuf;

use jobo_conformance::drift::{Drift, check, check_tree};
use jobo_conformance::lists::{AllowEntry, Allowlist, Pending};
use jobo_conformance::{
    Case, Kind, Row, Run, SpecNum, SpecVector, StaticExpect, Verdict, read_spec,
};

fn n(s: &str) -> SpecNum {
    s.parse().unwrap()
}

fn fixture_spec() -> Vec<SpecVector> {
    read_spec(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spec")).unwrap()
}

fn static_case() -> (String, Case) {
    let case = Case {
        id: n("3.1"),
        kind: Kind::Static,
        follows_from: vec![n("3.8")],
        needs: vec![],
        boundary_only: false,
        waits_for: None,
        program: Some("program".into()),
        spec_examples: None,
        static_expect: Some(StaticExpect {
            verdict: Verdict::Accepted,
            warnings: vec![],
            findings: None,
        }),
        runs: None,
        test_block: None,
    };
    ("ch03/tv-3-01.toml".into(), case)
}

fn row(t: &str, input: &str, outputs: &[&str]) -> Row {
    Row {
        t: t.into(),
        input: Some(input.into()),
        outputs: outputs.iter().map(|s| s.to_string()).collect(),
    }
}

fn dynamic_case() -> (String, Case) {
    let case = Case {
        id: n("3.2"),
        kind: Kind::Dynamic,
        follows_from: vec![n("3.13"), n("3.14")],
        needs: vec![],
        boundary_only: false,
        waits_for: None,
        program: Some("program".into()),
        spec_examples: None,
        static_expect: None,
        runs: Some(vec![Run {
            rows: vec![
                row("0", "press K0", &["kb{A}"]),
                row("30", "release K0", &["kb{}"]),
            ],
        }]),
        test_block: None,
    };
    ("ch03/tv-3-02.toml".into(), case)
}

fn range_case() -> (String, Case) {
    let (_, mut case) = dynamic_case();
    case.id = n("3.3");
    case.follows_from = vec![n("3.2")];
    ("ch03/tv-3-03.toml".into(), case)
}

fn pending(ids: &[&str]) -> Pending {
    Pending {
        vectors: ids.iter().map(|s| n(s)).collect(),
    }
}

fn allow(ids: &[&str]) -> Allowlist {
    Allowlist {
        entry: ids
            .iter()
            .map(|s| AllowEntry {
                id: n(s),
                reason: "r".into(),
            })
            .collect(),
    }
}

#[test]
fn clean_tree_has_no_drift() {
    let d = check(
        &fixture_spec(),
        &[static_case(), dynamic_case()],
        &pending(&["3.3"]),
        &allow(&[]),
    );
    assert_eq!(d, vec![]);
}

#[test]
fn missing_case_is_reported() {
    let d = check(
        &fixture_spec(),
        &[static_case()],
        &pending(&["3.3"]),
        &allow(&[]),
    );
    assert_eq!(d, vec![Drift::MissingCase(n("3.2"))]);
}

#[test]
fn pending_and_present_is_reported() {
    let d = check(
        &fixture_spec(),
        &[static_case(), dynamic_case()],
        &pending(&["3.1", "3.3"]),
        &allow(&[]),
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
            ("ch03/tv-3-09.toml".into(), case),
        ],
        &pending(&["3.3", "3.8"]),
        &allow(&[]),
    );
    assert_eq!(
        d,
        vec![
            Drift::PendingUnknown(n("3.8")),
            Drift::UnknownVector {
                path: "ch03/tv-3-09.toml".into(),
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
        &allow(&[]),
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
fn changed_row_is_reported() {
    let (path, mut case) = dynamic_case();
    case.runs.as_mut().unwrap()[0].rows[1].outputs = vec!["kb{A}".into()];
    let d = check(
        &fixture_spec(),
        &[static_case(), (path, case)],
        &pending(&["3.3"]),
        &allow(&[]),
    );
    assert_eq!(
        d,
        vec![Drift::RowsMismatch {
            id: n("3.2"),
            run: 0,
            row: 1,
            spec: Some(row("30", "release K0", &["kb{}"])),
            case: Some(row("30", "release K0", &["kb{A}"])),
        }]
    );
}

#[test]
fn extra_row_is_reported() {
    let (path, mut case) = dynamic_case();
    case.runs.as_mut().unwrap()[0]
        .rows
        .push(row("40", "press K0", &[]));
    let d = check(
        &fixture_spec(),
        &[static_case(), (path, case)],
        &pending(&["3.3"]),
        &allow(&[]),
    );
    assert_eq!(
        d,
        vec![Drift::RowsMismatch {
            id: n("3.2"),
            run: 0,
            row: 2,
            spec: None,
            case: Some(row("40", "press K0", &[]))
        }]
    );
}

#[test]
fn run_count_mismatch_is_reported() {
    let (path, mut case) = dynamic_case();
    let extra = case.runs.as_ref().unwrap()[0].clone();
    case.runs.as_mut().unwrap().push(extra);
    let d = check(
        &fixture_spec(),
        &[static_case(), (path, case)],
        &pending(&["3.3"]),
        &allow(&[]),
    );
    assert_eq!(
        d,
        vec![Drift::RunsMismatch {
            id: n("3.2"),
            spec: 1,
            case: 2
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
        &allow(&[]),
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
fn unparseable_table_needs_allowlist() {
    let cases = [static_case(), dynamic_case(), range_case()];
    let d = check(&fixture_spec(), &cases, &pending(&[]), &allow(&[]));
    assert!(
        matches!(d.as_slice(), [Drift::UnparseableNotAllowed { id, .. }] if *id == n("3.3")),
        "{d:?}"
    );
    assert_eq!(
        check(&fixture_spec(), &cases, &pending(&[]), &allow(&["3.3"])),
        vec![]
    );
}

#[test]
fn stale_allowlist_entry_is_reported() {
    let d = check(
        &fixture_spec(),
        &[static_case(), dynamic_case()],
        &pending(&["3.3"]),
        &allow(&["3.2"]),
    );
    assert_eq!(d, vec![Drift::StaleAllowEntry(n("3.2"))]);
}

#[test]
fn real_tree_reads() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    check_tree(&root.join("docs/spec"), &root.join("conformance")).unwrap();
}
