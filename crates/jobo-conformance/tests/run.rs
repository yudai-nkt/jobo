//! The case runner, with a fake checker over a temporary suite.

use std::fs;
use std::path::{Path, PathBuf};

use jobo_conformance::examples::ExampleBlock;
use jobo_conformance::run::{
    CaseResult, CheckOutcome, Checker, DynamicOutcome, TestBlockOutcome, run_suite, scenario_of,
};
use jobo_conformance::table::{Row, Run};
use jobo_conformance::{Case, Verdict};

/// Answers with a fixed outcome per program text.
struct Fake(Vec<(&'static str, CheckOutcome)>);

impl Checker for Fake {
    fn check_program(&self, program: &str) -> CheckOutcome {
        self.0
            .iter()
            .find(|(p, _)| program.trim() == p.trim())
            .map(|(_, o)| o.clone())
            .unwrap_or_else(|| panic!("no outcome for {program:?}"))
    }
    fn check_examples(&self, _blocks: &[ExampleBlock]) -> CheckOutcome {
        unreachable!()
    }
    /// Passes the scenario `PASS` expects; anything else mismatches.
    fn run_dynamic(&self, _program: &str, scenario: &str) -> DynamicOutcome {
        if scenario == PASS {
            DynamicOutcome::Passed
        } else {
            DynamicOutcome::Mismatch("line 2: expected 30ms kb{}, got nothing".into())
        }
    }
    /// `pass` passes, `fail` fails, anything else is not run.
    fn run_test_block(&self, program: &str) -> TestBlockOutcome {
        match program.trim() {
            "pass" => TestBlockOutcome::Passed,
            "fail" => TestBlockOutcome::Failed("assertion 2 is false".into()),
            _ => TestBlockOutcome::Unsupported,
        }
    }
}

const PASS: &str = "at 0 { press K0; expect { kb A } }\nat 30 { release K0; expect { kb } }\n";

fn error_at(line: u32) -> CheckOutcome {
    CheckOutcome {
        verdict: Verdict::Error,
        error_lines: vec![line],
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

const ERROR_CASE: &str =
    "id = \"11.6\"\nkind = \"static\"\nfollows_from = [\"11.7\"]\n[static]\nverdict = \"error\"\n";
/// The program of ERROR_CASE: the error is marked on line 3.
const ERROR_PROGRAM: &str = "a\nb\nbad  //~ error\n";

fn error_case() -> [(&'static str, &'static str); 2] {
    [
        ("ch11/tv-11-06.toml", ERROR_CASE),
        ("ch11/tv-11-06.jobo", ERROR_PROGRAM),
    ]
}

fn only(root: &Path, fake: Fake) -> CaseResult {
    let report = run_suite(root, &fake).unwrap();
    assert_eq!(report.results.len(), 1);
    report.results.into_iter().next().unwrap().1
}

#[test]
fn passes_when_verdict_and_line_match() {
    let root = suite("pass", "\"11.7\"", &error_case());
    assert_eq!(
        only(&root, Fake(vec![(ERROR_PROGRAM, error_at(3))])),
        CaseResult::Passed
    );
}

#[test]
fn fails_on_wrong_line() {
    let root = suite("line", "\"11.7\"", &error_case());
    match only(&root, Fake(vec![(ERROR_PROGRAM, error_at(4))])) {
        CaseResult::Failed(m) => assert!(m.contains("[3]") && m.contains("[4]"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn fails_on_wrong_verdict() {
    let case = "id = \"11.2\"\nkind = \"static\"\nfollows_from = [\"11.14\"]\n[static]\nverdict = \"accepted\"\n";
    let root = suite(
        "verdict",
        "\"11.14\"",
        &[("ch11/tv-11-02.toml", case), ("ch11/tv-11-02.jobo", "ok\n")],
    );
    match only(&root, Fake(vec![("ok", error_at(1))])) {
        CaseResult::Failed(m) => assert!(m.contains("accepted") && m.contains("something"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn skips_unimplemented_rules() {
    let case = "id = \"11.10\"\nkind = \"static\"\nfollows_from = [\"11.13\", \"7.5\"]\n[static]\nverdict = \"accepted\"\n";
    let root = suite(
        "skip",
        "\"11.13\"",
        &[("ch11/tv-11-10.toml", case), ("ch11/tv-11-10.jobo", "ok\n")],
    );
    match only(&root, Fake(vec![])) {
        CaseResult::Skipped(m) => assert!(m.contains("7.5"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn skips_findings() {
    let findings = "id = \"4.3\"\nkind = \"static\"\nfollows_from = []\n[static]\nverdict = \"error\"\nfindings = 2\n";
    let root = suite(
        "kinds",
        "",
        &[
            ("ch04/tv-4-03.toml", findings),
            ("ch04/tv-4-03.jobo", "p  //~ error\n"),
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

const DYNAMIC: &str = "id = \"5.6\"\nkind = \"dynamic\"\nfollows_from = []\n\
[[runs]]\n[[runs.rows]]\nt = \"0\"\ninput = \"press K0\"\noutputs = [\"kb{A}\"]\n\
[[runs.rows]]\nt = \"30\"\ninput = \"release K0\"\noutputs = [\"kb{}\"]\n";

#[test]
fn a_dynamic_case_runs() {
    let root = suite(
        "dyn-pass",
        "",
        &[("ch05/tv-5-06.toml", DYNAMIC), ("ch05/tv-5-06.jobo", "p\n")],
    );
    assert_eq!(only(&root, Fake(vec![])), CaseResult::Passed);
}

#[test]
fn a_dynamic_case_fails_naming_its_line() {
    let changed = DYNAMIC.replace("kb{}", "kb{B}");
    let root = suite(
        "dyn-fail",
        "",
        &[
            ("ch05/tv-5-06.toml", &changed),
            ("ch05/tv-5-06.jobo", "p\n"),
        ],
    );
    match only(&root, Fake(vec![])) {
        CaseResult::Failed(m) => assert!(m.contains("line 2"), "{m}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn waits_for_is_a_skip() {
    // Review Focus 5.
    let waiting = DYNAMIC.replace(
        "follows_from = []\n",
        "follows_from = []\nwaits_for = \"delivery\"\n",
    );
    let root = suite(
        "dyn-wait",
        "",
        &[
            ("ch05/tv-5-06.toml", &waiting),
            ("ch05/tv-5-06.jobo", "p\n"),
        ],
    );
    match only(&root, Fake(vec![])) {
        CaseResult::Skipped(m) => assert!(m.contains("delivery"), "{m}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn row_times_in_microseconds() {
    // Review Focus 1: milliseconds with fractions, read exactly.
    let row = |t: &str| Row {
        t: t.into(),
        input: Some("press K0".into()),
        outputs: vec![],
    };
    let run = Run {
        rows: vec![row("60.5"), row("0.001"), row("200"), row("1.250")],
    };
    assert_eq!(
        scenario_of(&run).unwrap(),
        "at 60.5 { press K0 }\nat 0.001 { press K0 }\nat 200 { press K0 }\nat 1.25 { press K0 }\n"
    );
}

fn load_error(name: &str, files: &[(&str, &str)]) -> String {
    let root = suite(name, "", files);
    run_suite(&root, &Fake(vec![])).unwrap_err().message
}

#[test]
fn error_cases_need_a_marker() {
    let m = load_error(
        "nomark",
        &[
            ("ch11/tv-11-06.toml", ERROR_CASE),
            ("ch11/tv-11-06.jobo", "bad\n"),
        ],
    );
    assert!(m.contains("//~ error"), "{m}");
}

#[test]
fn markers_only_on_errors() {
    let case =
        "id = \"11.2\"\nkind = \"static\"\nfollows_from = []\n[static]\nverdict = \"accepted\"\n";
    let m = load_error(
        "accmark",
        &[
            ("ch11/tv-11-02.toml", case),
            ("ch11/tv-11-02.jobo", "x  //~ error\n"),
        ],
    );
    assert!(m.contains("//~ error"), "{m}");
}

#[test]
fn program_file_is_required() {
    let m = load_error("noprog", &[("ch11/tv-11-06.toml", ERROR_CASE)]);
    assert!(m.contains("tv-11-06.jobo"), "{m}");
}

#[test]
fn program_without_case_is_an_error() {
    let m = load_error("orphan", &[("ch11/tv-11-09.jobo", "x\n")]);
    assert!(m.contains("tv-11-09.jobo"), "{m}");
}

#[test]
fn every_marked_line_needs_an_error() {
    let program = "a  //~ error\nb\nc  //~ error\n";
    let root = suite(
        "twomarks",
        "\"11.7\"",
        &[
            ("ch11/tv-11-06.toml", ERROR_CASE),
            ("ch11/tv-11-06.jobo", program),
        ],
    );
    match only(&root, Fake(vec![(program, error_at(1))])) {
        CaseResult::Failed(m) => assert!(m.contains('3'), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn program_xor_spec_examples() {
    let both = "id = \"11.1\"\nkind = \"static\"\nfollows_from = []\n[spec_examples]\n[static]\nverdict = \"accepted\"\n";
    let m = load_error(
        "both",
        &[("ch11/tv-11-01.toml", both), ("ch11/tv-11-01.jobo", "x\n")],
    );
    assert!(m.contains("spec_examples"), "{m}");
    let examples: Case = toml::from_str("id = \"11.1\"\nkind = \"static\"\nfollows_from = []\n[[spec_examples.exclude]]\nid = \"11.3\"\nreason = \"r\"\n[static]\nverdict = \"accepted\"\n").unwrap();
    examples.validate().unwrap();
}

#[test]
fn report_counts_per_chapter() {
    let root = suite("report", "\"11.7\"", &error_case());
    let report = run_suite(&root, &Fake(vec![(ERROR_PROGRAM, error_at(3))])).unwrap();
    let text = report.to_string();
    assert!(
        text.lines()
            .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["ch11", "1", "0", "0"]),
        "{text}"
    );
    assert_eq!(report.failed(), 0);
}

#[test]
fn skips_until_needs_are_implemented() {
    let case = "id = \"11.6\"\nkind = \"static\"\nfollows_from = [\"11.7\"]\nneeds = [\"9.6\"]\n[static]\nverdict = \"error\"\n";
    let files = [
        ("ch11/tv-11-06.toml", case),
        ("ch11/tv-11-06.jobo", ERROR_PROGRAM),
    ];
    let root = suite("needs-missing", "\"11.7\"", &files);
    match only(&root, Fake(vec![])) {
        CaseResult::Skipped(m) => assert!(m.contains("9.6") && !m.contains("11.7"), "{m}"),
        r => panic!("{r:?}"),
    }
    let root = suite("needs-met", "\"11.7\", \"9.6\"", &files);
    assert_eq!(
        only(&root, Fake(vec![(ERROR_PROGRAM, error_at(3))])),
        CaseResult::Passed
    );
}

#[test]
fn rows_at_the_start_and_rows_of_nothing() {
    // TV 4.33's only row is `— | — | —`; "start" is the start of a run.
    let row = |t: &str, outputs: Vec<String>| Row {
        t: t.into(),
        input: None,
        outputs,
    };
    let run = Run {
        rows: vec![row("—", vec![]), row("start", vec!["kb{}".into()])],
    };
    assert_eq!(scenario_of(&run).unwrap(), "at 0 { expect { kb } }\n");
    // TV 5.11's row `30 | — | —`: nothing happens at 30.
    let run = Run {
        rows: vec![row("30", vec![]), row("200", vec!["kb{LCtrl}".into()])],
    };
    assert_eq!(
        scenario_of(&run).unwrap(),
        "at 200 { expect { kb LCtrl } }\n"
    );
}

/// A test-block case of TV 6.39 whose program is `program`.
fn test_block_case(name: &str, passes: bool, program: &'static str) -> PathBuf {
    let case: &'static str = if passes {
        "id = \"6.39\"\nkind = \"test-block\"\nfollows_from = [\"6.12\"]\n[test_block]\npasses = true\n"
    } else {
        "id = \"6.39\"\nkind = \"test-block\"\nfollows_from = [\"6.12\"]\n[test_block]\npasses = false\n"
    };
    suite(
        name,
        "\"6.12\"",
        &[("ch06/tv-6-39.toml", case), ("ch06/tv-6-39.jobo", program)],
    )
}

#[test]
fn a_test_block_case_runs() {
    let fake = || Fake(vec![]);
    assert_eq!(
        only(&test_block_case("tb-pass", true, "pass\n"), fake()),
        CaseResult::Passed
    );
    assert_eq!(
        only(&test_block_case("tb-fail", false, "fail\n"), fake()),
        CaseResult::Passed
    );
    match only(&test_block_case("tb-wrong", true, "fail\n"), fake()) {
        CaseResult::Failed(m) => assert!(m.contains("assertion 2"), "{m}"),
        r => panic!("{r:?}"),
    }
    match only(&test_block_case("tb-unsupported", true, "other\n"), fake()) {
        CaseResult::Skipped(_) => {}
        r => panic!("{r:?}"),
    }
}
