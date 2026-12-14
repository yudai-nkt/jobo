//! Function types and function values (Rule 7.13), within one module.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

/// The (line, code) of every diagnostic of `src`.
fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(a.syntax.is_empty(), "syntax errors in {src:?}");
    a.lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect()
}

/// The keys K0, K1, with `rest` from line 4 and `main` after it.
fn program(rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D2 = P2; D3 = P3; }}; }}\n\
         hardware Pad {{ board: Bd; keys {{ K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); }}; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }}\n\
         {rest}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n"
    )
}

/// TV 7.18's `when_key`, not exported (Rule 10.4 is a later item).
const WHEN_KEY: &str = "behavior when_key(test p: (HostKey) -> Bool, key k: HostKey, then t: Behavior) involves claim, p, t {\n  if p(k) { become t; } else { tap k; };\n}";

#[test]
fn a_closure_is_an_error() {
    // TV 7.54.
    let src = "state k: HostKey = Escape;\nfn equals(k: HostKey) -> (HostKey) -> Bool { fn(x) { x == k; }; }";
    assert_eq!(found(src), [(2, "closure")]);
}

#[test]
#[ignore = "plan 3c, Task 2: calls through values and function names as values"]
fn closures_and_function_values_in_state() {
    // TV 7.21.
    let src = program(&format!(
        "{WHEN_KEY}\n\
         fn is_letter(k: HostKey) -> Bool {{ k == A; }}\n\
         fn equals(k: HostKey) -> (HostKey) -> Bool {{ fn(x) {{ x == k; }}; }}\n\
         state check: (HostKey) -> Bool = is_letter;\n\
         keymap keys {{ K0 => when_key(test: fn(x) {{ x == A; }}, key: A, then: B); _ => A; }}"
    ));
    assert_eq!(found(&src), [(8, "closure"), (9, "compile_time_state")]);
}

#[test]
fn self_in_an_anonymous_function_is_a_closure() {
    let src = "behavior b() involves await {\n  let f = fn(s: InputSource) -> Bool { s == self; };\n  match await { release(self) => (); };\n}";
    assert_eq!(found(src), [(2, "closure")]);
}

#[test]
fn a_wait_bound_name_is_a_closure() {
    let src = "behavior b() involves await {\n  match await {\n    press(other s) => { let f = fn(x: InputSource) -> Bool { x == s; }; };\n    release(self) => ();\n  };\n}";
    assert_eq!(found(src), [(3, "closure")]);
}

#[test]
fn an_anonymous_parameter_may_not_shadow() {
    let src = "fn g(x: Int) -> Int {\n  let f = fn(x: Int) -> Int { x; };\n  x;\n}";
    assert_eq!(found(src), [(2, "shadowing")]);
}

#[test]
fn an_anonymous_function_of_its_own_names_is_fine() {
    let src = "const N = 3;\nfn g(y: Int) -> Int {\n  let f = fn(x: Int) -> Int { let z = x + N; z; };\n  y;\n}";
    assert_eq!(found(src), []);
}
