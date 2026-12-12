//! Running the declarations of imported modules (plan 6).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_interp::{compare, run_scenario};
use jobo_sema::{Modules, check};

const PRE: &str = "import intrinsic.mcu;\n\
board Bd { mcu: mcu.Virtual; pins { D2 = P2; D3 = P3; }; }\n\
hardware Pad { board: Bd; keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); }; debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb(); }\n";

const MAIN: &str = "main = Firmware { hardware: Pad, keymap: keys };\n";

/// Runs `lines` on the program and asserts its outputs are as expected.
fn runs(imports: &str, keymap: &str, modules: &[(&str, &str)], lines: &str) {
    let src = format!("{imports}{PRE}{keymap}{MAIN}");
    let a = check(&src, &Modules(modules));
    assert!(a.is_accepted(), "{:?}", a.lines(&src));
    let (ir, symbols) = (a.ir.expect("an IR"), a.symbols.expect("symbols"));
    let s = jobo_sema::scenario(&symbols, lines).expect("the lines resolve");
    let got = run_scenario(&ir, &s).unwrap_or_else(|f| panic!("{f:?} in {keymap}"));
    assert_eq!(compare(&s, &got), None, "{got:?}");
}

#[test]
fn noop_does_nothing() {
    runs(
        "import std.behaviors.{noop};\n",
        "keymap keys { K0 => noop(); K1 => A; }\n",
        &[("std.behaviors", "export behavior noop() { }\n")],
        "0ms press K0;\n10ms release K0;\n20ms press K1 expect kb{A};\n30ms release K1 expect kb{};",
    );
}

#[test]
fn a_library_function_runs() {
    runs(
        "import std.m;\n",
        "keymap keys { K0 => m.twice(A); K1 => B; }\n",
        &[(
            "std.m",
            "export fn twice(k: HostKey) -> KeyIntent { shifted(k); }\n\
             fn shifted(k: HostKey) -> KeyIntent { LShift + k; }\n",
        )],
        "0ms press K0 expect kb{LShift, A};",
    );
}

#[test]
fn a_library_may_import_a_library() {
    runs(
        "import std.a;\n",
        "keymap keys { K0 => a.f(); K1 => A; }\n",
        &[
            (
                "std.a",
                "import std.b.{g};\nexport fn f() -> HostKey { g(); }\n",
            ),
            ("std.b", "export fn g() -> HostKey { B; }\n"),
        ],
        "0ms press K0 expect kb{B};",
    );
}

#[test]
fn a_library_constant_is_a_value() {
    runs(
        "import std.k;\n",
        "keymap keys { K0 => k.Hot; K1 => A; }\n",
        &[("std.k", "export const Hot: HostKey = B;\n")],
        "0ms press K0 expect kb{B};",
    );
}

#[test]
fn a_return_inside_an_expression_ends_the_behavior() {
    // Final review, Critical 1: `return` nested in a loop, a claim's
    // operand or a `let` ends the behavior; it is no fault.
    let behaviors = "behavior b(x: Int) involves claim, await { for i in 0..3 { if i == x { return; }; }; claim A; match await { release(self) => (); }; }\n\
        behavior c(x: Bool) involves claim, await { claim if x { return; } else { B; }; match await { release(self) => (); }; }\n\
        behavior d(x: Bool) involves claim, await { let k: HostKey = if x { return; } else { C; }; claim k; match await { release(self) => (); }; }\n";
    for (keymap, lines) in [
        (
            "keymap keys { K0 => b(1); K1 => b(9); }\n",
            "0ms press K0;\n10ms release K0;\n20ms press K1 expect kb{A};\n30ms release K1 expect kb{};",
        ),
        (
            "keymap keys { K0 => c(true); K1 => c(false); }\n",
            "0ms press K0;\n10ms release K0;\n20ms press K1 expect kb{B};\n30ms release K1 expect kb{};",
        ),
        (
            "keymap keys { K0 => d(true); K1 => d(false); }\n",
            "0ms press K0;\n10ms release K0;\n20ms press K1 expect kb{C};\n30ms release K1 expect kb{};",
        ),
    ] {
        runs("", &format!("{behaviors}{keymap}"), &[], lines);
    }
}
