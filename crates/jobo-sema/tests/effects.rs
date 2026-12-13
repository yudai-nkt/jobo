//! Effects (Rules 6.1–6.5, 6.9, 7.14). Older tests check some vectors
//! that use shared state with `host` in its place.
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

/// Keys K0, K1, an indicator CapsInd, a keymap `keys` whose entries are
/// `entries` (on line 11), then `rest` from line 12.
fn program(entries: &str, rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D1 = P1; D2 = P2; D3 = P3; D9 = P9; }}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); K2 = direct(D1, active: Low); }};\n\
           indicator CapsInd = led(D9, lit: High);\n\
           layout {{ K0 K1 K2; }};\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();\n\
         }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n\
         keymap keys {{ {entries} _ => A; }}\n\
         {rest}{bind}",
        // Every indicator has one binding (Rule 4.25); after `rest`, so
        // line numbers stay.
        bind = if rest.contains("bind CapsInd") {
            ""
        } else {
            "\nbind CapsInd = host.caps_lock;"
        }
    )
}

/// A tap-hold without deferring (a later step): its own code waits.
const TOH: &str = "behavior toh(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
  match await { release(self) => (); after(d) => (); };\n\
}\n";

#[test]
fn tv_6_1_an_effect_kind_that_does_not_exist() {
    assert_eq!(
        found("fn log(x: HostKey) involves prints { }"),
        [(1, "unknown_effect")]
    );
    // A parameter that is not a behavior is not an effect either.
    assert_eq!(
        found("fn log(x: HostKey) involves x { }"),
        [(1, "unknown_effect")]
    );
}

#[test]
fn tv_6_2_a_call_of_a_function_with_an_unlisted_effect() {
    let src = "fn shifted() -> Bool involves host { host.caps_lock; }\n\
               fn pick(x: HostKey) -> KeyIntent involves claim {\n\
                 if shifted() { LShift + x; } else { x; };\n\
               }";
    assert_eq!(found(src), [(3, "effect_not_listed")]);
}

#[test]
fn a_behavior_performs_what_its_list_does_not_say() {
    let src = "behavior w() involves claim {\n\
                 match await { release(self) => (); };\n\
               }";
    assert_eq!(found(src), [(2, "effect_not_listed")]);
}

#[test]
fn tv_6_4_effects_of_behavior_values_with_behavior_arguments() {
    let src = program(
        "K0 => toh(tap: A, hold: LCtrl, term: 200ms);\n\
         K1 => toh(tap: A, hold: toh(tap: B, hold: C, term: 500ms), term: 200ms);",
        TOH,
    );
    assert_eq!(found(&src), []);
}

#[test]
fn tv_6_6_a_keymap_calls_a_function_with_effects() {
    let src = program(
        "K0 => letter();",
        "fn letter() -> KeyIntent involves host { if host.caps_lock { LShift + A; } else { A; }; }",
    );
    assert_eq!(found(&src), [(11, "effect_not_allowed_here")]);
}

#[test]
fn an_inferred_list_reaches_the_keymap_through_calls() {
    let src = program(
        "K0 => if upper() { B; } else { C; };",
        "fn caps() { host.caps_lock; }\nfn upper() -> Bool { caps(); }",
    );
    assert_eq!(found(&src), [(11, "effect_not_allowed_here")]);
}

#[test]
fn tv_6_8_a_binding_calls_a_function_with_effects() {
    let src = program(
        "",
        "fn lower_on() -> Bool involves host { host.caps_lock; }\nbind CapsInd = lower_on();",
    );
    assert_eq!(found(&src), [(13, "effect_not_allowed_here")]);
    // Host state itself is an argument the language gives a binding.
    assert_eq!(found(&program("", "bind CapsInd = host.caps_lock;")), []);
}

#[test]
fn tv_6_9_a_function_that_waits() {
    let src = program(
        "",
        "fn wait_k0() involves await { match await { press(K0) => (); }; }",
    );
    let f = found(&src);
    assert!(!f.is_empty());
    assert!(
        f.iter().all(|&d| d == (12, "effect_not_allowed_here")),
        "{f:?}"
    );
    // Inferred: the wait itself is where it is said.
    assert_eq!(
        found(&program(
            "",
            "fn wait_k0() { match await { press(K0) => (); }; }"
        )),
        [(12, "effect_not_allowed_here")]
    );
}

#[test]
fn tv_6_10_a_function_that_enters_the_bootloader() {
    let src = "fn boot() involves system {\n\
                 bootloader();\n\
               }\n\
               behavior b() involves await, claim {\n\
                 match await { release(self) => { boot(); claim A; }; };\n\
               }";
    let f = found(src);
    assert!(f.contains(&(1, "effect_not_allowed_here")), "{f:?}");
    assert!(f.contains(&(5, "effect_not_listed")), "{f:?}");
    assert!(f.iter().all(|&(line, _)| line != 4), "{f:?}");
}

#[test]
fn tv_6_13_building_a_behavior_value_performs_nothing() {
    let src = program(
        "K0 => toh(tap: Space, hold: hostly(), term: 200ms);",
        &format!(
            "{TOH}behavior hostly() involves await, host {{\n\
               if host.caps_lock {{ match await {{ release(self) => (); }}; }};\n\
             }}"
        ),
    );
    assert_eq!(found(&src), []);
}

#[test]
fn tv_6_14_a_function_that_returns_a_behavior_is_pure() {
    let src = program(
        "K0 => hrm(S, LAlt);",
        &format!(
            "{TOH}fn hrm(k: HostKey, m: Modifier) -> Behavior {{ toh(tap: k, hold: m, term: 200ms); }}"
        ),
    );
    assert_eq!(found(&src), []);
}

#[test]
fn tv_6_15_code_after_bootloader() {
    let src = "behavior boot_then_claim() involves claim, system {\n\
                 bootloader();\n\
                 claim A;\n\
               }";
    assert_eq!(found(src), [(3, "after_bootloader")]);
    let reset = "behavior r() involves claim, system {\n\
                   reset();\n\
                   claim A;\n\
                 }";
    assert_eq!(found(reset), [(3, "after_bootloader")]);
}

#[test]
fn review_focus_5_only_the_containing_block_is_checked() {
    let src = "behavior b() involves claim, system, host {\n\
                 if host.caps_lock { bootloader(); };\n\
                 claim A;\n\
               }";
    assert_eq!(found(src), []);
    let nested = "behavior b() involves claim, system, host {\n\
                    if host.caps_lock { bootloader(); claim A; };\n\
                  }";
    assert_eq!(found(nested), [(2, "after_bootloader")]);
}

#[test]
fn tv_6_18_a_parameter_that_returns_a_behavior() {
    // Function types are a later step (Rule 7.26): the program is
    // rejected before Rule 6.3 is asked.
    let f = found(
        "behavior make_then(make m: (HostKey) -> Behavior) involves await, m { match await { release(self) => (); }; }",
    );
    assert!(f.contains(&(1, "left_out")), "{f:?}");
}

#[test]
fn tv_6_19_a_record_of_behaviors_as_one_parameter() {
    let src = program(
        "K0 => dance3(steps: Steps { first: A, second: B, third: bootloader() });",
        "type Steps = { first: Behavior, second: Behavior, third: Behavior };\n\
         behavior dance3(steps s: Steps) involves await, s { match await { release(self) => (); }; }",
    );
    assert_eq!(found(&src), []);
}

#[test]
fn tv_6_20_a_helper_function_that_claims() {
    let src = "fn type_word(k1: HostKey, k2: HostKey) involves claim { claim k1; end k1; claim k2; end k2; }\n\
               behavior ab() involves await, claim {\n\
                 match await { release(self) => type_word(A, B); };\n\
               }";
    assert_eq!(found(src), []);
}

#[test]
fn tv_7_6_inference_inside_a_module() {
    let src = "fn shifted(k: HostKey) -> KeyIntent { LShift + k; }\n\
               fn pair(x) { let y = shifted(x); y; }";
    assert_eq!(found(src), []);
}

#[test]
fn a_behavior_parameter_may_be_listed() {
    assert_eq!(
        found(
            "behavior x(t: Behavior) involves await, t { match await { release(self) => (); }; }"
        ),
        []
    );
}

// ---- Final review of milestone 2, plan 1 ----

#[test]
fn a_guard_performs_no_effect_but_reads() {
    // Rule 5.3: a wait's guard may read shared state and must perform no
    // other effect, also through the functions it calls.
    let src = "fn f() -> Bool involves claim {\n  tap A;\n  true;\n}\n\
               behavior b() {\n  match await { release(self) if f() => tap B; };\n}";
    assert_eq!(found(src), [(6, "effect_not_allowed_here")]);
    let inline =
        "behavior b() {\n  match await { release(self) if { claim A; end A; true; } => (); };\n}";
    assert_eq!(found(inline), [(2, "effect_not_allowed_here")]);
    let timeout = "fn f() -> Bool involves claim { tap A; true; }\n\
                   behavior b() {\n  match await { after(10ms) if f() => (); };\n}";
    assert_eq!(found(timeout), [(3, "effect_not_allowed_here")]);
}

#[test]
fn a_function_does_not_tap_a_behavior() {
    // Rule 6.5: tapping a behavior occurs only in a behavior's body.
    let src = "behavior nothing() { }\nfn g() {\n  tap nothing();\n}";
    assert_eq!(found(src), [(3, "tap_in_function")]);
    let param = "fn f(x: Behavior) involves x {\n  tap x;\n}";
    assert_eq!(found(param), [(2, "tap_in_function")]);
    // Tapping an output item is a claim, which a function may do.
    assert_eq!(found("fn h() involves claim { tap A; }"), []);
}

/// `found` without `left_out`: the lowering of a complete program is not
/// what these tests are about.
fn checked(src: &str) -> Vec<(u32, &'static str)> {
    found(src)
        .into_iter()
        .filter(|(_, c)| *c != "left_out")
        .collect()
}

#[test]
fn tv_6_2_a_binding_calls_a_function_that_reads_state() {
    // TV 6.2's `pick` is pure because it is exported without a list;
    // `export` comes later, so a binding, which may call only pure
    // functions (Rule 6.5), stands in for it.
    let src = program(
        "",
        "state caps: Bool = false;\n\
         fn shifted() -> Bool involves reads { caps; }\n\
         bind CapsInd = shifted();",
    );
    assert_eq!(checked(&src), [(14, "effect_not_allowed_here")]);
}

#[test]
fn tv_6_3_a_behavior_writes_state_without_saying_so() {
    let src = "type Layer = Base | Nav | Sym;\n\
               state layer: Layer = Base;\n\
               behavior latch() involves await { layer := Nav; match await { release(self) => (); }; }";
    assert_eq!(found(src), [(3, "effect_not_listed")]);
}

#[test]
fn an_assignment_place_is_not_a_read() {
    let src = "state x: Bool = false;\n\
               behavior w() involves writes { x := true; }\n\
               behavior r() involves reads { if x { }; }\n\
               behavior w2() involves reads { x := true; }\n\
               behavior r2() involves writes { if x { }; }";
    assert_eq!(
        found(src),
        [(4, "effect_not_listed"), (5, "effect_not_listed")]
    );
}

#[test]
fn a_scoped_write_is_writes() {
    let src = "state x: Bool = false;\n\
               behavior w() involves await { scoped x := true; match await { release(self) => (); }; }\n\
               behavior ok() involves writes { scoped x := true; }";
    assert_eq!(found(src), [(2, "effect_not_listed")]);
}

#[test]
fn base_value_is_reads() {
    let src = "state x: Bool = false;\n\
               behavior b() involves await { if base_value(x) { }; match await { release(self) => (); }; }\n\
               fn ok() -> Bool involves reads { base_value(x); }";
    assert_eq!(found(src), [(2, "effect_not_listed")]);
}

#[test]
fn the_keymap_and_bindings_read_state_freely() {
    // Rules 3.8, 6.5: the language gives them shared state.
    let src = program(
        "K0 => if lower { B; } else { C; }; K1 => if base_value(lower) { B; } else { C; };",
        "state lower: Bool = false;\nbind CapsInd = lower;",
    );
    assert_eq!(checked(&src), []);
}

#[test]
fn a_keymap_cannot_write() {
    let src = program(
        "K0 => pick();",
        "state lower: Bool = false;\nfn pick() -> Behavior involves writes { lower := true; A; }",
    );
    assert_eq!(checked(&src), [(11, "effect_not_allowed_here")]);
}

#[test]
fn a_guard_may_read_state() {
    let src = "state lower: Bool = false;\n\
               behavior g() involves await, reads { match await { press(self) if lower => (); release(self) => (); }; }";
    assert_eq!(found(src), []);
}
