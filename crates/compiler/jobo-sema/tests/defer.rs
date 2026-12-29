//! Rule 5.13's checks of deferring waits, and Rule 7.20's warning
//! `defer_without_timeout`.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

fn found(src: &str) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src);
    assert!(a.syntax.is_empty(), "syntax errors in {src:?}");
    a.lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
        .collect()
}

/// Ch. 5's simple tap-hold.
const TAP_OR_HOLD: &str = "behavior tap_or_hold(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {
  match await deferring {
    release(self)   => become tap t;
    after(d) | full => become h;
  };
}
";

#[test]
fn a_deferring_wait_needs_full() {
    assert_eq!(
        found(
            "behavior b() {\n  match await deferring { release(self) => (); after(1ms) => (); };\n}"
        ),
        [(2, "missing_full")]
    );
}

#[test]
fn full_back_to_the_same_behavior_is_a_cycle() {
    // TV 5.30.
    let src = "behavior th2() {
  match await deferring {
    release(self) => tap A;
    after(200ms)  => become LCtrl;
    full          => become th2();
  };
}";
    assert_eq!(found(src), [(5, "full_cycle")]);
}

#[test]
fn full_to_another_tap_hold_is_no_cycle() {
    let src = format!(
        "{TAP_OR_HOLD}behavior th3() {{
  match await deferring {{
    release(self) => tap A;
    after(200ms)  => become LCtrl;
    full          => become tap_or_hold(tap: A, hold: B, term: 200ms);
  }};
}}"
    );
    assert_eq!(found(&src), []);
}

#[test]
fn full_through_a_parameter_is_followed_by_value() {
    // `h(next: h(next: A))` goes to `h(next: A)`, then to `A`: no cycle.
    let src = "behavior h(next n: Behavior) involves await, n {
  match await deferring { full => become n; release(self) => (); after(1ms) => (); };
}
behavior k() involves await, claim { become h(next: h(next: A)); }";
    assert_eq!(found(src), []);
}

#[test]
fn full_through_a_parameter_back_to_itself_is_a_cycle() {
    // `w(next: n)` builds `w` again with the same argument.
    let src = "behavior w(next n: Behavior) involves await, n {
  match await deferring { full => become w(next: n); release(self) => (); after(1ms) => (); };
}";
    assert_eq!(found(src), [(2, "full_cycle")]);
}

#[test]
fn full_reaching_a_deferring_wait_of_the_same_behavior() {
    let src = "behavior b() {
  match await deferring {
    release(self) => ();
    after(1ms)    => ();
    full          => match await deferring { release(self) => (); after(1ms) => (); full => (); };
  };
}";
    assert_eq!(found(src), [(5, "full_cycle")]);
    // Falling through `full` into a loop that defers again.
    let src = "behavior c() {
  loop {
    match await deferring {
      release(self) => return;
      after(1ms)    => ();
      full          => ();
    };
  };
}";
    assert_eq!(found(src), [(6, "full_cycle")]);
}

#[test]
fn full_that_leaves_by_finishing_is_fine() {
    let src = "behavior b() {
  match await deferring { release(self) => (); after(1ms) => (); full => (); };
}";
    assert_eq!(found(src), []);
}

#[test]
fn deferring_without_a_timeout_warns() {
    // TV 7.47.
    let src = "behavior wait_other() {
  match await deferring {
    press(other)  => become A;
    release(self) => tap B;
    full          => tap B;
  };
}";
    assert_eq!(found(src), [(2, "defer_without_timeout")]);
}

#[test]
fn press_deferred_is_not_a_wait_event() {
    let codes: Vec<_> = found(
        "behavior b() {\n  match await deferring { press(deferred _) => (); after(1ms) => (); full => (); };\n}",
    )
    .into_iter()
    .collect();
    assert!(!codes.is_empty(), "press(deferred …) must be rejected");
    assert!(codes.iter().all(|(l, _)| *l == 2), "{codes:?}");
}

#[test]
fn full_falling_through_to_a_become_is_followed() {
    // The reaction to `full` goes on after the wait and becomes `t` again.
    let src = "behavior t() {
  match await deferring { release(self) => (); after(1s) => (); full => (); };
  become t();
}";
    assert_eq!(found(src), [(2, "full_cycle")]);
}

#[test]
fn full_through_a_successor_that_becomes_at_its_start() {
    // `g` becomes `t2` again before its first wait: one reaction.
    let src = "behavior g() involves await { become t2(); }
behavior t2() {
  match await deferring { full => become g(); after(1ms) => (); release(self) => (); };
}";
    assert_eq!(found(src), [(3, "full_cycle")]);
}

#[test]
fn full_that_stops_at_a_wait_inside_a_loop_is_fine() {
    // The reaction to `full` ends at a wait that does not defer; the
    // loop comes back to the deferring wait only in a later reaction.
    let src = "behavior b() {
  loop {
    match await deferring {
      after(1ms)    => ();
      release(self) => return;
      full          => match await { release(self) => return; after(1ms) => (); };
    };
  };
}";
    let codes: Vec<_> = found(src).into_iter().map(|(_, c)| c).collect();
    assert!(!codes.contains(&"full_cycle"), "{codes:?}");
}

#[test]
fn a_guarded_full_does_not_count() {
    let src = "behavior b(never: Bool) {
  match await deferring { release(self) => (); after(1ms) => (); full if never => (); };
}";
    assert_eq!(found(src), [(2, "missing_full")]);
}
