//! The evaluator on bytecode: values as words (plan 2c, Task 4).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::{compile, func, program};
use jobo_bytecode::{Bytecode, Layout, seal};
use jobo_interp::{Fault, Storage};
use jobo_ir::{Value, to_bytecode};
use jobo_scenario::call;

const KEYS: &str = "keymap keys { _ => A; }";

#[test]
fn a_smaller_variant_equals_its_constant() {
    // `One(x)` is built at run time: one word of payload and one of
    // padding, which must be zero to equal the constant `One(1)`.
    let src = program(
        KEYS,
        "type E = Two(Int, Int) | One(Int);\nfn f(x: Int) -> Bool { One(x) == One(1); }",
    );
    let ir = compile(&src);
    let f = func(&src, "f");
    assert_eq!(call(&ir, f, vec![Value::Int(1)]), Ok(Value::Bool(true)));
    assert_eq!(call(&ir, f, vec![Value::Int(2)]), Ok(Value::Bool(false)));
}

#[test]
fn set_operations_are_bitwise() {
    // A and F12 lie in different words of a set of host keys.
    let src = program(
        KEYS,
        "fn u(a: Set<HostKey>, b: Set<HostKey>) -> Set<HostKey> { a | b; }\n\
         fn i(a: Set<HostKey>, b: Set<HostKey>) -> Set<HostKey> { a & b; }\n\
         fn d(a: Set<HostKey>, b: Set<HostKey>) -> Set<HostKey> { a - b; }\n\
         fn n(a: Set<HostKey>) -> Int { size(a); }\n\
         fn has(a: Set<HostKey>) -> Bool { F12 in a; }",
    );
    let ir = compile(&src);
    let hk = |name: &str| {
        let i = jobo_ir::builtin_constants::HOST_KEYS
            .iter()
            .position(|k| *k == name)
            .unwrap();
        Value::HostKey(i as u8)
    };
    let (a, f12, b) = (hk("A"), hk("F12"), hk("B"));
    let set = |vs: Vec<Value>| {
        let mut vs = vs;
        vs.sort();
        Value::Set(vs)
    };
    let x = set(vec![a.clone(), f12.clone()]);
    let y = set(vec![f12.clone(), b.clone()]);
    let f = |name| func(&src, name);
    assert_eq!(
        call(&ir, f("u"), vec![x.clone(), y.clone()]),
        Ok(set(vec![a.clone(), f12.clone(), b.clone()]))
    );
    assert_eq!(
        call(&ir, f("i"), vec![x.clone(), y.clone()]),
        Ok(set(vec![f12.clone()]))
    );
    assert_eq!(
        call(&ir, f("d"), vec![x.clone(), y.clone()]),
        Ok(set(vec![a.clone()]))
    );
    assert_eq!(call(&ir, f("n"), vec![x.clone()]), Ok(Value::Int(2)));
    assert_eq!(call(&ir, f("has"), vec![x]), Ok(Value::Bool(true)));
    assert_eq!(
        call(&ir, f("has"), vec![set(vec![a])]),
        Ok(Value::Bool(false))
    );
}

/// Calls function `f` of `bytes` with zero arguments, with a stack of
/// `stack` words and `max_depth`.
fn call_with(bytes: &[u8], f: u32, stack: usize, max_depth: u32) -> Result<Vec<u32>, Fault> {
    let code = Bytecode::new(bytes).map_err(|_| Fault::Bytecode)?;
    let mut layouts = vec![Layout::default(); code.types_len() as usize];
    let mut stack = vec![0; stack];
    let mut storage = Storage {
        frames: &mut [],
        slots: &mut [],
        stack: &mut stack,
        layouts: &mut layouts,
        max_depth,
        max_steps: 1 << 20,
    };
    let function = code.function(f).ok_or(Fault::Bytecode)?;
    // Each parameter's words, zero; and room for any result.
    let mut l = vec![Layout::default(); code.types_len() as usize];
    code.layouts(&mut l).ok_or(Fault::Bytecode)?;
    let words = |t: u32| l.get(t as usize).map_or(0, |x| x.words) as usize;
    let args: usize = function
        .local_types
        .take(function.params as usize)
        .map(words)
        .sum();
    let mut out = vec![0; words(function.result)];
    jobo_interp::call(&code, &mut storage, f, &vec![0; args], &mut out)?;
    Ok(out)
}

#[test]
fn small_storage_is_a_fault() {
    let src = program(
        KEYS,
        "fn g(x: Int) -> Int { x + 1; }\nfn f() -> Int { g(x: g(x: 1)) + 2; }",
    );
    let ir = compile(&src);
    let bytes = to_bytecode(&ir).expect("within the limits");
    let f = func(&src, "f");
    assert_eq!(call_with(&bytes, f, 4096, 256), Ok(vec![5]));
    assert_eq!(call_with(&bytes, f, 2, 256), Err(Fault::Storage));
    assert_eq!(call_with(&bytes, f, 4096, 1), Err(Fault::Depth));
}

#[test]
fn garbled_bytecode_never_panics_when_called() {
    let src = program(
        KEYS,
        "type E = Two(Int, Int) | One(Int);\n\
         type R = { n: Int, b: Bool };\n\
         fn g(x: Int) -> Int { x * 3 - 1; }\n\
         fn f(x: Int, e: E) -> Int {\n\
           let r = R { n: g(x: x), b: x > 2 };\n\
           match e { Two(a, b) if r.b => a + b; One(c) => c; _ => r.n; };\n\
         }\n\
         fn s(a: Set<HostKey>) -> Bool { size(a | #{A}) > 1 && !(B in a); }",
    );
    let ir = compile(&src);
    let bytes = to_bytecode(&ir).expect("within the limits");
    let words: Vec<u32> = bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let functions = ir.functions.len() as u32;
    for i in 8..words.len() {
        for change in [1u32, 0x8000_0000, 0xFFFF_FFFF] {
            let mut w = words.clone();
            w[i] = w[i].wrapping_add(change);
            seal(&mut w);
            let b: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
            for f in 0..functions {
                // A result or a fault; never a panic.
                let _ = call_with(&b, f, 4096, 256);
            }
        }
    }
}

/// A behavior without parameters, made with the stack ending right after
/// its data: packing must not write past the stack (plan 3, Task 3).
#[test]
fn packing_at_the_end_of_the_stack_is_a_fault() {
    let src = program(
        "keymap keys { K0 => none(); _ => wide(a: A, b: B); }",
        "behavior none() { match await { release(self) => (); }; }\n\
         behavior wide(a: Behavior, b: Behavior) { become none(); }",
    );
    let ir = compile(&src);
    let bytes = to_bytecode(&ir).expect("within the limits");
    let code = Bytecode::new(&bytes).unwrap();
    let keymap = code.info().unwrap().keymap;
    // Every stack too small for the keymap is a fault, never a panic;
    // the program's bound is enough.
    let enough = jobo_ir::bounds(&ir).unwrap().stack as usize;
    for stack in 0..enough {
        let _ = call_with(&bytes, keymap, stack, 256);
    }
    assert!(call_with(&bytes, keymap, enough, 256).is_ok());
}
