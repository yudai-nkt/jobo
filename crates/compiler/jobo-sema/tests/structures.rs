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

const HOP: &str =
    "behavior hop(tap t: Behavior) { match await { release(self) => become tap t; }; }\n";

/// The findings of `body`, the body of a behavior `g(b: Behavior)` after
/// `hop`, and the line of `site` in it
/// (https://github.com/yudai-nkt/jobo/issues/97).
fn rewrapped(body: &str, site: &str) -> (Vec<(u32, &'static str)>, u32) {
    let src = source(&format!(
        "{HOP}behavior g(b: Behavior) {{\n{body}\n}}\nkeymap keys {{ K0 => g(b: A); _ => A; }}"
    ));
    (found(&src), line_of(&src, site))
}

#[test]
fn a_var_rewrapped_in_a_loop_grows() {
    // The program of https://github.com/yudai-nkt/jobo/issues/97: the
    // values are followed through the variable whatever the loop's
    // bound, so `hop(tap: cur)` can contain a value it made.
    let (found, line) = rewrapped(
        "var cur: Behavior = b;\n\
         for i in 0..3 { cur := hop(tap: cur); };\n\
         become tap cur;",
        "hop(tap: cur)",
    );
    assert_eq!(found, [(line, "growing_behavior_value")]);
}

#[test]
fn a_var_rewrapped_once_grows() {
    // Values are followed per declaration, not in order: one assignment
    // is the same place as the loop's.
    let (found, line) = rewrapped(
        "var cur: Behavior = b;\n\
         cur := hop(tap: cur);\n\
         become tap cur;",
        "hop(tap: cur)",
    );
    assert_eq!(found, [(line, "growing_behavior_value")]);
}

#[test]
fn a_var_rewrapped_in_nested_loops_grows() {
    let (found, line) = rewrapped(
        "var cur: Behavior = b;\n\
         for i in 0..3 { for j in 0..2 { cur := hop(tap: cur); }; };\n\
         become tap cur;",
        "hop(tap: cur)",
    );
    assert_eq!(found, [(line, "growing_behavior_value")]);
}

#[test]
fn a_var_rewrapped_in_a_match_grows() {
    let (found, line) = rewrapped(
        "var cur: Behavior = b;\n\
         match await {\n\
           press(other) => { take; cur := hop(tap: cur); };\n\
           release(self) => ();\n\
         };\n\
         become tap cur;",
        "hop(tap: cur)",
    );
    assert_eq!(found, [(line, "growing_behavior_value")]);
}

#[test]
fn two_vars_rewrapped_from_each_other_grow() {
    let (found, line) = rewrapped(
        "var cur: Behavior = b;\n\
         var other: Behavior = b;\n\
         for i in 0..3 { other := cur; cur := hop(tap: other); };\n\
         become tap cur;",
        "hop(tap: other)",
    );
    assert_eq!(found, [(line, "growing_behavior_value")]);
}

#[test]
fn a_record_var_rewrapped_in_a_loop_grows() {
    let src = source(&format!(
        "{HOP}type Box = {{ b: Behavior }};\n\
         behavior g(b: Behavior) {{\n\
           var cur: Box = Box {{ b: b }};\n\
           for i in 0..3 {{ cur := Box {{ b: hop(tap: cur.b) }}; }};\n\
           become tap cur.b;\n\
         }}\n\
         keymap keys {{ K0 => g(b: A); _ => A; }}"
    ));
    assert_eq!(
        found(&src),
        [(line_of(&src, "hop(tap: cur.b)"), "growing_behavior_value")]
    );
}

#[test]
fn a_var_assigned_from_itself_without_a_wrap_is_finite() {
    // No place makes a value containing one it made, so the program is
    // accepted and lowered (https://github.com/yudai-nkt/jobo/issues/97).
    let src = source(&format!(
        "{HOP}behavior g(b: Behavior) {{\n\
           var cur: Behavior = b;\n\
           for i in 0..3 {{ cur := if i == 1 {{ cur; }} else {{ hop(tap: b); }}; }};\n\
           become tap cur;\n\
         }}\n\
         keymap keys {{ K0 => g(b: A); _ => A; }}"
    ));
    assert_eq!(found(&src), []);
    assert!(check(&src).ir.is_some());
}

#[test]
fn data_words_of_a_tap_hold() {
    let a = check(&source(TV_7_64));
    // The outer value holds three output items (A, B and LCtrl), each
    // two words of data.
    assert_eq!(a.ir.unwrap().behavior_data, 6);
}

#[test]
fn two_behaviors_in_one_argument_add_up() {
    let src = source(
        "type Pair = { a: Behavior, b: Behavior };\n\
         behavior hold_or(tap t: Behavior, hold h: Behavior) { match await { release(self) => become tap t; after(200ms) => become h; }; }\n\
         behavior two(p: Pair) { match await { release(self) => become tap p.a; after(200ms) => become p.b; }; }\n\
         keymap keys { K0 => two(p: Pair { a: hold_or(tap: A, hold: B), b: hold_or(tap: LCtrl, hold: C) }); _ => A; }",
    );
    let a = check(&src);
    // Both fields are there at once: four output items, two words each.
    assert_eq!(a.ir.unwrap().behavior_data, 8);
}

#[test]
fn a_call_through_a_value_reaches_only_functions_used_as_values() {
    let src = source(
        "behavior hop(tap t: Behavior) { match await { release(self) => become tap t; }; }\n\
         fn mkh(x: Behavior) -> Behavior { hop(tap: x); }\n\
         fn same(x: Behavior) -> Behavior { x; }\n\
         behavior w(b: Behavior) {\n\
           match await {\n\
             press(other) => { take; let f = same; become w(b: f(b)); };\n\
             release(self) => become tap b;\n\
           };\n\
         }\n\
         keymap keys { K0 => w(b: A); K1 => mkh(x: B); }",
    );
    assert_eq!(found(&src), []);
}

/// Behavior `name`'s index in `ir`'s symbols.
fn behavior(a: &jobo_sema::Analysis, name: &str) -> u32 {
    let s = a.symbols.as_ref().unwrap();
    s.behaviors.iter().position(|n| n == name).unwrap() as u32
}

const HOLD_OR: &str = "behavior hold_or(tap t: Behavior, hold h: Behavior) {\n\
       match await {\n\
         release(self) => become tap t;\n\
         after(200ms)  => become h;\n\
       };\n\
     }\n";

/// The structures every program starts with.
fn base() -> Vec<jobo_ir::Structure> {
    use jobo_ir::{Shape, Structure};
    vec![
        Structure {
            shape: Shape::Hold,
            data: 2,
        },
        Structure {
            shape: Shape::Bootloader,
            data: 0,
        },
        Structure {
            shape: Shape::Reset,
            data: 0,
        },
    ]
}

#[test]
fn structures_of_a_tap_hold_keymap() {
    use jobo_ir::{Shape, Structure};
    let a = check(&source(&format!(
        "{HOLD_OR}keymap keys {{ K0 => hold_or(tap: A, hold: B); _ => A; }}"
    )));
    let id = behavior(&a, "hold_or");
    let mut want = base();
    want.push(Structure {
        shape: Shape::Decl {
            id,
            children: vec![0, 0],
        },
        data: 4,
    });
    let ir = a.ir.unwrap();
    assert_eq!(ir.structures, want);
    assert_eq!(ir.behavior_data, 4);
}

#[test]
fn a_nested_value_lists_its_parts_first() {
    use jobo_ir::{Shape, Structure};
    let a = check(&source(&format!(
        "{HOLD_OR}keymap keys {{ K0 => hold_or(tap: hold_or(tap: A, hold: B), hold: C); _ => A; }}"
    )));
    assert!(a.semantic.is_empty(), "{:?}", a.semantic);
    let id = behavior(&a, "hold_or");
    let ir = a.ir.unwrap();
    let mut want = base();
    want.push(Structure {
        shape: Shape::Decl {
            id,
            children: vec![0, 0],
        },
        data: 4,
    });
    want.push(Structure {
        shape: Shape::Decl {
            id,
            children: vec![3, 0],
        },
        data: 6,
    });
    assert_eq!(ir.structures, want);
    assert_eq!(ir.behavior_data, 6);
}

#[test]
fn an_absent_option_is_none_in_children() {
    use jobo_ir::Shape;
    let a = check(&source(
        "behavior maybe(x: Option<Behavior>) {\n\
           match x { Some(b) => become b; None => (); };\n\
         }\n\
         keymap keys { K0 => maybe(x: None); K1 => maybe(x: Some(A)); }",
    ));
    let id = behavior(&a, "maybe");
    let ir = a.ir.unwrap();
    let mut children: Vec<Vec<u32>> = ir
        .structures
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Decl { id: i, children } if *i == id => Some(children.clone()),
            _ => None,
        })
        .collect();
    children.sort();
    assert_eq!(children, vec![vec![0], vec![u32::MAX]]);
}
