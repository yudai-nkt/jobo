//! Damaged bytecode never makes the interpreter panic: every word of a
//! program's bytecode is changed in turn, the bytecode resealed, and
//! the result run, as scenarios and as calls with small stacks (plan 2c,
//! final review). A panic fails the test.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::compile;
use jobo_bytecode::{Bytecode, Layout, seal};
use jobo_interp::Storage;
use jobo_ir::to_bytecode;
use jobo_runtime::{Input, Key};
use jobo_scenario::Buffers;

/// A keyboard of eight keys, then `rest`.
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
         {rest}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    )
}

const PROG: &str = "
state layer: Set<HostKey> = #{};
state count: Int = 0;
type Choice = Has(Behavior) | Num(Int, Int);
type Pair = { a: Behavior, b: Behavior };
behavior nothing() { }
behavior tapor(t: Behavior, h: Behavior) involves await, t, h {
  match await { release(self) => become tap t; after(100ms) => become h; };
}
behavior opt(o: Option<Behavior>) involves o { match o { Some(b) => become b; None => (); }; }
behavior choice(e: Choice) involves e { match e { Has(b) => become b; Num(x, y) => (); }; }
behavior pair(p: Pair) involves await, p {
  match await { release(self) => become tap p.a; after(100ms) => become p.b; };
}
behavior build(x: Behavior, y: Behavior) involves reads, writes, await, x, y {
  count := count + 1;
  scoped layer |= #{A};
  if count > 1 { become opt(o: Some(x)); } else { become pair(p: Pair { a: x, b: y }); };
}
behavior build2(x: Behavior) involves x { become choice(e: Has(x)); }
fn tally() -> Int { var n = 0; for k in #{A, Home} { if k in layer { n := n + 1; }; }; n; }
keymap keys {
  K0 => opt(o: Some(A));
  K1 => opt(o: None);
  K2 => choice(e: Has(B));
  K3 => choice(e: Num(1, 2));
  K4 => pair(p: Pair { a: C, b: D });
  K5 => build(x: E, y: F);
  K6 => build2(x: G);
  _ => tapor(t: H, h: I);
}
";

fn run_rows(bytes: &[u8]) {
    let Ok(code) = Bytecode::new(bytes) else {
        return;
    };
    let Ok(mut buffers) = Buffers::new(&code) else {
        return;
    };
    let indicators = code.info().map(|i| i.indicators).unwrap_or(0);
    let code_keys = code.info().map(|i| i.keys).unwrap_or(0);
    let Buffers {
        acts,
        claims,
        deferred,
        offsets,
        initial,
        base,
        scoped,
        values,
        frames,
        slots,
        stack,
        layouts,
        capacity,
        ..
    } = &mut buffers;
    // A small step limit keeps a loop without end in damaged bytecode
    // quick.
    let storage = Storage {
        frames,
        slots,
        stack,
        layouts,
        max_depth: 256,
        max_steps: 1 << 14,
    };
    let Ok(mut interp) = jobo_interp::Interp::new(code, storage) else {
        return;
    };
    let state = jobo_runtime::State::new(offsets, initial, base, scoped, values);
    let mut rt = jobo_runtime::Runtime::new(indicators, acts, claims, deferred, *capacity, state);
    let mut t = 0u64;
    // Only the keys the bytecode has: a keyboard scans no other, and the
    // runtime trusts its caller for the sources it gives (Rule 5.14).
    let keys = code_keys.min(8);
    for k in 0..keys {
        for (dt, inp) in [
            (0u64, Input::Press(Key(k))),
            (10_000, Input::Release(Key(k))),
            (10_000, Input::Press(Key(k))),
            (300_000, Input::Release(Key(k))),
        ] {
            t += dt;
            rt.process(t, &mut [inp], &mut interp, &mut |_, _| {});
        }
        t += 1_000_000;
        rt.advance(t, &mut interp, &mut |_, _| {});
    }
}

fn call_small(bytes: &[u8], stack: usize) {
    let Ok(code) = Bytecode::new(bytes) else {
        return;
    };
    let mut layouts = vec![Layout::default(); code.types_len() as usize];
    let mut l = vec![Layout::default(); code.types_len() as usize];
    if code.layouts(&mut l).is_none() {
        return;
    }
    for f in 0..code.functions_len() {
        let Some(function) = code.function(f) else {
            continue;
        };
        let words = |t: u32| l.get(t as usize).map_or(0, |x| x.words) as usize;
        let args: usize = function
            .local_types
            .take(function.params as usize)
            .map(words)
            .sum();
        if args > 1 << 16 {
            continue;
        }
        let mut out = vec![0; words(function.result).min(1 << 16)];
        let mut st = vec![0; stack];
        let mut storage = Storage {
            frames: &mut [],
            slots: &mut [],
            stack: &mut st,
            layouts: &mut layouts,
            max_depth: 64,
            max_steps: 1 << 14,
        };
        let _ = jobo_interp::call(&code, &mut storage, f, &vec![0; args], &mut out);
    }
}

#[test]
fn damaged_bytecode_never_panics() {
    let bytes = to_bytecode(&compile(&source(PROG))).expect("within the limits");
    run_rows(&bytes);
    let words: Vec<u32> = bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    for i in 8..words.len() {
        for change in [1u32, 2, 0x10, 0x8000_0000, 0xFFFF_FFFF] {
            let mut w = words.clone();
            w[i] = w[i].wrapping_add(change);
            seal(&mut w);
            let b: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
            run_rows(&b);
            for stack in [0usize, 2, 5, 4096] {
                call_small(&b, stack);
            }
        }
    }
}

/// A depth in the Info section past the interpreter's limit is refused,
/// so damaged bytecode cannot nest the interpreter until the native
/// stack overflows (final review of plan 3).
#[test]
fn a_depth_past_the_limit_is_refused() {
    let bytes = to_bytecode(&compile(&source(PROG))).expect("within the limits");
    let mut words: Vec<u32> = bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    // Info is the first section; its depth is its eleventh word.
    let info = words[8] as usize;
    words[info + 10] = jobo_bytecode::MAX_NESTING + 1;
    seal(&mut words);
    let b: Vec<u8> = words.iter().flat_map(|x| x.to_le_bytes()).collect();
    let code = Bytecode::new(&b).unwrap();
    let mut layouts = vec![Layout::default(); code.types_len() as usize];
    assert_eq!(jobo_interp::Sizes::of(&code, &mut layouts), None);
}
