//! Lowered programs written as bytecode read back unchanged (plan 2b,
//! Tasks 3 and 4).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use jobo_bytecode::Bytecode;
use jobo_ir::{from_bytecode, to_bytecode};
use jobo_sema::{Modules, check};

fn lowered(path: &str) -> jobo_ir::Program {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
    let src = std::fs::read_to_string(root.join(path)).unwrap();
    let a = check(&src, &Modules(common::STD));
    assert!(a.is_accepted(), "{path} is accepted");
    a.ir.unwrap()
}

#[test]
fn a_tap_hold_round_trips() {
    let ir = lowered("ch07/tv-7-64.jobo");
    assert!(!ir.behaviors.is_empty());
    let bytes = to_bytecode(&ir);
    assert_eq!(from_bytecode(&Bytecode::new(&bytes).unwrap()), Some(ir));
}
