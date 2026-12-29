//! Every accepted conformance program runs its behaviors without a
//! fault: each key is pressed and released, each encoder stepped both
//! ways (plan 6, final review).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use jobo_bytecode::Bytecode;
use jobo_ir::{from_bytecode, to_bytecode};
use jobo_scenario::run_scenario;
use jobo_sema::{Modules, check};

#[test]
fn accepted_programs_run_without_a_fault() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../conformance");
    let mut ran = 0;
    let mut failed = Vec::new();
    let mut chapters: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    chapters.sort();
    for chapter in chapters {
        let mut files: Vec<_> = std::fs::read_dir(&chapter)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "jobo"))
            .collect();
        files.sort();
        for file in files {
            let src = std::fs::read_to_string(&file).unwrap();
            let a = check(&src, &Modules(common::STD));
            if !a.is_accepted() {
                continue;
            }
            let (Some(ir), Some(symbols)) = (a.ir, a.symbols) else {
                continue;
            };
            // Every lowered program is completely typed (plan 2a).
            if let Err(e) = jobo_ir::validate(&ir) {
                let name = match e.place {
                    jobo_ir::Place::Function(i) => symbols.functions[i as usize].clone(),
                    jobo_ir::Place::Behavior(i) => symbols.behaviors[i as usize].clone(),
                    jobo_ir::Place::Binding(i) => format!("binding {i}"),
                    jobo_ir::Place::Structure(i) => format!("structure {i}"),
                };
                failed.push(format!("{}: {name}: {:?}", file.display(), e.problem));
                continue;
            }
            // Every lowered program reads back unchanged from its
            // bytecode (plan 2b), as does each test blocks' program.
            let round_trips = |p: &jobo_ir::Program| {
                let bytes = to_bytecode(p).expect("within the limits");
                Bytecode::new(&bytes)
                    .ok()
                    .and_then(|c| from_bytecode(&c))
                    .as_ref()
                    == Some(p)
            };
            // The format crate lays out every type as the IR does.
            let bytes = to_bytecode(&ir).expect("within the limits");
            let code = Bytecode::new(&bytes).unwrap();
            let mut layouts = vec![jobo_bytecode::Layout::default(); ir.types.len()];
            if code.layouts(&mut layouts).is_none()
                || (0..ir.types.len()).any(|t| layouts[t].words != ir.words(t as u32))
            {
                failed.push(format!("{}: layouts", file.display()));
                continue;
            }
            if !round_trips(&ir) {
                failed.push(format!("{}: bytecode", file.display()));
                continue;
            }
            if let Some(tests) = &a.tests
                && !round_trips(&tests.program)
            {
                failed.push(format!("{}: test blocks' bytecode", file.display()));
                continue;
            }
            let mut lines = String::new();
            let mut t = 0;
            for k in &symbols.keys {
                lines.push_str(&format!(
                    "at {t} {{ press {k} }}\nat {} {{ release {k} }}\n",
                    t + 10
                ));
                t += 20;
            }
            for e in &symbols.encoders {
                lines.push_str(&format!(
                    "at {t} {{ step {e} cw }}\nat {} {{ step {e} ccw }}\n",
                    t + 10
                ));
                t += 20;
            }
            let s = jobo_sema::scenario(&symbols, &lines).expect("the lines resolve");
            ran += 1;
            if let Err(f) = run_scenario(&ir, &s) {
                failed.push(format!("{}: {f:?}", file.display()));
            }
        }
    }
    assert!(ran > 30, "only {ran} programs ran");
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn builtin_cardinalities_agree() {
    use jobo_ir::builtin_constants as b;
    assert_eq!(jobo_bytecode::HOST_KEYS as usize, b::HOST_KEYS.len());
    assert_eq!(jobo_bytecode::MODIFIERS as usize, b::MODIFIERS.len());
    assert_eq!(
        jobo_bytecode::CONSUMER_CONTROLS as usize,
        b::CONSUMER_CONTROLS.len()
    );
    assert_eq!(jobo_bytecode::HOST_LEDS as usize, b::HOST_LEDS.len());
}
