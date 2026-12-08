//! The `jobo` command, run as a process.

use std::path::PathBuf;
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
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
    assert_eq!(lines.len(), 365);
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
