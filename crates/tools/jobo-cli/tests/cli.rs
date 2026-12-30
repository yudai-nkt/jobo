//! The `jobo` command, run as a process.

use std::path::PathBuf;
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn jobo(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jobo"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn list_vectors_prints_every_vector() {
    let root = repo_root();
    let out = jobo(&[
        "conformance",
        "list-vectors",
        "--root",
        root.to_str().unwrap(),
    ]);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 378);
    assert_eq!(lines[0], "3.1");
}

#[test]
fn drift_on_repo_is_clean() {
    let root = repo_root();
    let out = jobo(&["conformance", "drift", "--root", root.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn drift_reports_a_missing_root() {
    let out = jobo(&["conformance", "drift", "--root", "/nonexistent/jobo"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn unknown_subcommand_exits_2() {
    assert_eq!(jobo(&["frobnicate"]).status.code(), Some(2));
}

/// A file with `bytes` in a fresh temporary directory.
fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jobo-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.jobo");
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn check_accepts() {
    let f = temp_file("accepts", b"const A1 = 1;\n");
    let out = jobo(&["check", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("accepted"));
}

#[test]
fn check_reports_line() {
    let f = temp_file("line", b"const A = 1;\nconst D2 = 200m;\n");
    let out = jobo(&["check", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains(":2:12: error[bad_literal]"), "{stderr}");
}

#[test]
fn check_invalid_utf8() {
    let f = temp_file("utf8", b"const A = 1;\n\xff\n");
    let out = jobo(&["check", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains(":2:1: error[invalid_utf8]"), "{stderr}");
}

#[test]
fn check_missing_file() {
    let out = jobo(&["check", "/nonexistent/main.jobo"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("/nonexistent/main.jobo"));
}

#[test]
fn conformance_run_on_repo() {
    let root = repo_root();
    let out = jobo(&["conformance", "run", "--root", root.to_str().unwrap()]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn check_is_linear_in_errors() {
    // Important 2: 20 000 errors must not take quadratic time.
    let f = temp_file("many", ";\n".repeat(20_000).as_bytes());
    let start = std::time::Instant::now();
    let out = jobo(&["check", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

#[test]
fn run_prints_the_outputs() {
    let src = "import intrinsic.mcu;\nboard Bd { mcu: mcu.Virtual; pins { D2 = P2; }; }\nhardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\nkeymap keys { K0 => LShift + A; }\nmain = Firmware { hardware: Pad, keymap: keys };\n";
    let program = temp_file("run_kb.jobo", src.as_bytes());
    let inputs = temp_file("run_kb.txt", b"at 0 { press K0 }\nat 30 { release K0 }\n");
    let out = jobo(&["run", program.to_str().unwrap(), inputs.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        stdout,
        "at 0 {\n    press K0\n    expect { kb LShift A }\n}\nat 30 {\n    release K0\n    expect { kb }\n}\n"
    );
}

#[test]
fn run_reports_on_stderr() {
    // Review of #49: stdout carries the outputs only; diagnostics and
    // mismatches go to stderr.
    let src = "import intrinsic.mcu;\nboard Bd { mcu: mcu.Virtual; pins { D2 = P2; }; }\nhardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\nkeymap keys { K0 => A; }\nmain = Firmware { hardware: Pad, keymap: keys };\n";
    let program = temp_file("run_err.jobo", src.as_bytes());
    let mismatch = temp_file(
        "run_err_mismatch.txt",
        b"at 0 { press K0; expect { kb B } }\n",
    );
    let out = jobo(&["run", program.to_str().unwrap(), mismatch.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "at 0 {\n    press K0\n    expect { kb A }\n}\n"
    );
    assert!(String::from_utf8(out.stderr).unwrap().contains("mismatch"));
    let bad = temp_file("run_err_bad.txt", b"at 0 { press K9 }\n");
    let out = jobo(&["run", program.to_str().unwrap(), bad.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "");
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("unknown_name")
    );
    let rejected = temp_file("run_err_rejected.jobo", b"const X = ;\n");
    let out = jobo(&["run", rejected.to_str().unwrap(), bad.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "");
    // The diagnostics and their count, as `jobo check` prints them.
    let stderr = String::from_utf8(out.stderr).unwrap();
    let last = stderr.lines().last().unwrap();
    assert!(
        last.ends_with(" error") || last.ends_with(" errors"),
        "{stderr}"
    );
}

#[test]
fn run_says_when_there_is_no_main() {
    let program = temp_file("no_main.jobo", b"const X = 1;\n");
    let inputs = temp_file("no_main.txt", b"");
    let out = jobo(&["run", program.to_str().unwrap(), inputs.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("no `main`"), "{stderr}");
}

#[test]
fn accepted_programs_with_main_run() {
    // Plan 6: what `jobo check` accepts, `jobo run` runs. With no input
    // only timestamp 0 runs: this checks that an IR exists and the
    // command's plumbing; `jobo-scenario`'s `conformance_programs` test
    // runs every key's behavior.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let std_dir = root.join("std");
    let empty = temp_file("accepted_run.txt", b"");
    let mut failed = Vec::new();
    for chapter in std::fs::read_dir(root.join("conformance")).unwrap() {
        let chapter = chapter.unwrap().path();
        if !chapter.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&chapter).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_none_or(|e| e != "jobo") {
                continue;
            }
            let src = std::fs::read_to_string(&file).unwrap();
            if !src.lines().any(|l| l.starts_with("main =")) {
                continue;
            }
            let f = file.to_str().unwrap();
            let std_arg = std_dir.to_str().unwrap();
            if jobo(&["check", f, "--std", std_arg]).status.code() != Some(0) {
                continue;
            }
            let out = jobo(&["run", f, empty.to_str().unwrap(), "--std", std_arg]);
            if out.status.code() != Some(0) {
                failed.push(format!("{f}: {}", String::from_utf8_lossy(&out.stderr)));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn check_reports_errors_on_stderr() {
    // #50: what explains a non-zero exit goes to stderr.
    let program = temp_file("check_err.jobo", b"const X = ;\n");
    let out = jobo(&["check", program.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "");
    let stderr = String::from_utf8(out.stderr).unwrap();
    let last = stderr.lines().last().unwrap();
    assert!(
        last.ends_with(" error") || last.ends_with(" errors"),
        "{stderr}"
    );
}

#[test]
fn check_reports_warnings_on_stderr() {
    let program = temp_file("check_warn.jobo", b"const BIG = 2_000_000_000 * 2;\n");
    let out = jobo(&["check", program.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "accepted, 1 warning\n"
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("warning"), "{stderr}");
}

/// A repository tree with a vector that has no case file (a drift) and
/// one whose case states the wrong verdict (a failure).
fn broken_suite(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("jobo-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let put = |path: &str, text: &str| {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    put(
        "docs/spec/03-a.md",
        "# 3. A chapter\n\n## Test vectors\n\n### TV 3.1 \u{2014} A static vector *(static)*\n\n```\nconst X = 1;\n```\n\nExpected: **accepted**. Follows from: Rule 3.8.\n\n### TV 3.2 \u{2014} A vector without a case *(static)*\n\n```\nconst Y = 1;\n```\n\nExpected: **accepted**. Follows from: Rule 3.8.\n",
    );
    put("conformance/implemented.toml", "rules = [\"3.8\"]\n");
    put("conformance/pending.toml", "vectors = []\n");
    put(
        "conformance/ch03/tv-3-01.kdl",
        "id \"3.1\"\nkind static\nfollows_from \"3.8\"\n\nstatic verdict=error\n",
    );
    put("conformance/ch03/tv-3-01.jobo", "const X = 2; //~ error\n");
    put(
        "docs/spec/09-standard-library.md",
        "# 9. Library\n\n```std.behaviors\nexport behavior noop() { }\n```\n\n\
         US host layout:\n\n| c | k | Shift |\n|-|-|-|\n| `!` | `N1` | yes |\n\n\
         JIS host layout:\n\n| c | k | Shift |\n|-|-|-|\n| `!` | `N1` | yes |\n",
    );
    put(
        "docs/spec/11-concrete-syntax.md",
        "# 11. Syntax\n\n## Appendix: host-layout constant names\n\n| char | name |\n|-|-|\n| `!` | `Exclamation` |\n",
    );
    let constant = "export const Exclamation: KeyIntent = LShift + HostKey.N1;  // !\n";
    put("std/behaviors.jobo", "export behavior noop() { }\n");
    put("std/us.jobo", constant);
    put("std/jis.jobo", constant);
    root
}

#[test]
fn drift_reports_on_stderr() {
    let root = broken_suite("drift_stderr");
    let out = jobo(&["conformance", "drift", "--root", root.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("drift"), "{stderr}");
}

#[test]
fn drift_reports_a_std_file_that_differs_from_chapter_9() {
    let root = broken_suite("drift_std");
    std::fs::write(
        root.join("std/behaviors.jobo"),
        "export behavior noop() { tap A; }\n",
    )
    .unwrap();
    let out = jobo(&["conformance", "drift", "--root", root.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("std/behaviors.jobo: line 1 is `export behavior noop() { tap A; }`"),
        "{stderr}"
    );
    assert!(stderr.contains("2 drifts"), "{stderr}");
}

#[test]
fn conformance_run_reports_a_failure_on_stderr() {
    let root = broken_suite("run_stderr");
    let out = jobo(&["conformance", "run", "--root", root.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("total"), "{stderr}");
}

#[test]
fn conformance_run_fails_a_case_whose_timeline_has_vector_notation() {
    // Review Focus 4: a case that runs (no `waits_for`) and whose
    // vector's timeline uses vector notation fails with the syntax error;
    // it is not skipped.
    let root = std::env::temp_dir().join(format!("jobo-cli-{}-vector-node", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let put = |path: &str, text: &str| {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    put(
        "docs/spec/05-a.md",
        "# 5. A chapter\n\n## Test vectors\n\n### TV 5.1 \u{2014} Physical times *(dynamic)*\n\n\
         ```kdl\nphysical 0 { closes K0 }\nat 0 { press K0; expect { kb A } }\n```\n\n\
         Follows from: Rule 5.2.\n",
    );
    put("conformance/implemented.toml", "rules = [\"5.2\"]\n");
    put("conformance/pending.toml", "vectors = []\n");
    put(
        "conformance/ch05/tv-5-01.kdl",
        "id \"5.1\"\nkind dynamic\nfollows_from \"5.2\"\n",
    );
    let program = std::fs::read_to_string(repo_root().join("conformance/ch05/tv-5-01.jobo"));
    put("conformance/ch05/tv-5-01.jobo", &program.unwrap());
    std::fs::create_dir_all(root.join("std")).unwrap();
    let out = jobo(&["conformance", "run", "--root", root.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("TV 5.1: FAILED")
            && stderr.contains("docs/spec/05-a.md:8")
            && stderr.contains("vector notation"),
        "{stderr}"
    );
}

#[test]
fn test_runs_each_block() {
    let src = "const MODES = 3;\n\
        fn next(i: Int) -> Int { (i + 1) % MODES; }\n\
        test division { assert next(2) == 0; assert next(-5) == -1; }\n";
    let file = temp_file("test_ok.jobo", src.as_bytes());
    let out = jobo(&["test", file.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "test division ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_reports_a_failure() {
    let src = "fn one() -> Int { 1; }\n\
        test ok_one { assert one() == 1; }\n\
        test bad_one { assert one() == 1; assert one() == 2; }\n";
    let file = temp_file("test_fail.jobo", src.as_bytes());
    let out = jobo(&["test", file.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("test ok_one ... ok\n"), "{stdout}");
    assert!(stdout.contains("test bad_one ... FAILED"), "{stdout}");
    assert!(stdout.ends_with("1 passed, 1 failed\n"), "{stdout}");
}

#[test]
fn test_prints_warnings() {
    // #76's deferred minor: an accepted module's warnings are shown.
    let src = "const BIG = Int.MAX + 1;\n\
        fn one() -> Int { 1; }\n\
        test ok_one { assert one() == 1; }\n";
    let file = temp_file("test_warn.jobo", src.as_bytes());
    let out = jobo(&["test", file.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("warning[constant_saturation]"), "{stderr}");
}

/// A program with a virtual board and one tap-hold key, then `scenarios`.
fn scenario_program(scenarios: &str) -> String {
    let head = "import intrinsic.mcu;\n\
        board Bd { mcu: mcu.Virtual; pins { D0 = P0; D1 = P1; }; }\n\
        hardware Pad {\n\
          board: Bd;\n\
          keys { K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); };\n\
          debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
          host: usb();\n\
        }\n\
        keymap keys { K0 => A; K1 => B; }\n\
        main = Firmware { hardware: Pad, keymap: keys };\n";
    format!("{head}{scenarios}")
}

#[test]
fn jobo_test_runs_a_scenario_block() {
    let src = scenario_program(
        "scenario passes {\n  at 0 {\n    press K0\n    expect { kb A }\n  }\n  at 10 {\n    release K0\n    expect { kb }\n  }\n}\n\
         scenario misses {\n  at 0 { press K0 }\n  at 120 { expect { kb B } }\n}\n",
    );
    let file = temp_file("scenario_blocks.jobo", src.as_bytes());
    let out = jobo(&["test", file.to_str().unwrap()]);
    let stdout = String::from_utf8(out.stdout.clone()).unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stdout.contains("scenario passes ... ok\n"), "{stdout}");
    assert!(stdout.contains("scenario misses ... FAILED"), "{stdout}");
    assert!(stdout.ends_with("1 passed, 1 failed\n"), "{stdout}");
}

#[test]
fn a_mismatch_points_at_the_at_node() {
    let src = scenario_program(
        "scenario misses {\n  at 0 { press K0 }\n  at 120 { expect { kb B } }\n}\n",
    );
    let file = temp_file("scenario_at.jobo", src.as_bytes());
    let out = jobo(&["test", file.to_str().unwrap()]);
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("at 120: expected kb B at 120, got kb A at 0"),
        "{stdout}"
    );
    assert!(!stdout.contains("scenario line"), "{stdout}");
}

/// A program for the XIAO nRF52840 board of the standard library.
fn nape() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/programs/nape.jobo")
}

#[test]
fn check_accepts_a_program_on_the_xiao_board() {
    let std_dir = repo_root().join("std");
    let out = jobo(&[
        "check",
        nape().to_str().unwrap(),
        "--std",
        std_dir.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A program with one key, `K0 => A`, for the timeline tests.
fn one_key_program(name: &str) -> PathBuf {
    let src = "import intrinsic.mcu;\nboard Bd { mcu: mcu.Virtual; pins { D2 = P2; }; }\nhardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\nkeymap keys { K0 => A; }\nmain = Firmware { hardware: Pad, keymap: keys };\n";
    temp_file(name, src.as_bytes())
}

const TAP_TIMELINE: &str = "at 0 {\n    press K0\n    expect { kb A }\n}\nat 120 {\n    release K0\n    expect { kb }\n}\n";

#[test]
fn run_records_a_timeline() {
    let program = one_key_program("rec.jobo");
    let inputs = temp_file("rec.txt", b"at 0 { press K0 }\nat 120 { release K0 }");
    let out = jobo(&["run", program.to_str().unwrap(), inputs.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), TAP_TIMELINE);
}

#[test]
fn run_output_reads_back() {
    let program = one_key_program("back.jobo");
    let inputs = temp_file("back.txt", TAP_TIMELINE.as_bytes());
    let out = jobo(&["run", program.to_str().unwrap(), inputs.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), TAP_TIMELINE);
}

#[test]
fn run_reads_qualified_names_and_writes_bare_ones() {
    // https://github.com/yudai-nkt/jobo/issues/129: a timeline's names
    // resolve as the entry module's, qualified ones too; the output
    // writes the bare names, and reads back.
    let src = "import intrinsic.mcu;\nboard Bd { mcu: mcu.Virtual; pins { D2 = P2; }; }\nhardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\nkeymap keys { K0 => LShift + A; }\nmain = Firmware { hardware: Pad, keymap: keys };\n";
    let program = temp_file("run_qualified.jobo", src.as_bytes());
    let inputs = temp_file(
        "run_qualified.txt",
        b"at 0 { press K0; expect { kb Modifier.LShift HostKey.A } }\nat 30 { release K0; expect { kb } }\n",
    );
    let out = jobo(&["run", program.to_str().unwrap(), inputs.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let written = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        written,
        "at 0 {\n    press K0\n    expect { kb LShift A }\n}\nat 30 {\n    release K0\n    expect { kb }\n}\n"
    );
    let back = temp_file("run_qualified_back.txt", written.as_bytes());
    let out = jobo(&["run", program.to_str().unwrap(), back.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), written);
    // A qualified name that names nothing.
    let nothing = temp_file("run_qualified_nothing.txt", b"at 0 { press std.K0 }\n");
    let out = jobo(&["run", program.to_str().unwrap(), nothing.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("[unknown_name]: `std.K0`"), "{stderr}");
}

#[test]
fn a_wrong_expect_exits_1() {
    let program = one_key_program("wrong.jobo");
    let inputs = temp_file("wrong.txt", b"at 0 { press K0; expect { kb B } }\n");
    let out = jobo(&["run", program.to_str().unwrap(), inputs.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("mismatch at 0: expected kb B at 0, got kb A at 0"),
        "{stderr}"
    );
}

#[test]
fn vector_notation_is_refused() {
    let program = one_key_program("vector.jobo");
    let inputs = temp_file("vector.txt", b"physical 0 { closes K0 }\n");
    let out = jobo(&["run", program.to_str().unwrap(), inputs.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("vector notation"), "{stderr}");
}

#[test]
fn timer_outputs_get_their_own_at() {
    let src = "import intrinsic.mcu;\nimport std.tap_hold.{tap_or_hold, by_term};\nboard Bd { mcu: mcu.Virtual; pins { D2 = P2; }; }\nhardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\nkeymap keys { K0 => tap_or_hold(tap: A, hold: LCtrl, term: 200ms, decide: by_term); }\nmain = Firmware { hardware: Pad, keymap: keys };\n";
    let program = temp_file("timer.jobo", src.as_bytes());
    let inputs = temp_file("timer.txt", b"at 0 { press K0 }\nat 300 { release K0 }\n");
    let std_dir = repo_root().join("std");
    let out = jobo(&[
        "run",
        program.to_str().unwrap(),
        inputs.to_str().unwrap(),
        "--std",
        std_dir.to_str().unwrap(),
    ]);
    let stdout = String::from_utf8(out.stdout.clone()).unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(
        stdout.contains("at 200 {\n    expect { kb LCtrl }\n}\n"),
        "{stdout}"
    );
}

/// The program of `docs/implementation/order.md`: keys, an encoder, an
/// indicator bound to the host's Caps Lock LED, consumer controls and a
/// bootloader key.
const ORDER_MD: &str = "import intrinsic.mcu;\n\
board VirtualBoard { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6; D7 = P7; D8 = P8; D9 = P9; }; }\n\
hardware Pad {\n\
  board: VirtualBoard;\n\
  keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); K2 = direct(D4, active: Low); K3 = direct(D5, active: Low); KE = direct(D8, active: Low); };\n\
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);\n\
  indicator CapsInd = led(D9, lit: High);\n\
  debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
  host: usb();\n\
}\n\
bind CapsInd = host.caps_lock;\n\
keymap keys { K0 => A; K1 => LCtrl + C; K2 => CapsLock; K3 => bootloader(); KE => Mute; E0.cw => VolumeUp; E0.ccw => VolumeDown; }\n\
main = Firmware { hardware: Pad, keymap: keys };\n";

#[test]
fn every_kind_of_event_reads_back() {
    let program = temp_file("every.jobo", ORDER_MD.as_bytes());
    let timeline = "at 0 { press K0 }\nat 30 { release K0 }\nat 100 { press K1 }\n\
        at 130 { release K1 }\nat 200 { step E0 cw }\nat 250 { step E0 ccw }\n\
        at 300 { press KE }\nat 340 { release KE }\nat 400 { press K2 }\n\
        at 405.5 { led Caps on }\nat 430.25 { release K2 }\nat 450 { suspend }\n\
        at 460 { resume }\nat 500 { press K3 }\n";
    let inputs = temp_file("every.txt", timeline.as_bytes());
    let run = |input: &std::path::Path| {
        jobo(&["run", program.to_str().unwrap(), input.to_str().unwrap()])
    };
    let first = run(&inputs);
    assert_eq!(first.status.code(), Some(0), "{first:?}");
    let written = String::from_utf8(first.stdout).unwrap();
    for node in [
        "step E0 cw",
        "step E0 ccw",
        "led Caps on",
        "suspend",
        "resume",
        "cc VolumeUp",
        "cc Mute",
        "cc",
        "ind CapsInd on",
        "bootloader",
        "at 405.5 {",
        "at 430.25 {",
    ] {
        assert!(written.contains(node), "{node}: {written}");
    }
    let again = run(&temp_file("every_back.txt", written.as_bytes()));
    assert_eq!(again.status.code(), Some(0), "{again:?}");
    assert_eq!(String::from_utf8(again.stdout).unwrap(), written);
}
