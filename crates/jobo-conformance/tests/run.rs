//! The case runner, with a fake checker over a temporary suite.

use std::fs;
use std::path::{Path, PathBuf};

use jobo_conformance::examples::ExampleBlock;
use jobo_conformance::run::{CaseResult, CheckOutcome, Checker, run_suite};
use jobo_conformance::{Case, Verdict};

/// Answers with a fixed outcome per program text.
struct Fake(Vec<(&'static str, CheckOutcome)>);

impl Checker for Fake {
    fn check_program(&self, program: &str) -> CheckOutcome {
        self.0
            .iter()
            .find(|(p, _)| program.trim() == *p)
            .map(|(_, o)| o.clone())
            .unwrap_or_else(|| panic!("no outcome for {program:?}"))
    }
    fn check_examples(&self, _blocks: &[ExampleBlock]) -> CheckOutcome {
        unreachable!()
    }
}

fn error_at(line: u32) -> CheckOutcome {
    CheckOutcome {
        verdict: Verdict::Error,
        first_error_line: Some(line),
        warnings: vec![],
        notes: vec![format!("line {line}: something")],
    }
}

/// A suite with the given implemented rules and case files.
fn suite(name: &str, implemented: &str, cases: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("jobo-run-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    w("conformance/pending.toml", "vectors = []\n");
    w("conformance/drift-allowlist.toml", "");
    w(
        "conformance/implemented.toml",
        &format!("rules = [{implemented}]\n"),
    );
    for (rel, text) in cases {
        w(&format!("conformance/{rel}"), text);
    }
    root
}

const ERROR_CASE: &str = "id = \"11.6\"\nkind = \"static\"\nfollows_from = [\"11.7\"]\nprogram = \"bad\"\n[static]\nverdict = \"error\"\nerror_line = 3\n";

fn only(root: &Path, fake: Fake) -> CaseResult {
    let report = run_suite(root, &fake).unwrap();
    assert_eq!(report.results.len(), 1);
    report.results.into_iter().next().unwrap().1
}

#[test]
fn passes_when_verdict_and_line_match() {
    let root = suite("pass", "\"11.7\"", &[("ch11/tv-11-06.toml", ERROR_CASE)]);
    assert_eq!(
        only(&root, Fake(vec![("bad", error_at(3))])),
        CaseResult::Passed
    );
}

#[test]
fn fails_on_wrong_line() {
    let root = suite("line", "\"11.7\"", &[("ch11/tv-11-06.toml", ERROR_CASE)]);
    match only(&root, Fake(vec![("bad", error_at(4))])) {
        CaseResult::Failed(m) => assert!(m.contains("line 3") && m.contains("line 4"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn fails_on_wrong_verdict() {
    let case = "id = \"11.2\"\nkind = \"static\"\nfollows_from = [\"11.14\"]\nprogram = \"ok\"\n[static]\nverdict = \"accepted\"\n";
    let root = suite("verdict", "\"11.14\"", &[("ch11/tv-11-02.toml", case)]);
    match only(&root, Fake(vec![("ok", error_at(1))])) {
        CaseResult::Failed(m) => assert!(m.contains("accepted") && m.contains("something"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn skips_unimplemented_rules() {
    let case = "id = \"11.10\"\nkind = \"static\"\nfollows_from = [\"11.13\", \"7.5\"]\nprogram = \"ok\"\n[static]\nverdict = \"accepted\"\n";
    let root = suite("skip", "\"11.13\"", &[("ch11/tv-11-10.toml", case)]);
    match only(&root, Fake(vec![])) {
        CaseResult::Skipped(m) => assert!(m.contains("7.5"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn skips_dynamic_and_findings() {
    let dynamic =
        "id = \"5.6\"\nkind = \"dynamic\"\nfollows_from = []\nprogram = \"p\"\n[[runs]]\n";
    let findings = "id = \"4.3\"\nkind = \"static\"\nfollows_from = []\nprogram = \"p\"\n[static]\nverdict = \"error\"\nfindings = 2\n";
    let root = suite(
        "kinds",
        "",
        &[
            ("ch05/tv-5-06.toml", dynamic),
            ("ch04/tv-4-03.toml", findings),
        ],
    );
    let report = run_suite(&root, &Fake(vec![])).unwrap();
    assert!(
        report
            .results
            .iter()
            .all(|(_, r)| matches!(r, CaseResult::Skipped(_)))
    );
}

#[test]
fn error_line_only_on_errors() {
    let c: Case = toml::from_str("id = \"11.2\"\nkind = \"static\"\nfollows_from = []\nprogram = \"p\"\n[static]\nverdict = \"accepted\"\nerror_line = 2\n").unwrap();
    assert!(c.validate().is_err());
}

#[test]
fn program_xor_spec_examples() {
    let both: Case = toml::from_str("id = \"11.1\"\nkind = \"static\"\nfollows_from = []\nprogram = \"p\"\n[spec_examples]\n[static]\nverdict = \"accepted\"\n").unwrap();
    assert!(both.validate().is_err());
    let neither: Case = toml::from_str(
        "id = \"11.1\"\nkind = \"static\"\nfollows_from = []\n[static]\nverdict = \"accepted\"\n",
    )
    .unwrap();
    assert!(neither.validate().is_err());
    let examples: Case = toml::from_str("id = \"11.1\"\nkind = \"static\"\nfollows_from = []\n[[spec_examples.exclude]]\nid = \"11.3\"\nreason = \"r\"\n[static]\nverdict = \"accepted\"\n").unwrap();
    examples.validate().unwrap();
}

#[test]
fn report_counts_per_chapter() {
    let root = suite("report", "\"11.7\"", &[("ch11/tv-11-06.toml", ERROR_CASE)]);
    let report = run_suite(&root, &Fake(vec![("bad", error_at(3))])).unwrap();
    let text = report.to_string();
    assert!(
        text.lines()
            .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["ch11", "1", "0", "0"]),
        "{text}"
    );
    assert_eq!(report.failed(), 0);
}
