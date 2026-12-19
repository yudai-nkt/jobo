//! The case runner, with a fake checker over a temporary suite.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use jobo_conformance::examples::ExampleBlock;
use jobo_conformance::run::{
    CaseResult, CheckOutcome, Checker, DynamicOutcome, TestBlockOutcome, run_suite,
};
use jobo_conformance::{Case, SpecNum, Verdict};

/// Answers with a fixed outcome per program text, and records the
/// timelines it is given.
struct Fake(Vec<(&'static str, CheckOutcome)>, RefCell<Vec<String>>);

fn fake(outcomes: Vec<(&'static str, CheckOutcome)>) -> Fake {
    Fake(outcomes, RefCell::new(Vec::new()))
}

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
    /// Records the timeline. A vector node is a syntax error, as the
    /// CLI's checker reports it; a timeline that expects `kb B`
    /// mismatches; any other passes.
    fn run_dynamic(&self, _program: &str, timeline: &str) -> DynamicOutcome {
        self.1.borrow_mut().push(timeline.to_string());
        if timeline.contains("physical") {
            DynamicOutcome::BadScenario(
                "[unknown_node] `physical` is vector notation (ch. 2)".into(),
            )
        } else if timeline.contains("kb B") {
            DynamicOutcome::Mismatch("at 30: expected kb B at 30, got kb at 30".into())
        } else {
            DynamicOutcome::Passed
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

/// A chapter of dynamic vectors: TV 5.6 has two timelines, TV 5.7 one
/// with vector notation, TV 5.8 none (its outputs in words), TV 5.9 one
/// that the fake checker mismatches.
const CHAPTER: &str = "# 5. A chapter\n\n## Test vectors\n\n\
### TV 5.6 — Two runs *(dynamic)*\n\n\
```kdl\nat 0 { press K0; expect { kb A } }\nat 30 { release K0; expect { kb } }\n```\n\n\
Then, separately:\n\n\
```kdl\nat 0 { press K0 }\n```\n\n\
Follows from: Rule 5.6.\n\n\
### TV 5.7 — Physical times *(dynamic)*\n\n\
```kdl\nphysical 0 { closes K0 }\nat 0 { press K0 }\n```\n\n\
Follows from: Rule 5.6.\n\n\
### TV 5.8 — No input *(dynamic)*\n\n\
There is no output. Follows from: Rule 5.6.\n\n\
### TV 5.9 — A mismatch *(dynamic)*\n\n\
```kdl\nat 0 { press K0; expect { kb A } }\nat 30 { release K0; expect { kb B } }\n```\n\n\
Follows from: Rule 5.6.\n";

/// The timelines of TV 5.6, as the specification gives them.
const TV_5_6: [&str; 2] = [
    "at 0 { press K0; expect { kb A } }\nat 30 { release K0; expect { kb } }",
    "at 0 { press K0 }",
];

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
    w("docs/spec/05-a-chapter.md", CHAPTER);
    w("conformance/pending.toml", "vectors = []\n");
    w(
        "conformance/implemented.toml",
        &format!("rules = [{implemented}]\n"),
    );
    for (rel, text) in cases {
        w(&format!("conformance/{rel}"), text);
    }
    root
}

const ERROR_CASE: &str = "id \"11.6\"\nkind static\nfollows_from \"11.7\"\nstatic verdict=error\n";
/// The program of ERROR_CASE: the error is marked on line 3.
const ERROR_PROGRAM: &str = "a\nb\nbad  //~ error\n";

fn error_case() -> [(&'static str, &'static str); 2] {
    [
        ("ch11/tv-11-06.kdl", ERROR_CASE),
        ("ch11/tv-11-06.jobo", ERROR_PROGRAM),
    ]
}

fn only(root: &Path, fake: Fake) -> CaseResult {
    only_with(root, &fake)
}

fn only_with(root: &Path, fake: &Fake) -> CaseResult {
    let report = run_suite(root, fake).unwrap();
    assert_eq!(report.results.len(), 1);
    report.results.into_iter().next().unwrap().1
}

#[test]
fn passes_when_verdict_and_line_match() {
    let root = suite("pass", "\"11.7\"", &error_case());
    assert_eq!(
        only(&root, fake(vec![(ERROR_PROGRAM, error_at(3))])),
        CaseResult::Passed
    );
}

#[test]
fn fails_on_wrong_line() {
    let root = suite("line", "\"11.7\"", &error_case());
    match only(&root, fake(vec![(ERROR_PROGRAM, error_at(4))])) {
        CaseResult::Failed(m) => assert!(m.contains("[3]") && m.contains("[4]"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn fails_on_wrong_verdict() {
    let case = "id \"11.2\"\nkind static\nfollows_from \"11.14\"\nstatic verdict=accepted\n";
    let root = suite(
        "verdict",
        "\"11.14\"",
        &[("ch11/tv-11-02.kdl", case), ("ch11/tv-11-02.jobo", "ok\n")],
    );
    match only(&root, fake(vec![("ok", error_at(1))])) {
        CaseResult::Failed(m) => assert!(m.contains("accepted") && m.contains("something"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn skips_unimplemented_rules() {
    let case =
        "id \"11.10\"\nkind static\nfollows_from \"11.13\" \"7.5\"\nstatic verdict=accepted\n";
    let root = suite(
        "skip",
        "\"11.13\"",
        &[("ch11/tv-11-10.kdl", case), ("ch11/tv-11-10.jobo", "ok\n")],
    );
    match only(&root, fake(vec![])) {
        CaseResult::Skipped(m) => assert!(m.contains("7.5"), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn skips_findings() {
    let findings = "id \"4.3\"\nkind static\nfollows_from\nstatic verdict=error findings=2\n";
    let root = suite(
        "kinds",
        "",
        &[
            ("ch04/tv-4-03.kdl", findings),
            ("ch04/tv-4-03.jobo", "p  //~ error\n"),
        ],
    );
    let report = run_suite(&root, &fake(vec![])).unwrap();
    assert!(
        report
            .results
            .iter()
            .all(|(_, r)| matches!(r, CaseResult::Skipped(_)))
    );
}

/// A dynamic case for TV `id` of the test chapter, with `extra` nodes.
fn dynamic(id: &str, extra: &str) -> String {
    format!("id \"{id}\"\nkind dynamic\nfollows_from \"5.6\"\n{extra}")
}

/// A suite with one dynamic case for TV 5.`n`.
fn dynamic_suite(name: &str, n: u8, extra: &str) -> PathBuf {
    let case = dynamic(&format!("5.{n}"), extra);
    suite(
        name,
        "\"5.6\"",
        &[
            (&format!("ch05/tv-5-0{n}.kdl"), &case),
            (&format!("ch05/tv-5-0{n}.jobo"), "p\n"),
        ],
    )
}

#[test]
fn a_dynamic_case_runs_the_spec_timelines() {
    let root = dynamic_suite("dyn-pass", 6, "");
    let fake = fake(vec![]);
    let report = run_suite(&root, &fake).unwrap();
    let id: SpecNum = "5.6".parse().unwrap();
    assert_eq!(report.results, [(id, CaseResult::Passed)]);
    // Both runs, in order, as the specification writes them.
    assert_eq!(*fake.1.borrow(), TV_5_6);
}

#[test]
fn a_dynamic_case_fails_naming_its_timeline() {
    let root = dynamic_suite("dyn-fail", 9, "");
    match only(&root, fake(vec![])) {
        // The timeline's first line in the chapter, and the difference.
        CaseResult::Failed(m) => {
            assert!(
                m.contains("05-a-chapter.md:36") && m.contains("kb B"),
                "{m}"
            )
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_vector_node_in_a_run_case_fails() {
    // Review Focus 4: a case that runs a timeline with vector notation
    // fails; it is not skipped.
    let root = dynamic_suite("dyn-vector", 7, "");
    match only(&root, fake(vec![])) {
        CaseResult::Failed(m) => assert!(m.contains("vector notation"), "{m}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn waits_for_is_a_skip() {
    // Review Focus 5: a case that waits for a component is skipped
    // before its timelines are run.
    let root = dynamic_suite("dyn-wait", 7, "waits_for \"input boundary\"\n");
    let fake = fake(vec![]);
    match only_with(&root, &fake) {
        CaseResult::Skipped(m) => assert!(m.contains("input boundary"), "{m}"),
        other => panic!("{other:?}"),
    }
    assert!(fake.1.borrow().is_empty());
}

#[test]
fn a_dynamic_case_without_a_timeline() {
    // Without a timeline the case fails, unless it says that the vector
    // states its outputs in words (TV 8.38); then nothing runs.
    match only(&dynamic_suite("dyn-none", 8, ""), fake(vec![])) {
        CaseResult::Failed(m) => assert!(m.contains("no timeline"), "{m}"),
        other => panic!("{other:?}"),
    }
    let root = dynamic_suite("dyn-words", 8, "outputs_in_words\n");
    assert_eq!(only(&root, fake(vec![])), CaseResult::Passed);
}

fn load_error(name: &str, files: &[(&str, &str)]) -> String {
    let root = suite(name, "", files);
    run_suite(&root, &fake(vec![])).unwrap_err().message
}

#[test]
fn error_cases_need_a_marker() {
    let m = load_error(
        "nomark",
        &[
            ("ch11/tv-11-06.kdl", ERROR_CASE),
            ("ch11/tv-11-06.jobo", "bad\n"),
        ],
    );
    assert!(m.contains("//~ error"), "{m}");
}

#[test]
fn markers_only_on_errors() {
    let case = "id \"11.2\"\nkind static\nfollows_from\nstatic verdict=accepted\n";
    let m = load_error(
        "accmark",
        &[
            ("ch11/tv-11-02.kdl", case),
            ("ch11/tv-11-02.jobo", "x  //~ error\n"),
        ],
    );
    assert!(m.contains("//~ error"), "{m}");
}

#[test]
fn program_file_is_required() {
    let m = load_error("noprog", &[("ch11/tv-11-06.kdl", ERROR_CASE)]);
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
            ("ch11/tv-11-06.kdl", ERROR_CASE),
            ("ch11/tv-11-06.jobo", program),
        ],
    );
    match only(&root, fake(vec![(program, error_at(1))])) {
        CaseResult::Failed(m) => assert!(m.contains('3'), "{m}"),
        r => panic!("{r:?}"),
    }
}

#[test]
fn program_xor_spec_examples() {
    let both = "id \"11.1\"\nkind static\nfollows_from\nspec_examples\nstatic verdict=accepted\n";
    let m = load_error(
        "both",
        &[("ch11/tv-11-01.kdl", both), ("ch11/tv-11-01.jobo", "x\n")],
    );
    assert!(m.contains("spec_examples"), "{m}");
    let examples = Case::parse(
        "id \"11.1\"\nkind static\nfollows_from\nspec_examples { exclude \"11.3\" \"r\"; }\nstatic verdict=accepted\n",
    )
    .unwrap();
    examples.validate().unwrap();
}

#[test]
fn report_counts_per_chapter() {
    let root = suite("report", "\"11.7\"", &error_case());
    let report = run_suite(&root, &fake(vec![(ERROR_PROGRAM, error_at(3))])).unwrap();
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
    let case =
        "id \"11.6\"\nkind static\nfollows_from \"11.7\"\nneeds \"9.6\"\nstatic verdict=error\n";
    let files = [
        ("ch11/tv-11-06.kdl", case),
        ("ch11/tv-11-06.jobo", ERROR_PROGRAM),
    ];
    let root = suite("needs-missing", "\"11.7\"", &files);
    match only(&root, fake(vec![])) {
        CaseResult::Skipped(m) => assert!(m.contains("9.6") && !m.contains("11.7"), "{m}"),
        r => panic!("{r:?}"),
    }
    let root = suite("needs-met", "\"11.7\", \"9.6\"", &files);
    assert_eq!(
        only(&root, fake(vec![(ERROR_PROGRAM, error_at(3))])),
        CaseResult::Passed
    );
}

/// A test-block case of TV 6.39 whose program is `program`.
fn test_block_case(name: &str, passes: bool, program: &'static str) -> PathBuf {
    let case: &'static str = if passes {
        "id \"6.39\"\nkind test-block\nfollows_from \"6.12\"\ntest_block passes=#true\n"
    } else {
        "id \"6.39\"\nkind test-block\nfollows_from \"6.12\"\ntest_block passes=#false\n"
    };
    suite(
        name,
        "\"6.12\"",
        &[("ch06/tv-6-39.kdl", case), ("ch06/tv-6-39.jobo", program)],
    )
}

#[test]
fn a_test_block_case_runs() {
    let fake = || fake(vec![]);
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
