//! The burst the compiler writes into the bytecode bounds the report
//! changes a run commits at one timestamp (Rule 7.23; plan 5a, Task 3).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::run::{Row, run};
use common::{compile, program};
use jobo_bytecode::Bytecode;
use jobo_ir::to_bytecode;
use jobo_runtime::{Input, Key, Output, Time};
use jobo_scenario::largest_burst;

const MS: Time = 1000;

/// The burst written into `ir`'s bytecode.
fn burst(ir: &jobo_ir::Program) -> u32 {
    let bytes = to_bytecode(ir).expect("within the limits");
    let code = Bytecode::new(&bytes).expect("the bytecode opens");
    code.info().expect("Info reads").burst
}

/// Runs `src` over `rows`, and checks that what it commits at each
/// timestamp fits the burst; gives the outputs.
fn fits(src: &str, rows: &[Row]) -> Vec<(Time, Output)> {
    let ir = compile(src);
    let got = run(&ir, rows);
    let (most, bound) = (largest_burst(&got), burst(&ir));
    assert!(most > 0);
    assert!(
        most <= bound,
        "{most} report changes at once, the burst is {bound}"
    );
    got
}

fn press(k: u16) -> Input {
    Input::Press(Key(k))
}

#[test]
fn largest_burst_counts_report_changes_at_one_time() {
    use jobo_runtime::{ConsumerReport, KeyboardReport};
    let kb = Output::Keyboard(KeyboardReport::default());
    let cc = Output::Consumer(ConsumerReport(1));
    let ind = Output::Indicator { index: 0, on: true };
    let got = [(0, kb), (0, cc), (0, ind), (5, kb), (5, kb), (5, kb)];
    assert_eq!(largest_burst(&got), 3);
    assert_eq!(largest_burst(&[(0, ind)]), 0);
}

#[test]
fn tv_4_44_word_fits_the_burst() {
    let src = program(
        "keymap keys { K0 => word(); _ => A; }",
        "behavior word() { tap H; tap E; tap L; tap L; tap O; }",
    );
    let got = fits(&src, &[Row::At(0, vec![press(0)]), Row::Advance(20 * MS)]);
    assert_eq!(got.len(), 10);
}

#[test]
fn tap_chains_fit_the_burst() {
    // Every key hands over twice by `become tap`, the last time to an
    // output item; all are pressed at one timestamp.
    let src = program(
        "keymap keys { E0.cw => A; E0.ccw => A; _ => a(); }",
        "behavior a() { become tap b(); }\n\
         behavior b() { tap C; become tap D; }",
    );
    fits(
        &src,
        &[
            Row::At(0, (0..4).map(press).collect()),
            Row::Advance(20 * MS),
        ],
    );
}

#[test]
fn a_caught_up_chain_fits_the_burst() {
    // K1's taps wait behind K0's pending tap-hold, then catch up when K0
    // is released at 100 ms: its timers are overdue and fire at once.
    let src = "import std.tap_hold.{tap_or_hold, by_term};\n".to_string()
        + &program(
            "keymap keys { K0 => tap_or_hold(tap: A, hold: LShift, term: 500ms, decide: by_term); K1 => seq(); _ => A; }",
            "behavior seq() {\n\
           tap B; match await { after(10ms) => (); };\n\
           tap C; match await { after(10ms) => (); };\n\
           tap D;\n\
         }",
        );
    let got = fits(
        &src,
        &[
            Row::At(0, vec![press(0)]),
            Row::At(MS, vec![press(1)]),
            Row::At(100 * MS, vec![Input::Release(Key(0))]),
            Row::Advance(200 * MS),
        ],
    );
    let at_100 = got.iter().filter(|(t, _)| *t == 100 * MS).count();
    assert!(at_100 >= 6, "{got:?}");
}

#[test]
fn combo_presses_fit_the_burst() {
    // TV 9.34's combo, both keys pressed at one timestamp.
    let src = program(
        "keymap keys { K0 => combo(#{K0, K1}, Escape, 30ms, otherwise: A); K1 => combo(#{K0, K1}, Escape, 30ms, otherwise: B); _ => A; }",
        "behavior combo(keys ks: Set<PhysicalKey>, result x: Output, window w: Duration,\n\
                        otherwise o: Behavior) involves await, claim, o {\n\
           var rest = match self { Key(k) => ks - #{k}; _ => ks; };\n\
           loop {\n\
             match await deferring {\n\
               press(other Key(k)) if k in rest => {\n\
                 rest := rest - #{k};\n\
                 if rest == #{} { become absorb(ks, x); };\n\
               };\n\
               press(other _) | release(self) | release(deferred _) | after(w) | full => become o;\n\
             };\n\
           };\n\
         }\n\
         behavior absorb(keys ks: Set<PhysicalKey>, result x: Output) involves await, claim {\n\
           var rest = match self { Key(k) => ks - #{k}; _ => ks; };\n\
           while rest != #{} {\n\
             match await { press(other Key(k)) if k in rest => { take; rest := rest - #{k}; }; };\n\
           };\n\
           claim x;\n\
           match await {\n\
             release(self)                    => ();\n\
             release(other Key(k)) if k in ks => ();\n\
           };\n\
         }",
    );
    fits(
        &src,
        &[
            Row::At(0, vec![press(0), press(1)]),
            Row::At(
                50 * MS,
                vec![Input::Release(Key(0)), Input::Release(Key(1))],
            ),
            Row::Advance(100 * MS),
        ],
    );
}
