//! Behaviors run on the bytecode: behavior values as a structure and
//! data (plan 2c, Task 5).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::compile;
use common::run::{Row, run};
use jobo_bytecode::{Bytecode, seal};
use jobo_interp::{Fault, Interp};
use jobo_ir::to_bytecode;
use jobo_runtime::{Input, Key, Output, Time};
use jobo_scenario::{AfterReset, Buffers, run_bytecode};

/// A keyboard of eight keys, `K0` to `K7`, then `rest`.
fn source(rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D0 = P0; D1 = P1; D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6; D7 = P7; }}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); K2 = direct(D2, active: Low); K3 = direct(D3, active: Low); K4 = direct(D4, active: Low); K5 = direct(D5, active: Low); K6 = direct(D6, active: Low); K7 = direct(D7, active: Low); }};\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
           host: usb();\n\
         }}\n\
         behavior nothing() {{ }}\n\
         behavior tapor(t: Behavior, h: Behavior) involves await, t, h {{\n\
           match await {{ release(self) => become tap t; after(100ms) => become h; }};\n\
         }}\n\
         {rest}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    )
}

/// A quick tap of key `k` at 0, and a long hold of it from 1 s.
fn tap_and_hold(k: u16) -> Vec<Row> {
    vec![
        Row::At(0, vec![Input::Press(Key(k))]),
        Row::At(10_000, vec![Input::Release(Key(k))]),
        Row::At(1_000_000, vec![Input::Press(Key(k))]),
        Row::At(1_500_000, vec![Input::Release(Key(k))]),
    ]
}

fn outputs(src: &str, k: u16) -> Vec<(Time, Output)> {
    run(&compile(src), &tap_and_hold(k))
}

#[test]
fn behavior_arguments_of_every_shape_survive_start() {
    let shapes = source(
        "type Choice = Has(Behavior) | Nothing;\n\
         type Pair = { a: Behavior, b: Behavior };\n\
         behavior opt(o: Option<Behavior>) involves o { match o { Some(b) => become b; None => (); }; }\n\
         behavior choice(e: Choice) involves e { match e { Has(b) => become b; Nothing => (); }; }\n\
         behavior pair(p: Pair) involves await, p {\n\
           match await { release(self) => become tap p.a; after(100ms) => become p.b; };\n\
         }\n\
         keymap keys {\n\
           K0 => opt(o: Some(A));\n\
           K1 => opt(o: None);\n\
           K2 => choice(e: Has(B));\n\
           K3 => choice(e: Nothing);\n\
           K4 => pair(p: Pair { a: C, b: D });\n\
           _ => nothing();\n\
         }",
    );
    // The same keys mapped directly.
    let direct =
        source("keymap keys { K0 => A; K2 => B; K4 => tapor(t: C, h: D); _ => nothing(); }");
    for k in 0..5 {
        let got = outputs(&shapes, k);
        assert_eq!(got, outputs(&direct, k), "key K{k}");
        assert_eq!(got.is_empty(), k == 1 || k == 3, "key K{k}");
    }
}

#[test]
fn a_constant_and_a_construction_agree() {
    // K0's value is a constant; K1's is built from parameters when it
    // runs.
    let src = source(
        "behavior wrap(x: Behavior, y: Behavior) involves await, x, y { become tapor(t: x, h: y); }\n\
         keymap keys { K0 => tapor(t: A, h: B); K1 => wrap(x: A, y: B); _ => nothing(); }",
    );
    let k0 = outputs(&src, 0);
    assert!(!k0.is_empty());
    assert_eq!(k0, outputs(&src, 1));
}

#[test]
fn a_small_frame_is_a_fault() {
    let ir = compile(&source(
        "keymap keys { K0 => tapor(t: A, h: B); _ => nothing(); }",
    ));
    let bytes = to_bytecode(&ir).expect("within the limits");
    let code = Bytecode::new(&bytes).unwrap();
    let mut b = Buffers::new(&code).unwrap();
    assert!(Interp::new(code, b.storage()).is_ok());
    let mut b = Buffers::new(&code).unwrap();
    b.frames.pop();
    assert_eq!(Interp::new(code, b.storage()).err(), Some(Fault::Storage));
}

#[test]
fn garbled_bytecode_never_panics_in_a_scenario() {
    let src = source("keymap keys { K0 => tapor(t: A, h: LShift); K1 => B; _ => nothing(); }");
    let ir = compile(&src);
    let (_, symbols) = common::compile_with_symbols(&src);
    let lines = "at 0 { press K0 }\n\
                 at 50 { press K1 }\n\
                 at 60 { release K1 }\n\
                 at 70 { release K0 }\n\
                 at 300 { press K0 }\n\
                 at 500 { release K0 }\n";
    let s = jobo_sema::scenario(&symbols, lines).expect("the lines resolve");
    let bytes = to_bytecode(&ir).expect("within the limits");
    assert!(run_bytecode(&bytes, &s, AfterReset::NewRun).is_ok());
    let words: Vec<u32> = bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    for i in 8..words.len() {
        for change in [1u32, 0x8000_0000, 0xFFFF_FFFF] {
            let mut w = words.clone();
            w[i] = w[i].wrapping_add(change);
            seal(&mut w);
            let b: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
            // Outputs or a fault; never a panic.
            let _ = run_bytecode(&b, &s, AfterReset::NewRun);
        }
    }
}
