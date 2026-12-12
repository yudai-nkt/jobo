//! Loops and calls (Rules 7.16, 5.17).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(
        a.syntax.is_empty(),
        "syntax errors in {src:?}: {:?}",
        a.lines(src)
    );
    a.lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect()
}

#[test]
fn tv_7_22_a_loop_without_a_bound() {
    let src = "fn count_to(n: Int) -> Int {\n  var i = 0;\n  while i < n { i := i + 1; };\n  i;\n}";
    assert_eq!(found(src), [(3, "unbounded_loop")]);
    assert_eq!(
        found("fn f() -> Int { var s = 0; for i in 0..8 { s := s + i; }; s; }"),
        []
    );
}

#[test]
fn range_bounds_are_compile_time() {
    let f = "fn f(n: Int) -> Int { var s = 0; for i in 0..n { s := s + i; }; s; }\n";
    assert_eq!(found(&format!("{f}const X = f(3);")), []);
    assert_eq!(
        found(&format!(
            "{f}fn g(m: Int) -> Int {{\n  var k = m;\n  f(k);\n}}"
        )),
        [(4, "not_compile_time")]
    );
    assert_eq!(
        found(
            "fn h(m: Int) -> Int {\n  var k = m;\n  var s = 0;\n  for i in 0..k { s := s + 1; };\n  s;\n}"
        ),
        [(4, "unbounded_loop")]
    );
}

#[test]
fn tv_7_23_recursion_through_two_functions() {
    let src = "fn even(n: Int) -> Bool { if n == 0 { true; } else { odd(n - 1); }; }\n\
               fn odd(n: Int) -> Bool { if n == 0 { false; } else { even(n - 1); }; }";
    assert_eq!(found(src), [(1, "call_cycle"), (2, "call_cycle")]);
    assert_eq!(found("fn f(n: Int) -> Int { f(n); }"), [(1, "call_cycle")]);
}

#[test]
fn tv_5_27_a_loop_without_a_wait() {
    assert_eq!(
        found("behavior spin() involves claim { loop { claim A; end A; }; }"),
        [(1, "unbounded_loop")]
    );
    assert_eq!(
        found("behavior ok() involves await { loop { match await { release(self) => (); }; }; }"),
        []
    );
    // A path that waits only sometimes does not do.
    assert_eq!(
        found(
            "behavior sometimes(c: Bool) involves await {\n  loop {\n    if c { match await { release(self) => (); }; };\n  };\n}"
        ),
        [(2, "unbounded_loop")]
    );
}

#[test]
fn tv_5_28_a_behavior_that_calls_itself() {
    let src = "behavior again(n: Int) involves claim {\n  claim A;\n  again(n);\n}";
    assert_eq!(found(src), [(3, "behavior_call")]);
    // Building a behavior value is not a call of it.
    let value = "behavior b() involves await { match await { release(self) => (); }; }\n\
                 fn make() -> Behavior { b(); }";
    assert_eq!(found(value), []);
}

#[test]
fn tv_5_38_claims_piled_up_by_a_loop() {
    let src = "behavior pile() involves await, claim {\n\
                 loop {\n\
                   match await {\n\
                     press(other)  => claim A;\n\
                     release(self) => return;\n\
                   };\n\
                 };\n\
               }";
    assert_eq!(found(src), [(4, "claim_across_iterations")]);
    let ended = "behavior pile() involves await, claim {\n\
                   loop {\n\
                     match await {\n\
                       press(other)  => claim A;\n\
                       release(self) => return;\n\
                     };\n\
                     end A;\n\
                   };\n\
                 }";
    assert_eq!(found(ended), []);
    let local = "behavior pile() involves await, claim {\n\
                   loop {\n\
                     let k = A;\n\
                     claim k;\n\
                     match await { release(self) => (); };\n\
                     end k;\n\
                   };\n\
                 }";
    assert_eq!(found(local), []);
}

#[test]
fn review_focus_1_a_deep_call_chain() {
    let mut src = String::from("fn f0() -> Int { 1; }\n");
    for i in 1..200 {
        src.push_str(&format!("fn f{i}() -> Int {{ f{}() + 1; }}\n", i - 1));
    }
    src.push_str("const Top = f199();\n");
    assert_eq!(found(&src), []);
}

#[test]
fn claims_in_a_for_inside_an_unbounded_loop() {
    let src = "behavior b() involves await, claim {\n\
                 loop {\n\
                   for c in #{true, false} { claim A; };\n\
                   match await { release(self) => return; press(other) => (); };\n\
                 };\n\
               }";
    assert_eq!(found(src), [(3, "claim_across_iterations")]);
}

#[test]
fn a_behavior_called_in_an_if_without_else() {
    let src = "behavior hostly() involves await { match await { release(self) => (); }; }\n\
               fn g(c: Bool) {\n  if c { hostly(); };\n}";
    assert_eq!(found(src), [(3, "behavior_call")]);
}

// ---- Code after tapping a behavior (Rules 5.11, 5.17) ----

const N: &str = "behavior n() { }\n";

#[test]
fn nothing_follows_a_tap_of_a_behavior() {
    // TV 5.34's shape.
    assert_eq!(
        found(&format!(
            "{N}behavior b() {{\n  match await {{ release(self) => {{ tap n(); tap C; }}; }};\n}}"
        )),
        [(3, "after_become")]
    );
    assert_eq!(
        found(&format!("{N}behavior b() {{\n  tap n();\n  tap C;\n}}")),
        [(4, "after_become")]
    );
}

#[test]
fn taps_of_items_may_be_followed() {
    assert_eq!(found("behavior b() { tap A; tap C; }"), []);
    assert_eq!(found(&format!("{N}behavior b() {{ tap n(); }}")), []);
}

#[test]
fn a_statement_after_an_if_that_taps_a_behavior() {
    // Rule 5.17: it runs only on the paths that do not reach the tap.
    assert_eq!(
        found(&format!(
            "{N}behavior b(x: Bool) {{ if x {{ tap n(); }}; tap C; }}"
        )),
        []
    );
}

#[test]
fn a_parenthesized_behavior_tap_ends_the_code() {
    assert_eq!(
        found("behavior b(x: Behavior) involves x, claim {\n  tap (x);\n  tap A;\n}"),
        [(3, "after_become")]
    );
}
