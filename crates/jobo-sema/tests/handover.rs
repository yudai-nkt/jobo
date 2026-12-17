//! Rule 5.17: following `become` and `become tap` within one reaction
//! never leads back to the same behavior with arguments of the same
//! structure; and the longest chain of `become tap` (plan 3, Task 2).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::{check, keyboard};

/// `rest` on a keyboard of two keys, with `main`.
fn source(rest: &str) -> String {
    format!(
        "{}{rest}\nmain = Firmware {{ hardware: Pad, keymap: keys }};\n",
        keyboard(2)
    )
}

/// The findings of `src`: line and code, sorted.
fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(a.syntax.is_empty(), "{:?}", a.lines(src));
    let mut out: Vec<(u32, &'static str)> = a
        .lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect();
    out.sort();
    out
}

/// The line of the first occurrence of `text` in `src`.
fn line_of(src: &str, text: &str) -> u32 {
    let index = jobo_syntax::LineIndex::new(src);
    index.line_col(src.find(text).unwrap() as u32).0
}

/// The most `become tap` hand-overs on one chain of `src`'s program.
fn handovers(src: &str) -> u32 {
    let a = check(src);
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    a.ir.expect("lowered").handovers
}

#[test]
fn a_cycle_without_a_wait_is_an_error() {
    let src = source(
        "state hurry: Bool = true;\n\
         behavior ping() {\n\
           if hurry {\n\
             become pong();\n\
           } else {\n\
             match await { release(self) => (); };\n\
           };\n\
         }\n\
         behavior pong() { become ping(); }\n\
         keymap keys { K0 => ping(); _ => A; }",
    );
    let mut want = vec![
        (line_of(&src, "become pong()"), "become_cycle"),
        (line_of(&src, "become ping()"), "become_cycle"),
    ];
    want.sort();
    assert_eq!(found(&src), want);
}

#[test]
fn a_cycle_through_an_argument_is_an_error() {
    let src = source(
        "behavior hand_to(next: Behavior) { become next; }\n\
         behavior again() { become hand_to(next: again()); }\n\
         keymap keys { K0 => again(); _ => A; }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "behavior again()"), "become_cycle")]
    );
}

#[test]
fn a_cycle_through_a_release_wait_is_an_error() {
    let src = source(
        "behavior tick() { match await { release(self) => become tock(); }; }\n\
         behavior tock() { become tick(); }\n\
         keymap keys { K0 => tick(); _ => A; }",
    );
    let mut want = vec![
        (line_of(&src, "behavior tick()"), "become_cycle"),
        (line_of(&src, "behavior tock()"), "become_cycle"),
    ];
    want.sort();
    assert_eq!(found(&src), want);
}

#[test]
fn a_taken_press_breaks_the_cycle() {
    let src = source(
        "behavior first() {\n\
           match await {\n\
             press(other)  => { take; become second(); };\n\
             release(self) => ();\n\
           };\n\
         }\n\
         behavior second() { become first(); }\n\
         keymap keys { K0 => first(); _ => A; }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn a_cycle_through_a_record_field_is_found() {
    let src = source(
        "type Pair = { next: Behavior, n: Int };\n\
         behavior via(r: Pair) { become r.next; }\n\
         behavior again() { become via(r: Pair { next: again(), n: 1 }); }\n\
         keymap keys { K0 => again(); _ => A; }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "behavior again()"), "become_cycle")]
    );
}

#[test]
fn chains_of_tap_are_counted() {
    let wait = "match await { release(self) => (); };";
    let taps = source(&format!(
        "behavior a() {{ become tap b(); }}\n\
         behavior b() {{ become tap c(); }}\n\
         behavior c() {{ {wait} }}\n\
         keymap keys {{ K0 => a(); _ => A; }}"
    ));
    assert_eq!(handovers(&taps), 2);
    let one = source(&format!(
        "behavior a() {{ become tap b(); }}\n\
         behavior b() {{ become c(); }}\n\
         behavior c() {{ {wait} }}\n\
         keymap keys {{ K0 => a(); _ => A; }}"
    ));
    assert_eq!(handovers(&one), 1);
    let none = source(&format!(
        "behavior c() {{ {wait} }}\nkeymap keys {{ K0 => c(); _ => A; }}"
    ));
    assert_eq!(handovers(&none), 0);
}

#[test]
fn tapping_an_output_item_counts() {
    // `become tap B` makes up a release for the held B (Rule 5.10).
    let src = source(
        "behavior a() { become tap b(); }\n\
         behavior b() { match await { release(self) => become tap B; }; }\n\
         keymap keys { K0 => a(); _ => A; }",
    );
    assert_eq!(handovers(&src), 2);
}

#[test]
fn a_target_read_through_an_option_is_resolved() {
    // `b(next: None)` hands over to nothing: no cycle (final review).
    let src = source(
        "behavior b(next: Option<Behavior>) {\n\
           match await { release(self) => match next { Some(x) => become tap x; None => (); }; };\n\
         }\n\
         keymap keys { K0 => b(next: Some(b(next: None))); _ => A; }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn a_target_read_through_a_let_is_resolved() {
    let src = source(
        "behavior b(next: Behavior) {\n\
           let n = next;\n\
           match await { release(self) => become tap n; };\n\
         }\n\
         keymap keys { K0 => b(next: b(next: A)); _ => A; }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn a_cycle_through_an_option_is_still_found() {
    let src = source(
        "behavior b(next: Option<Behavior>) {\n\
           match next { Some(x) => become x; None => become b(next: None); };\n\
         }\n\
         keymap keys { K0 => b(next: None); _ => A; }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "None => become b"), "become_cycle")]
    );
}

/// The most hand-overs of any kind on one chain of `src`'s program.
fn chain(src: &str) -> u32 {
    let a = check(src);
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    a.ir.expect("lowered").chain
}

const WAIT: &str = "match await { release(self) => (); };";

#[test]
fn plain_becomes_count_in_the_chain() {
    let src = source(&format!(
        "behavior a() {{ become b(); }}\n\
         behavior b() {{ become c(); }}\n\
         behavior c() {{ {WAIT} }}\n\
         keymap keys {{ K0 => a(); _ => A; }}"
    ));
    assert_eq!((chain(&src), handovers(&src)), (2, 0));
}

#[test]
fn a_chain_starts_anywhere() {
    // The first hand-over comes after a `take`, then two more.
    let src = source(&format!(
        "behavior a() {{ match await {{ press(other _) => {{ take; become b(); }}; release(self) => (); }}; }}\n\
         behavior b() {{ become c(); }}\n\
         behavior c() {{ become tap d(); }}\n\
         behavior d() {{ {WAIT} }}\n\
         keymap keys {{ K0 => a(); _ => A; }}"
    ));
    assert_eq!(chain(&src), 3);
}

#[test]
fn a_hand_over_to_an_output_item_counts() {
    let src = source(
        "behavior a() { become b(); }\n\
         behavior b() { become tap A; }\n\
         keymap keys { K0 => a(); _ => A; }",
    );
    assert_eq!(chain(&src), 2);
}

#[test]
fn no_hand_over_is_a_chain_of_0() {
    let src = source(&format!(
        "behavior c() {{ {WAIT} }}\nkeymap keys {{ K0 => c(); _ => A; }}"
    ));
    assert_eq!(chain(&src), 0);
}
