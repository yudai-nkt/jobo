//! `jobo run`: a program on the runtime, over scenario lines (Rule
//! 11.21), printing its outputs in the same syntax.

use std::io::Read;
use std::process::ExitCode;

use jobo_ir::builtin_constants::{CONSUMER_CONTROLS, HOST_KEYS, MODIFIERS};
use jobo_ir::{Expected, Symbols};
use jobo_scenario::{compare, observed, run_scenario};

use crate::check::{StdDir, report};

/// `jobo run <program> <inputs>`: `inputs` is a file of scenario lines,
/// or `-` for standard input. The outputs go to stdout; diagnostics and a
/// mismatch go to stderr. Exit 0 when the program ran and every
/// expectation the lines state held; 1 for errors or a mismatch.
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
    for (t, o) in &got {
        println!("{} {}", time(*t), expected(&symbols, &observed(o)));
    }
    let any_expectation = scenario.lines.iter().any(|l| !l.expect.is_empty());
    if any_expectation && let Some(m) = compare(&scenario, &got) {
        let show = |x: &Option<(u64, Expected)>| match x {
            Some((t, e)) => format!("{} {}", time(*t), expected(&symbols, e)),
            None => "nothing".into(),
        };
        eprintln!(
            "mismatch at line {}: expected {}, got {}",
            m.line + 1,
            show(&m.expected),
            show(&m.got)
        );
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

/// A timestamp as a duration literal: `30ms`, or `60500us`.
pub fn time(us: u64) -> String {
    if us.is_multiple_of(1_000) {
        format!("{}ms", us / 1_000)
    } else {
        format!("{us}us")
    }
}

/// An output in Rule 11.21's syntax: modifiers first, then host keys.
pub fn expected(symbols: &Symbols, e: &Expected) -> String {
    match e {
        Expected::Kb { mods, keys } => {
            let names: Vec<&str> = (0..8)
                .filter(|m| mods & (1 << m) != 0)
                .map(|m| MODIFIERS[m])
                .chain(keys.iter().map(|&k| HOST_KEYS[k as usize]))
                .collect();
            format!("kb{{{}}}", names.join(", "))
        }
        Expected::Cc(cs) => {
            let names: Vec<&str> = cs.iter().map(|&c| CONSUMER_CONTROLS[c as usize]).collect();
            format!("cc{{{}}}", names.join(", "))
        }
        Expected::Ind(i, on) => {
            let name = symbols
                .indicators
                .get(*i as usize)
                .map_or("?", String::as_str);
            format!("ind({name}, {})", if *on { "on" } else { "off" })
        }
        Expected::Bootloader => "bootloader".into(),
        Expected::Reset => "reset".into(),
    }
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
