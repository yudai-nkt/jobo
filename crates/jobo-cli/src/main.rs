//! The `jobo` command.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod check;
mod run;

use jobo_conformance::drift::check_tree;
use jobo_conformance::read_spec;
use jobo_conformance::run::run_suite;

const USAGE: &str = "usage: jobo check <file> [--std DIR]\n       jobo run <file> <inputs|-> [--std DIR]\n       jobo conformance <drift|list-vectors|run> [--root DIR]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("jobo: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    match args {
        [command, file] if command == "check" => {
            return check::check_file(file, &check::StdDir::locate(None));
        }
        [command, file, flag, dir] if command == "check" && flag == "--std" => {
            return check::check_file(file, &check::StdDir::locate(Some(Path::new(dir))));
        }
        [command, file, inputs] if command == "run" => {
            return run::run_file(file, inputs, &check::StdDir::locate(None));
        }
        [command, file, inputs, flag, dir] if command == "run" && flag == "--std" => {
            return run::run_file(file, inputs, &check::StdDir::locate(Some(Path::new(dir))));
        }
        _ => {}
    }
    let (command, rest) = match args {
        [group, command, rest @ ..] if group == "conformance" => (command.as_str(), rest),
        _ => return Err(USAGE.into()),
    };
    let root = parse_root(rest)?;
    let spec_dir = root.join("docs/spec");
    match command {
        "list-vectors" => {
            for v in read_spec(&spec_dir).map_err(|e| e.message)? {
                println!("{}", v.id);
            }
            Ok(ExitCode::SUCCESS)
        }
        "drift" => {
            let drifts = check_tree(&spec_dir, &root.join("conformance")).map_err(|e| e.message)?;
            if drifts.is_empty() {
                println!("0 drifts");
                return Ok(ExitCode::SUCCESS);
            }
            // What explains a non-zero exit goes to stderr (#50).
            for d in &drifts {
                eprintln!("{d}");
            }
            eprintln!(
                "{} drift{}",
                drifts.len(),
                if drifts.len() == 1 { "" } else { "s" }
            );
            Ok(ExitCode::from(1))
        }
        "run" => {
            let checker = check::FrontEndChecker(check::StdDir(root.join("std")));
            let report = run_suite(&root, &checker).map_err(|e| e.message)?;
            if report.failed() == 0 {
                print!("{report}");
                Ok(ExitCode::SUCCESS)
            } else {
                // A report with a failure explains the exit (#50).
                eprint!("{report}");
                Ok(ExitCode::from(1))
            }
        }
        _ => Err(USAGE.into()),
    }
}

/// Reads `--root DIR`; the default is the current directory.
fn parse_root(args: &[String]) -> Result<PathBuf, String> {
    match args {
        [] => Ok(PathBuf::from(".")),
        [flag, dir] if flag == "--root" => Ok(PathBuf::from(dir)),
        _ => Err(USAGE.into()),
    }
}
