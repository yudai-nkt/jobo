//! `jobo run`: a program on the runtime, over a timeline (Rule 11.21),
//! printing its outputs.

use std::io::Read;
use std::process::ExitCode;

use std::collections::BTreeMap;

use jobo_ir::Expected;
use jobo_scenario::{compare, observed, run_scenario};

use crate::check::{StdDir, report};
use crate::timeline::{input_text, ms, output_text, write_timeline};

/// `jobo run <program> <inputs>`: `inputs` is a file holding a timeline,
/// or `-` for standard input. The outputs go to stdout; diagnostics and a
/// mismatch go to stderr. Exit 0 when the program ran and every
/// expectation the timeline states held; 1 for errors or a mismatch.
pub fn run_file(program: &str, inputs: &str, std_dir: &StdDir) -> Result<ExitCode, String> {
    let src = std::fs::read_to_string(program).map_err(|e| format!("{program}: {e}"))?;
    let analysis = jobo_sema::check(&src, std_dir);
    if !analysis.is_accepted() {
        // The program's diagnostics explain the exit, so they go to
        // stderr with their count; stdout carries outputs only.
        let report = report(program, src.as_bytes(), &analysis);
        for line in &report.lines {
            eprintln!("{line}");
        }
        eprintln!("{}", report.summary);
        return Ok(ExitCode::from(1));
    }
    let (Some(ir), Some(symbols)) = (analysis.ir, analysis.symbols) else {
        // An accepted program has an IR unless it has no `main`.
        return Err(format!(
            "{program}: it has no `main`, so there is nothing to run"
        ));
    };
    let lines = if inputs == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| format!("stdin: {e}"))?;
        s
    } else {
        std::fs::read_to_string(inputs).map_err(|e| format!("{inputs}: {e}"))?
    };
    let scenario = match jobo_sema::scenario(&symbols, &lines) {
        Ok(s) => s,
        Err(errors) => {
            let index = jobo_syntax::LineIndex::new(&lines);
            for e in &errors {
                let (line, col) = index.line_col(e.span.start);
                eprintln!(
                    "{inputs}:{line}:{col}: {}[{}]: {}",
                    e.severity.as_str(),
                    e.code,
                    e.message
                );
            }
            return Ok(ExitCode::from(1));
        }
    };
    let got = run_scenario(&ir, &scenario).map_err(|f| {
        format!(
            "{program}: internal error: the interpreter met ill-formed IR ({})",
            fault(f)
        )
    })?;
    // Per time, the inputs given and the outputs observed.
    let mut by_time: BTreeMap<u64, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for l in &scenario.lines {
        if let Some(i) = l.input {
            by_time
                .entry(l.at)
                .or_default()
                .0
                .push(input_text(&symbols, i));
        }
    }
    for (t, o) in &got {
        by_time
            .entry(*t)
            .or_default()
            .1
            .push(output_text(&symbols, &observed(o)));
    }
    let lines: Vec<_> = by_time.into_iter().map(|(t, (i, o))| (t, i, o)).collect();
    print!("{}", write_timeline(&lines));
    let any_expectation = scenario.lines.iter().any(|l| !l.expect.is_empty());
    if any_expectation && let Some(m) = compare(&scenario, &got) {
        let show = |x: &Option<(u64, Expected)>| match x {
            Some((t, e)) => format!("{} at {}", output_text(&symbols, e), ms(*t)),
            None => "nothing".into(),
        };
        // The `at` node the mismatch belongs to.
        let at = scenario.lines.get(m.line).map_or(0, |l| l.at);
        eprintln!(
            "mismatch at {}: expected {}, got {}",
            ms(at),
            show(&m.expected),
            show(&m.got)
        );
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

/// What an interpreter fault says about the program.
pub fn fault(f: jobo_scenario::Fault) -> &'static str {
    use jobo_scenario::Fault::*;
    match f {
        Operand => "a value of the wrong kind",
        Slot => "a local slot outside its frame",
        Callable => "a function, behavior or block that does not exist",
        NotBehavior => "the keymap gave no behavior",
        NotItem => "a claim or tap of something that is no output item",
        NoReaction => "a claim, tap, take or write outside a behavior's reaction",
        NoState => "shared state read where no state is given",
        Storage => "the interpreter's storage is too small",
        Depth => "calls nested deeper than the interpreter's limit",
        Steps => "more steps than the interpreter's limit",
        Bytecode => "ill-formed bytecode",
        TooLarge(jobo_scenario::Limit::Structures) => {
            "too large for the bytecode: more than 4096 behavior structures"
        }
        TooLarge(jobo_scenario::Limit::Depth) => {
            "too large for the bytecode: expressions nested more than 256 deep"
        }
        TooLarge(jobo_scenario::Limit::TypeNodes) => {
            "too large for the bytecode: a type of more than 4096 nodes"
        }
        TooLarge(jobo_scenario::Limit::Nesting) => {
            "too large for the interpreter: calls and expressions nested more than 1024 deep"
        }
    }
}
