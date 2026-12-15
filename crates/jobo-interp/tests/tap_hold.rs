//! The standard library's tap-hold, run (plan 3d): types and functions
//! of `std.tap_hold` and `std.behaviors` used from the entry module.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::STD;
use common::run::{Row, run};
use jobo_runtime::{Input, Key, KeyboardReport, Output, Time};
use jobo_sema::Modules;

const MS: Time = 1_000;
const A: u8 = 0;
const B: u8 = 1;
const ESCAPE: u8 = 37;
const CAPS_LOCK: u8 = 53;
const LSHIFT: u8 = 1 << 1;

const IMPORTS: &str = "import std.tap_hold.{tap_or_hold, by_term, hold_on_other_press, Observation, Verdict};\n\
    import std.behaviors.{linger, noop};\n";

/// A keyboard of keys K0–K3 with `imports`, `rest` and `keymap`.
fn program(imports: &str, rest: &str, keymap: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         {imports}\
         board Bd {{ mcu: mcu.Virtual; pins {{ D0 = P0; D1 = P1; D2 = P2; D3 = P3; }}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); K2 = direct(D2, active: Low); K3 = direct(D3, active: Low); }};\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
           host: usb();\n\
         }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n\
         {rest}\n\
         keymap keys {{ {keymap} K1 => B; _ => C; }}\n"
    )
}

fn compile(src: &str, modules: &[(&str, &str)]) -> jobo_ir::Program {
    let a = jobo_sema::check(src, &Modules(modules));
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    a.ir.expect("an accepted entry module has an IR")
}

fn kb(mods: u8, keys: &[u8]) -> Output {
    let mut r = KeyboardReport {
        mods,
        ..KeyboardReport::default()
    };
    for &k in keys {
        r.keys[k as usize / 64] |= 1 << (k % 64);
    }
    Output::Keyboard(r)
}

fn p(n: u16) -> Input {
    Input::Press(Key(n))
}

fn r(n: u16) -> Input {
    Input::Release(Key(n))
}

/// The outputs of `keymap` (with `rest`) over `inputs`, the times in
/// milliseconds; `until` is a last row without input.
fn outputs(
    rest: &str,
    keymap: &str,
    inputs: &[(Time, Input)],
    until: Option<Time>,
) -> Vec<(Time, Output)> {
    let ir = compile(&program(IMPORTS, rest, keymap), STD);
    let mut rows: Vec<Row> = inputs
        .iter()
        .map(|(t, i)| Row::At(t * MS, vec![*i]))
        .collect();
    // A row without input at `until`, as a `(timer)` row of a vector.
    if let Some(t) = until {
        rows.push(Row::At(t * MS, Vec::new()));
    }
    run(&ir, &rows)
}

fn th(decide: &str) -> String {
    format!("K0 => tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: {decide});")
}

#[test]
fn a_tap() {
    // TV 9.7.
    let got = outputs("", &th("by_term"), &[(0, p(0)), (100, r(0))], None);
    assert_eq!(got, vec![(100 * MS, kb(0, &[A])), (100 * MS, kb(0, &[]))]);
}

#[test]
fn a_hold_on_another_press() {
    // TV 9.10.
    let got = outputs(
        "",
        &th("hold_on_other_press"),
        &[(0, p(0)), (50, p(1)), (80, r(1)), (120, r(0))],
        None,
    );
    assert_eq!(
        got,
        vec![
            (50 * MS, kb(LSHIFT, &[])),
            (50 * MS, kb(LSHIFT, &[B])),
            (80 * MS, kb(LSHIFT, &[])),
            (120 * MS, kb(0, &[])),
        ]
    );
}

#[test]
fn a_verdict_from_the_entry_is_the_librarys() {
    // Review Focus 3 of plan 3d, with TV 9.16: `always_hold` returns the
    // entry module's `Held`, which `tap_or_hold` compares with its own.
    let rest = "fn always_hold(me: InputSource, o: Observation) -> Verdict {\n\
          match o { SelfReleased | TermEnded => Held; _ => Undecided; };\n\
        }\n";
    let got = outputs(
        rest,
        &th("always_hold"),
        &[(0, p(0)), (20, p(1)), (50, r(0)), (80, r(1))],
        None,
    );
    assert_eq!(
        got,
        vec![
            (50 * MS, kb(LSHIFT, &[])),
            (50 * MS, kb(LSHIFT, &[B])),
            (50 * MS, kb(0, &[B])),
            (80 * MS, kb(0, &[])),
        ]
    );
}

#[test]
fn types_of_two_modules_do_not_collide() {
    // The entry module's own types come first, so a mirror's number in
    // the entry module differs from its number in the library: a
    // program-wide numbering keeps the entry's `Held` the library's.
    let rest = "type Mine = P | Q;\n\
        type Other = R | S | T;\n\
        fn mine(m: Mine, o: Other) -> Bool { m == P && o == T; }\n\
        fn always_hold(me: InputSource, o: Observation) -> Verdict {\n\
          match o { SelfReleased | TermEnded => Held; _ => Undecided; };\n\
        }\n";
    let keymap = "K0 => if mine(P, T) { tap_or_hold(tap: A, hold: LShift, term: 200ms, decide: always_hold); } else { B; };";
    let got = outputs(
        rest,
        keymap,
        &[(0, p(0)), (20, p(1)), (50, r(0)), (80, r(1))],
        None,
    );
    assert_eq!(
        got,
        vec![
            (50 * MS, kb(LSHIFT, &[])),
            (50 * MS, kb(LSHIFT, &[B])),
            (50 * MS, kb(0, &[B])),
            (80 * MS, kb(0, &[])),
        ]
    );
}

const DANCE: &str = "K0 => linger(now: None, retap: CapsLock, otherwise: Escape, window: 200ms);";

#[test]
fn a_linger_tap_dance() {
    // TV 9.22, both runs.
    let one = outputs("", DANCE, &[(0, p(0)), (80, r(0))], Some(280));
    assert_eq!(
        one,
        vec![(280 * MS, kb(0, &[ESCAPE])), (280 * MS, kb(0, &[]))]
    );
    let two = outputs(
        "",
        DANCE,
        &[(0, p(0)), (80, r(0)), (150, p(0)), (220, r(0))],
        None,
    );
    assert_eq!(
        two,
        vec![(150 * MS, kb(0, &[CAPS_LOCK])), (220 * MS, kb(0, &[]))]
    );
}

/// Runs `keymap` with module `std.m` (and the standard library), pressing
/// K0 at 0 and releasing it at 10.
fn with_m(m: &str, keymap: &str) -> Vec<(Time, Output)> {
    let mut modules: Vec<(&str, &str)> = STD.to_vec();
    modules.push(("std.m", m));
    let ir = compile(&program("import std.m;\n", "", keymap), &modules);
    run(&ir, &[Row::At(0, vec![p(0)]), Row::At(10 * MS, vec![r(0)])])
}

#[test]
fn an_imported_constant_of_a_library_type_runs() {
    let m = "export type V = Vx | Vy;\nexport fn f(v: V) -> Bool { v == Vx; }\nexport const D: V = Vy;\n";
    let got = with_m(m, "K0 => if m.f(m.D) { A; } else { B; };");
    assert_eq!(got, vec![(0, kb(0, &[B])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn a_library_anonymous_function_runs() {
    let m = "export fn pick() -> (Int) -> Int { fn(x: Int) -> Int { x + 1; }; }\n";
    let got = with_m(m, "K0 => if m.pick()(1) == 2 { A; } else { B; };");
    assert_eq!(got, vec![(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn a_library_constant_holding_a_function_runs() {
    // #70: the argument is the call's, so nothing is folded.
    let m = "fn helper(x: Int) -> Int { x + 1; }\n\
             const H: (Int) -> Int = helper;\n\
             export fn use_h(x: Int) -> Int { H(x); }\n";
    let got = with_m(m, "K0 => if m.use_h(1) == 2 { A; } else { B; };");
    assert_eq!(got, vec![(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn a_library_constant_holding_an_anonymous_function_runs() {
    // Review Focus 5.
    let m = "const F: (Int) -> Int = fn(x: Int) -> Int { x + 2; };\n\
             export fn use_f(x: Int) -> Int { F(x); }\n";
    let got = with_m(m, "K0 => if m.use_f(1) == 3 { A; } else { B; };");
    assert_eq!(got, vec![(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn an_entry_constant_holding_a_library_function_runs() {
    let m = "export fn helper2(x: Int) -> Int { x + 1; }\n";
    let mut modules: Vec<(&str, &str)> = STD.to_vec();
    modules.push(("std.m", m));
    let ir = compile(
        &program(
            "import std.m;\n",
            "const G: (Int) -> Int = m.helper2;\nfn g(x: Int) -> Int { G(x); }\n",
            "K0 => if g(1) == 2 { A; } else { B; };",
        ),
        &modules,
    );
    let got = run(&ir, &[Row::At(0, vec![p(0)]), Row::At(10 * MS, vec![r(0)])]);
    assert_eq!(got, vec![(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

/// Runs `rest` and `keymap` with module `std.m`, pressing K0 at 0 and
/// releasing it at 10.
fn with_m_and(m: &str, rest: &str, keymap: &str) -> Vec<(Time, Output)> {
    let mut modules: Vec<(&str, &str)> = STD.to_vec();
    modules.push(("std.m", m));
    let ir = compile(&program("import std.m;\n", rest, keymap), &modules);
    run(&ir, &[Row::At(0, vec![p(0)]), Row::At(10 * MS, vec![r(0)])])
}

#[test]
fn an_imported_constant_holding_a_function_runs() {
    // Final review, Important 2: the function is reached through the
    // constant's value.
    let m = "fn helper(x: Int) -> Int { x + 1; }\nexport const H: (Int) -> Int = helper;\n";
    let got = with_m_and(
        m,
        "const G: (Int) -> Int = m.H;\nfn g(x: Int) -> Int { G(x); }\n",
        "K0 => if g(1) == 2 { A; } else { B; };",
    );
    assert_eq!(got, vec![(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn an_imported_constant_holding_an_anonymous_function_runs() {
    let m = "export const F: (Int) -> Int = fn(x: Int) -> Int { x + 2; };\n";
    let got = with_m_and(
        m,
        "const G: (Int) -> Int = m.F;\nfn g(x: Int) -> Int { G(x); }\n",
        "K0 => if g(1) == 3 { A; } else { B; };",
    );
    assert_eq!(got, vec![(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}

#[test]
fn a_library_uses_another_librarys_constant_holding_a_function() {
    let mut modules: Vec<(&str, &str)> = STD.to_vec();
    modules.push((
        "std.b",
        // Not `H`, a host key's name, which could not be imported by
        // name (Rule 7.17).
        "fn helper(x: Int) -> Int { x + 1; }\nexport const Inc: (Int) -> Int = helper;\n",
    ));
    modules.push((
        "std.m",
        // Through a constant of its own: calling an imported constant
        // directly is `not_a_value` (plan 3c's deferred minor M3).
        "import std.b.{Inc};\nconst L: (Int) -> Int = Inc;\nexport fn use_h(x: Int) -> Int { L(x); }\n",
    ));
    let ir = compile(
        &program(
            "import std.m;\n",
            "",
            "K0 => if m.use_h(1) == 2 { A; } else { B; };",
        ),
        &modules,
    );
    let got = run(&ir, &[Row::At(0, vec![p(0)]), Row::At(10 * MS, vec![r(0)])]);
    assert_eq!(got, vec![(0, kb(0, &[A])), (10 * MS, kb(0, &[]))]);
}
