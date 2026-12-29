//! Rule 5.17: a loop not bounded at compile time cannot go round with a
//! total timeout of zero (plan 5a, Task 1; TV 7.65).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::{STD, keyboard};
use jobo_sema::{Analysis, Modules};

/// `rest` on a keyboard of two keys, after `imports`, with `main`.
fn source(imports: &str, rest: &str) -> String {
    format!(
        "{imports}{}behavior nothing() {{ }}\n{rest}\nmain = Firmware {{ hardware: Pad, keymap: keys }};\n",
        keyboard(2)
    )
}

/// The findings of `a` on `src`: line and code, sorted.
fn lines(a: &Analysis, src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    assert!(a.syntax.is_empty(), "{:?}", a.lines(src));
    let mut out: Vec<(u32, &'static str)> = a
        .lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect();
    out.sort();
    out
}

fn found(src: &str) -> Vec<(u32, &'static str)> {
    lines(&common::check(src), src)
}

/// The line of the first occurrence of `text` in `src`.
fn line_of(src: &str, text: &str) -> u32 {
    let index = jobo_syntax::LineIndex::new(src);
    index.line_col(src.find(text).unwrap() as u32).0
}

#[test]
fn tv_7_65_zero_spins() {
    let src = source(
        "",
        "behavior zero() {\n\
           loop {\n\
             tap A;\n\
             match await { release(self) => become nothing(); after(0us) => (); };\n\
           };\n\
         }\n\
         behavior repeat(k: HostKey) {\n\
           loop { tap k; match await { release(self) => return; after(1ms) => (); }; };\n\
         }\n\
         keymap keys { K0 => zero(); K1 => repeat(B); }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "K0 => zero()"), "zero_timeout_loop")]
    );
}

#[test]
fn a_guarded_zero_timeout_is_an_error() {
    let src = source(
        "",
        "state c: Bool = false;\n\
         behavior guarded() {\n\
           loop {\n\
             tap A;\n\
             match await { release(self) => return; after(0us) if c => (); };\n\
           };\n\
         }\n\
         keymap keys { K0 => guarded(); _ => nothing(); }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "K0 => guarded()"), "zero_timeout_loop")]
    );
}

/// The shape of `std.tap_hold.track_typing`'s loop, without its shared
/// state (a library's state is left out, Rule 7.26): it goes round
/// through `after(d)` on one branch.
const IDLE: &str = "behavior idle(d: Duration) {\n\
       var hot = false;\n\
       loop {\n\
         if hot {\n\
           match await { press(other _) => (); after(d) => hot := false; };\n\
         } else {\n\
           match await { press(other _) => hot := true; };\n\
         };\n\
       };\n\
     }\n";

#[test]
fn track_typing_with_a_constant_idle_is_accepted() {
    let src = source(
        "",
        &format!("{IDLE}keymap keys {{ K0 => idle(d: 150ms); _ => nothing(); }}"),
    );
    assert_eq!(found(&src), []);
}

/// `idle_for(d: …)` in the keymap, handing `d` on to `idle`.
fn handed_on(d: &str) -> String {
    source(
        "",
        &format!(
            "{IDLE}behavior idle_for(d: Duration) {{ become idle(d: d); }}\n\
             keymap keys {{ K0 => idle_for(d: {d}); _ => nothing(); }}"
        ),
    )
}

#[test]
fn a_duration_handed_on_is_known() {
    // Rule 7.10: `d` is compile-time evaluable at this use (#106).
    assert_eq!(found(&handed_on("150ms")), []);
}

#[test]
fn a_zero_handed_on_is_reported_where_it_is_made() {
    let src = handed_on("0ms");
    assert_eq!(
        found(&src),
        [(line_of(&src, "idle(d: d)"), "zero_timeout_loop")]
    );
}

#[test]
fn a_construction_inside_a_library_is_reported_at_main() {
    let lib = IDLE.replace(
        "behavior idle(d: Duration)",
        "behavior idle(d: Duration) involves await",
    ) + "export behavior idle_for(idle d: Duration) involves await {\n\
             become idle(d: d);\n\
           }\n";
    let mut modules: Vec<(&str, &str)> = STD.to_vec();
    modules.push(("std.wrap", &lib));
    let src = source(
        "import std.wrap.{idle_for};\n",
        "keymap keys { K0 => idle_for(idle: 0ms); _ => nothing(); }",
    );
    let a = jobo_sema::check(&src, &Modules(&modules));
    assert_eq!(
        lines(&a, &src),
        [(line_of(&src, "main ="), "zero_timeout_loop")]
    );
}

#[test]
fn a_zero_timeout_in_straight_line_code_is_accepted() {
    let src = source(
        "",
        "behavior once() { tap A; match await { release(self) => (); after(0us) => (); }; }\n\
         keymap keys { K0 => once(); _ => nothing(); }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn a_duration_held_by_a_let_is_known() {
    let src = source(
        "",
        "behavior b() { let t = 10ms; loop { tap A; match await { release(self) => return; after(t) => (); }; }; }\n\
         behavior c(d: Duration) { let t = d; loop { tap B; match await { release(self) => return; after(t) => (); }; }; }\n\
         keymap keys { K0 => b(); K1 => c(d: 5ms); }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn a_duration_assigned_in_the_loop_is_unknown() {
    let src = source(
        "",
        "behavior b() { var t = 10ms; loop { tap A; t := t - 10ms; match await { release(self) => return; after(t) => (); }; }; }\n\
         keymap keys { K0 => b(); _ => nothing(); }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "K0 => b()"), "zero_timeout_loop")]
    );
}

/// `idle` without the shared state of `IDLE`: it waits for `after(d)`.
const PLAIN_IDLE: &str = "behavior idle(d: Duration) {\n\
       loop { tap A; match await { release(self) => become nothing(); after(d) => (); }; };\n\
     }\n";

#[test]
fn a_function_nobody_calls_is_not_checked() {
    // It never runs, so nothing it would make can spin (final review).
    let src = source(
        "",
        &format!(
            "{PLAIN_IDLE}fn mk(d: Duration) -> Behavior {{ idle(d: d); }}\n\
             keymap keys {{ K0 => idle(d: 5ms); _ => nothing(); }}"
        ),
    );
    assert_eq!(found(&src), []);
}

#[test]
fn a_call_through_a_function_value_keeps_its_arguments() {
    let src = source(
        "",
        &format!(
            "state s: Bool = false;\n{PLAIN_IDLE}\
             fn mk(d: Duration) -> Behavior {{ idle(d: d); }}\n\
             fn mk2(d: Duration) -> Behavior {{ idle(d: d + 1ms); }}\n\
             behavior user() {{\n\
               match await {{ release(self) => {{ let f = if s {{ mk; }} else {{ mk2; }}; become f(150ms); }}; }};\n\
             }}\n\
             keymap keys {{ K0 => user(); _ => nothing(); }}"
        ),
    );
    assert_eq!(found(&src), []);
}
