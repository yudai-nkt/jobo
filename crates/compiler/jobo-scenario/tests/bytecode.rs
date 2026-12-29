//! Lowered programs written as bytecode read back unchanged (plan 2b,
//! Tasks 3 and 4).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use jobo_bytecode::Bytecode;
use jobo_ir::{from_bytecode, to_bytecode};
use jobo_sema::{Modules, check};

fn lowered(path: &str) -> jobo_ir::Program {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../conformance");
    let src = std::fs::read_to_string(root.join(path)).unwrap();
    let a = check(&src, &Modules(common::STD));
    assert!(a.is_accepted(), "{path} is accepted");
    a.ir.unwrap()
}

#[test]
fn a_tap_hold_round_trips() {
    let ir = lowered("ch07/tv-7-64.jobo");
    assert!(!ir.behaviors.is_empty());
    let bytes = to_bytecode(&ir).expect("within the limits");
    assert_eq!(from_bytecode(&Bytecode::new(&bytes).unwrap()), Some(ir));
}

/// Every word past the header changed in turn, the checksum made to
/// match again: reading never panics, whatever it gives.
#[test]
fn garbled_bytecode_does_not_panic() {
    let mut changed = 0;
    for path in [
        "ch05/tv-5-01.jobo",
        "ch07/tv-7-64.jobo",
        "ch08/tv-8-19.jobo",
    ] {
        let bytes = to_bytecode(&lowered(path)).expect("within the limits");
        let words: Vec<u32> = bytes
            .chunks(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        for i in jobo_bytecode::HEADER as usize..words.len() {
            for value in [
                (i as u32).wrapping_mul(2_654_435_761),
                0,
                1,
                i as u32 - 1,
                jobo_bytecode::NONE,
            ] {
                let mut w = words.clone();
                w[i] = value;
                jobo_bytecode::seal(&mut w);
                let b: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
                if let Ok(code) = Bytecode::new(&b) {
                    let _ = from_bytecode(&code);
                    changed += 1;
                }
            }
        }
    }
    assert!(changed > 100, "only {changed} bytecodes opened");
}

/// `Key(K1)` on a source, in a program with no other `PhysicalKey`
/// value: the value pattern carries its own type (final review).
#[test]
fn a_key_pattern_on_a_source_round_trips() {
    let src = common::program(
        "keymap keys { K0 => b(r: A); _ => A; }",
        "behavior b(r: Behavior) involves await, r {\n\
           match await deferring {\n\
             press(other Key(K1)) => become r;\n\
             after(30ms) | full   => become r;\n\
           };\n\
         }",
    );
    let a = check(&src, &Modules(common::STD));
    assert!(a.is_accepted(), "{:?}", a.semantic);
    let ir = a.ir.unwrap();
    assert_eq!(jobo_ir::validate(&ir), Ok(()));
    let bytes = to_bytecode(&ir).expect("within the limits");
    assert_eq!(from_bytecode(&Bytecode::new(&bytes).unwrap()), Some(ir));
}
