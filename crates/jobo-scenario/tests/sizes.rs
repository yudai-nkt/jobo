//! Runs sized from the program's bounds (plan 3): with exactly the
//! stack and nesting `jobo_ir::bounds` gives, the interpreter does not
//! fault.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::{compile, program};
use jobo_bytecode::Bytecode;
use jobo_ir::{bounds, to_bytecode};
use jobo_runtime::{Input, Key, Time};
use jobo_scenario::Buffers;

/// Runs `ir` over `rows` of a press or release of key 0, with the stack
/// and nesting of its bounds; the interpreter's fault, if any.
fn run_at_bounds(ir: &jobo_ir::Program, rows: &[(Time, Input)]) -> Option<jobo_scenario::Fault> {
    let b = bounds(ir).expect("bounded");
    let bytes = to_bytecode(ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    let mut buffers = Buffers::new(&code).expect("the storage is sized");
    buffers.stack.truncate(b.stack as usize);
    buffers.max_depth = b.depth;
    let (mut rt, mut interp) = buffers.run(code).expect("the interpreter starts");
    for (t, input) in rows {
        rt.process(*t, &mut [*input], &mut interp, &mut |_, _| {});
    }
    interp.fault()
}

#[test]
fn the_stack_of_a_nested_construction_suffices() {
    let src = program(
        "keymap keys { K0 => start(); _ => A; }",
        "behavior inner(y: Behavior) { match await { release(self) => become tap y; }; }\n\
         behavior outer(x: Behavior, n: Int) { match await { release(self) => become x; }; }\n\
         behavior start() { become outer(x: inner(y: outer(x: A, n: 2)), n: 1); }",
    );
    let ir = compile(&src);
    let rows = [(0, Input::Press(Key(0))), (10_000, Input::Release(Key(0)))];
    assert_eq!(run_at_bounds(&ir, &rows), None);
}

#[test]
fn depth_follows_calls() {
    let src = program(
        "keymap keys { K0 => deep(); _ => A; }",
        "fn g(x: Int) -> Int { ((x + 1) * 2) - 1; }\n\
         fn f(x: Int) -> Int { g(x: g(x: x + 1) + 1) + 1; }\n\
         state n: Int = 0;\n\
         behavior deep() { n := f(x: n); match await { release(self) => (); }; }",
    );
    let ir = compile(&src);
    let b = bounds(&ir).expect("bounded");
    // `f`'s call, `g`'s call inside its argument, and their bodies.
    assert!(b.depth >= 8, "{b:?}");
    let rows = [(0, Input::Press(Key(0))), (10_000, Input::Release(Key(0)))];
    assert_eq!(run_at_bounds(&ir, &rows), None);
}
