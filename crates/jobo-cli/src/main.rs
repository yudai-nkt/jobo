//! The `jobo` command.

use std::process::ExitCode;

const USAGE: &str = "usage: jobo conformance <drift|list-vectors> [--root DIR]";

fn main() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}
