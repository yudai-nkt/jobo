//! Calling one function of a program through its bytecode, as a test's
//! assertion is evaluated (Rule 6.12).

use jobo_bytecode::{Bytecode, Layout};
use jobo_interp::{Fault, Sizes, Storage};
use jobo_ir::{Program, Value, to_bytecode};

/// The most expressions one call or reaction evaluates: only damaged
/// bytecode reaches it (plan 2c), so it is not computed.
pub(crate) const MAX_STEPS: u32 = 1 << 26;

/// Calls function `func` of `program` with `args`: the program is
/// encoded, and the bytecode run, as on a keyboard.
pub fn call(program: &Program, func: u32, args: Vec<Value>) -> Result<Value, Fault> {
    let f = program
        .functions
        .get(func as usize)
        .ok_or(Fault::Callable)?;
    // A type outside the table is ill-formed IR, which the encoder and
    // the layouts could not hold.
    let known = |t: &u32| (*t as usize) < program.types.len();
    if !f.local_types.iter().all(known) || !known(&f.result) {
        return Err(Fault::Bytecode);
    }
    let mut words = Vec::new();
    for (a, t) in args.iter().zip(&f.local_types) {
        program.encode(a, *t, &mut words);
    }
    let bytes = to_bytecode(program).map_err(Fault::TooLarge)?;
    let code = Bytecode::new(&bytes).map_err(|_| Fault::Bytecode)?;
    let mut layouts = vec![Layout::default(); code.types_len() as usize];
    let sizes = Sizes::of(&code, &mut layouts).ok_or(Fault::Bytecode)?;
    let mut stack = vec![0; sizes.stack as usize];
    let mut storage = Storage {
        frames: &mut [],
        slots: &mut [],
        stack: &mut stack,
        layouts: &mut layouts,
        max_depth: sizes.depth,
        max_steps: MAX_STEPS,
    };
    let mut out = vec![0; program.words(f.result) as usize];
    jobo_interp::call(&code, &mut storage, func, &words, &mut out)?;
    program.decode(&out, f.result).ok_or(Fault::Bytecode)
}
