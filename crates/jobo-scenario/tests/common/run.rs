//! Running a test program on the runtime, through its bytecode.
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_bytecode::Bytecode;
use jobo_ir::to_bytecode;
use jobo_runtime::{Input, Output, Time};
use jobo_scenario::Buffers;

/// A row: inputs at a time, or an advance to a time.
pub enum Row {
    At(Time, Vec<Input>),
    Advance(Time),
}

/// Runs `ir` over `rows`; gives the outputs. A fault fails the test.
pub fn run(ir: &jobo_ir::Program, rows: &[Row]) -> Vec<(Time, Output)> {
    let bytes = to_bytecode(ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    let mut buffers = Buffers::new(&code).expect("the storage is sized");
    let (mut rt, mut interp) = buffers.run(code).expect("the interpreter starts");
    let mut got = Vec::new();
    for row in rows {
        let out = &mut |t, o| got.push((t, o));
        match row {
            Row::At(t, batch) => rt.process(*t, &mut batch.clone(), &mut interp, out),
            Row::Advance(t) => rt.advance(*t, &mut interp, out),
        }
    }
    assert_eq!(interp.fault(), None);
    got
}
