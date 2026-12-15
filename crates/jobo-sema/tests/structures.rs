//! Behavior values are finite (Rule 7.10; plan 2a, Task 4).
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

/// The findings of `src`: line and code.
fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(a.syntax.is_empty(), "{:?}", a.lines(src));
    a.lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect()
}

/// The line of the first occurrence of `text` in `src`.
fn line_of(src: &str, text: &str) -> u32 {
    let index = jobo_syntax::LineIndex::new(src);
    index.line_col(src.find(text).unwrap() as u32).0
}

const TV_7_64: &str = "behavior hold_or(tap t: Behavior, hold h: Behavior) {\n\
       match await {\n\
         release(self) => become tap t;\n\
         after(200ms)  => become h;\n\
       };\n\
     }\n\
     keymap keys { K0 => hold_or(tap: hold_or(tap: A, hold: B), hold: LCtrl); _ => A; }";

#[test]
fn tv_7_63_a_value_that_grows() {
    let src = source(
        "behavior wrap(b: Behavior) {\n\
           match await {\n\
             press(other)  => { take; become wrap(b: wrap(b: b)); };\n\
             release(self) => become tap b;\n\
           };\n\
         }\n\
         keymap keys { K0 => wrap(b: A); _ => A; }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "wrap(b: b)"), "growing_behavior_value")]
    );
}

#[test]
fn tv_7_64_written_nesting() {
    assert_eq!(found(&source(TV_7_64)), []);
}

#[test]
fn nesting_a_wrapper_is_not_a_cycle() {
    let src = source(
        "behavior tap_like(t: Behavior) { match await { release(self) => become tap t; }; }\n\
         behavior hop(tap t: Behavior) { become tap_like(t: t); }\n\
         keymap keys { K0 => hop(tap: hop(tap: A)); _ => A; }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn flows_through_a_record_field() {
    let src = source(
        "type Pair = { b: Behavior };\n\
         behavior grow(p: Pair) {\n\
           match await {\n\
             press(other)  => { take; become grow(p: Pair { b: grow(p: p) }); };\n\
             release(self) => ();\n\
           };\n\
         }\n\
         keymap keys { K0 => grow(p: Pair { b: A }); _ => A; }",
    );
    assert_eq!(
        found(&src),
        [(line_of(&src, "grow(p: p)"), "growing_behavior_value")]
    );
}

#[test]
fn data_words_of_a_tap_hold() {
    let a = check(&source(TV_7_64));
    // The outer value holds three output items (A, B and LCtrl), each
    // two words of data.
    assert_eq!(a.ir.unwrap().behavior_data, 6);
}
