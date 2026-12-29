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

#[test]
fn buffers_are_exactly_the_sizes() {
    let src = program(
        "keymap keys { K0 => two(); _ => A; }",
        "state n: Int = 0;\n\
         state m: Set<Modifier> = #{};\n\
         behavior two() { claim A; claim B; match await { release(self) => (); }; }",
    );
    let ir = compile(&src);
    let bytes = to_bytecode(&ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    let mut layouts = vec![jobo_bytecode::Layout::default(); code.types_len() as usize];
    let s = jobo_interp::Sizes::of(&code, &mut layouts).expect("sized");
    let b = Buffers::new(&code).expect("the storage is sized");
    // Four keys and one encoder: six input sources.
    assert_eq!(s.activations, 6);
    assert_eq!(s.claims, 6 * 3);
    assert_eq!(
        s.deferred,
        jobo_runtime::deferred_slots(16, ir.handovers, 6).unwrap()
    );
    assert_eq!(s.scoped, 6 * 2 * 2);
    let lens = [
        b.acts.len(),
        b.claims.len(),
        b.deferred.len(),
        b.scoped.len(),
        b.values.len(),
        b.frames.len(),
        b.slots.len(),
        b.stack.len(),
        b.layouts.len(),
    ];
    let sizes = [
        s.activations,
        s.claims,
        s.deferred,
        s.scoped,
        s.values,
        s.activations * s.frame_words,
        s.activations,
        s.stack,
        s.types,
    ];
    assert_eq!(lens, sizes.map(|x| x as usize));
    assert_eq!(b.max_depth, s.depth);
}

/// Two keys under a behavior that defers and gives up by tapping one that
/// defers in turn: the deferred events are replayed through two chains
/// of `become tap`, with a capacity of 2.
#[test]
fn replays_through_two_tap_chains_fit() {
    let src = program(
        "keymap keys { K0 => first(); K1 => first(); _ => A; }",
        "behavior first() {\n\
           match await deferring {\n\
             release(self) => become tap second();\n\
             full          => become tap second();\n\
             after(50ms)   => become tap second();\n\
           };\n\
         }\n\
         behavior second() {\n\
           match await deferring {\n\
             release(self) => become tap B;\n\
             full          => become tap B;\n\
             after(50ms)   => become tap B;\n\
           };\n\
         }",
    )
    .replace(
        "main = Firmware { hardware: Pad, keymap: keys };",
        "main = Firmware { hardware: Pad, keymap: keys, deferral_capacity: 2 };",
    );
    let ir = compile(&src);
    assert!(ir.handovers >= 2, "{}", ir.handovers);
    let k = |i| Key(i);
    let rows = [
        (0, Input::Press(k(0))),
        (5, Input::Press(k(1))),
        (6, Input::Press(k(2))),
        (7, Input::Release(k(2))),
        (8, Input::Release(k(1))),
        (9, Input::Release(k(0))),
        (200_000, Input::Press(k(3))),
    ];
    let bytes = to_bytecode(&ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    let mut buffers = Buffers::new(&code).expect("the storage is sized");
    let (mut rt, mut interp) = buffers.run(code).expect("the interpreter starts");
    for (t, input) in rows {
        rt.process(t, &mut [input], &mut interp, &mut |_, _| {});
    }
    assert_eq!(interp.fault(), None);
}

/// A chain's first hand-over can come from past a taken press, which the
/// paths from a behavior's start do not count (final review of plan 3):
/// the deferred slots must still suffice.
#[test]
fn a_hand_over_after_a_taken_press_counts() {
    let src = program(
        "keymap keys { K0 => hx(); K2 => hz(); _ => A; }",
        "behavior hx() {\n\
           match await { press(K1) => take; };\n\
           match await deferring {\n\
             full => become tap A;\n\
             after(50ms) => become tap A;\n\
           };\n\
         }\n\
         behavior hz() {\n\
           match await { press(K3) => take; };\n\
           match await { release(K0) => become tap w(); };\n\
         }\n\
         behavior w() {\n\
           match await deferring {\n\
             full => ();\n\
             after(50ms) => ();\n\
           };\n\
         }",
    )
    .replace(
        "main = Firmware { hardware: Pad, keymap: keys };",
        "main = Firmware { hardware: Pad, keymap: keys, deferral_capacity: 2 };",
    );
    let ir = compile(&src);
    let k = |i| Key(i);
    let rows = [
        (0, Input::Press(k(0))),
        (1, Input::Press(k(2))),
        (2, Input::Press(k(3))),
        (3, Input::Press(k(1))),
        (4, Input::Release(k(1))),
        (5, Input::Release(k(3))),
        (200_000, Input::Release(k(2))),
    ];
    let bytes = to_bytecode(&ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    let mut buffers = Buffers::new(&code).expect("the storage is sized");
    let (mut rt, mut interp) = buffers.run(code).expect("the interpreter starts");
    for (t, input) in rows {
        rt.process(t, &mut [input], &mut interp, &mut |_, _| {});
    }
    assert_eq!(interp.fault(), None);
}
