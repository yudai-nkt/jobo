//! Test and scenario blocks (Rules 6.12, 6.13, 10.15, 11.21): checked as
//! hidden declarations.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

/// A complete program: keys K0 and K1, and `body`.
fn program(body: &str) -> String {
    let pre = common::keyboard(2);
    format!(
        "{pre}keymap keys {{ K0 => A; K1 => B; }}\nmain = Firmware {{ hardware: Pad, keymap: keys }};\n{body}"
    )
}

/// The (code, text at the span) of every diagnostic of `src`.
fn found(src: &str) -> Vec<(&'static str, String)> {
    check(src)
        .lines(src)
        .into_iter()
        .map(|l| {
            (
                l.code,
                src[l.span.start as usize..l.span.end as usize].to_string(),
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    found(src).into_iter().map(|(c, _)| c).collect()
}

fn accepted(src: &str) {
    let a = check(src);
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    assert_eq!(a.warnings().count(), 0, "{:?}", a.lines(src));
}

const TV_7_10: &str = "fn inc(x: Int) -> Int { x + 1; }\n\
fn sum3(a: Int, b: Int, c: Int) -> Int { a + b + c; }\n\
test saturation {\n\
  assert inc(Int.MAX) == Int.MAX;\n\
  assert sum3(Int.MAX, 1, -1) == Int.MAX - 1;\n\
  assert sum3(Int.MAX, 0, 0) == Int.MAX;\n\
}\n";

const TV_7_11: &str = "const MODES = 3;\n\
fn next(i: Int) -> Int { (i + 1) % MODES; }\n\
fn half_of(i: Int) -> Int { i / 2; }\n\
test division {\n\
  assert next(2) == 0;\n\
  assert next(-5) == -1;\n\
  assert half_of(-7) == -3;\n\
}\n";

const TV_7_48: &str = "type Tap = { count: Int, last: Option<HostKey> };\n\
test equality {\n\
  assert Tap { count: 1, last: Some(A) } == Tap { count: 1, last: Some(A) };\n\
  assert #{LShift, LCtrl} == #{LCtrl, LShift};\n\
  assert LShift + A != LShift + B;\n\
}\n";

const TV_6_42: &str = "state caps: Bool = false;\n\
fn caps_on() -> Bool involves reads { caps; }\n\
test caps { assert !caps_on(); }\n";

#[test]
fn assertions_are_accepted() {
    accepted(&program(TV_7_10));
    accepted(&program(TV_7_48));
}

#[test]
fn an_assertion_is_a_bool() {
    let src = program("test t { assert 1; }\n");
    let f = found(&src);
    assert_eq!(f, [("type_mismatch", "1".to_string())]);
    for l in check(&src).lines(&src) {
        assert!(!l.message.contains("test#"), "{}", l.message);
    }
}

#[test]
fn an_assertion_is_pure() {
    assert_eq!(
        found(&program(TV_6_42)),
        [("effect_not_allowed_here", "caps_on()".to_string())]
    );
    // An inferred list is not a way around it.
    let inferred = TV_6_42.replace(" involves reads", "");
    assert_eq!(
        found(&program(&inferred)),
        [("effect_not_allowed_here", "caps_on()".to_string())]
    );
}

#[test]
fn a_scenario_keymap_covers_every_key() {
    assert_eq!(
        codes(&program("scenario t { keymap { K0 => A; }; }\n")),
        ["not_exhaustive"]
    );
    accepted(&program("scenario t { keymap { K0 => A; _ => B; }; }\n"));
}

#[test]
fn a_keymap_by_name() {
    accepted(&program(
        "keymap other { _ => A; }\nscenario t { keymap other; }\n",
    ));
    assert_eq!(
        found(&program(
            "fn helper() -> Bool { true; }\nscenario t { keymap helper; }\n"
        )),
        [("not_a_keymap", "helper".to_string())]
    );
}

#[test]
fn mixed_and_duplicate_tests() {
    // A test block holds assertions only: a time in one is a syntax error
    // (Rule 11.21).
    assert_eq!(
        codes(&program("test t { assert true; 0ms press K0; }\n")),
        ["unexpected_token"]
    );
    // A second test of one name is a syntax error (Rule 11.21).
    let src = program("test t { assert true; }\ntest t { assert true; }\n");
    let f = found(&src);
    assert_eq!(f, [("duplicate_test", "t".to_string())]);
    let second = src.rfind("test t").expect("two tests") + 5;
    let l = &check(&src).lines(&src)[0];
    assert_eq!(l.span.start as usize, second);
    // Test and scenario names share one namespace (TV 11.22).
    let src = program("scenario t { at 0 { press K0 } }\ntest t { assert true; }\n");
    assert_eq!(found(&src), [("duplicate_test", "t".to_string())]);
    let second = src.rfind("test t").expect("the test") + 5;
    assert_eq!(check(&src).lines(&src)[0].span.start as usize, second);
}

#[test]
fn a_keyset_in_the_entry_module() {
    assert_eq!(
        codes(&program("scenario t { keyset Ortho; }\n")),
        ["keyset_in_entry_test"]
    );
}

#[test]
fn assertions_without_main() {
    accepted(TV_7_11);
    assert_eq!(
        found(TV_6_42),
        [("effect_not_allowed_here", "caps_on()".to_string())]
    );
}

#[test]
fn a_scenario_without_main_is_left_out() {
    assert_eq!(codes("scenario t { at 0 { press K0 } }\n"), ["left_out"]);
}

// ---- Lowering (Task 2) ----

fn lowered(src: &str) -> jobo_sema::Analysis {
    let a = check(src);
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    a
}

#[test]
fn the_firmware_has_no_test() {
    let a = lowered(&program(
        "fn helper() -> Bool { true; }\ntest t { assert helper(); }\n",
    ));
    let symbols = a.symbols.expect("firmware symbols");
    assert!(
        symbols.functions.iter().all(|f| !f.starts_with("test#")),
        "{:?}",
        symbols.functions
    );
    let tests = a.tests.expect("tests");
    assert_eq!(tests.tests.len(), 1);
    assert_eq!(tests.tests[0].name, "t");
    match &tests.tests[0].kind {
        jobo_ir::TestKind::Assertions(v) => assert_eq!(v.len(), 1),
        k => panic!("{k:?}"),
    }
}

#[test]
fn a_library_function_only_tests_call_is_not_firmware() {
    let a = lowered(&format!(
        "import std.tap_hold.{{first_decided, Verdict}};\n{}",
        program("test t { assert first_decided(Undecided, Held) == Held; }\n")
    ));
    let firmware = a.symbols.expect("firmware symbols");
    assert!(
        !firmware
            .functions
            .iter()
            .any(|f| f.ends_with("first_decided")),
        "{:?}",
        firmware.functions
    );
    let tests = a.tests.expect("tests");
    assert!(
        tests
            .symbols
            .functions
            .iter()
            .any(|f| f.ends_with("first_decided")),
        "{:?}",
        tests.symbols.functions
    );
}

#[test]
fn tests_without_main_are_lowered() {
    let a = lowered(TV_7_10);
    assert!(a.ir.is_none());
    let tests = a.tests.expect("tests");
    match &tests.tests[0].kind {
        jobo_ir::TestKind::Assertions(v) => assert_eq!(v.len(), 3),
        k => panic!("{k:?}"),
    }
}

const TV_6_36: &str = "scenario hold {\n\
  at 0 { press K1 }\n\
  at 200 { expect { kb LCtrl } }\n\
  at 300 {\n\
    release K1\n\
    expect { kb }\n\
  }\n\
}\n";

#[test]
fn a_scenario_is_lowered() {
    let a = lowered(&program(TV_6_36));
    let tests = a.tests.expect("tests");
    let main_keymap = a.ir.expect("firmware").keymap;
    match &tests.tests[0].kind {
        jobo_ir::TestKind::Scenario {
            keymap,
            deferral_capacity,
            scenario,
        } => {
            assert_eq!(*keymap, main_keymap);
            assert_eq!(*deferral_capacity, 16);
            assert_eq!(scenario.lines.len(), 3);
        }
        k => panic!("{k:?}"),
    }
    let a = lowered(&program("scenario t { keymap { _ => A; }; }\n"));
    let firmware_keymap = a.ir.expect("firmware").keymap;
    match &a.tests.expect("tests").tests[0].kind {
        jobo_ir::TestKind::Scenario {
            keymap, scenario, ..
        } => {
            assert_ne!(*keymap, firmware_keymap);
            assert!(scenario.lines.is_empty());
        }
        k => panic!("{k:?}"),
    }
}

#[test]
fn lines_out_of_rule_4_14_order() {
    let src = program(
        "scenario t {\n  at 0 { press K0 }\n  at 50 {\n    press K1\n    release K0\n  }\n}\n",
    );
    let f = found(&src);
    assert_eq!(f, [("same_time_order", "K0".to_string())]);
    let line = src.find("release K0").expect("the line");
    assert!(check(&src).lines(&src)[0].span.start as usize > line);
}

#[test]
fn a_double_press() {
    let src = program(
        "scenario t {\n  at 0 { press K0 }\n  at 10 { press K0 }\n  at 20 { release K0 }\n}\n",
    );
    let l = &check(&src).lines(&src)[0];
    assert_eq!(l.code, "input_alternation");
    assert!(l.span.start as usize > src.find("at 10 { press").expect("the line"));
    assert_eq!(
        codes(&program("scenario t { at 0 { release K0 } }\n")),
        ["input_alternation"]
    );
}

#[test]
fn an_assertion_is_not_a_compile_time_context() {
    // TV 7.44: formed at run time, adding LShift removes it from the
    // suppressed modifiers; in a constant, it is an error (Rule 3.12).
    accepted(
        "fn plus_shift(x: KeyIntent) -> KeyIntent { LShift + x; }\n\
         const NoShift = intent(Delete, suppress: #{LShift});\n\
         test addition_wins { assert plus_shift(NoShift) == LShift + Delete; }\n",
    );
    assert_eq!(
        codes("const Bad = LShift + intent(Delete, suppress: #{LShift});\n"),
        ["intent_conflict"]
    );
}

#[test]
fn a_line_without_input_reports_in_its_block() {
    // Final review, Minor 2: not at the start of the module, but at the
    // `at`'s time.
    let src = program(
        "scenario t {\n  at 10 {\n    press K0\n    expect { kb A }\n  }\n  at 5 { expect { kb } }\n}\n",
    );
    let l = &check(&src).lines(&src)[0];
    assert_eq!(l.code, "time_order");
    assert_eq!(
        l.span.start as usize,
        src.find("at 5").expect("the at") + 3,
        "{l:?}"
    );
}

#[test]
fn a_scenario_without_main_says_so() {
    // Final review, Minor 5: test blocks are implemented; a scenario
    // outside an entry module is not.
    let src = "scenario t { at 0 { press K0 } }\n";
    let l = &check(src).lines(src)[0];
    assert_eq!(l.code, "left_out");
    assert!(
        l.message.contains("a scenario outside an entry module"),
        "{}",
        l.message
    );
}

#[test]
fn a_field_assignment_is_compile_time() {
    // Found by the compile-time against run-time cases: a pure function
    // that assigns a field was not evaluated at compile time (Rule 7.10).
    let body = |b: &str| {
        format!(
            "type P = {{ a: Int, b: Int }};\n\
             fn mk() -> Int {{ var p = P {{ a: 0, b: 0 }}; p.b := {b}; p.b; }}\n\
             const D = mk();\n\
             fn g(x: Int) -> Int {{ x / D; }}\n"
        )
    };
    accepted(&body("2"));
    assert_eq!(codes(&body("0")), ["division_by_zero"]);
}

// ---- Qualified names in timelines (https://github.com/yudai-nkt/jobo/issues/129) ----

#[test]
fn a_timeline_resolves_qualified_names() {
    // A timeline's names are the module's (Rule 10.15), so a built-in
    // constant qualified by its type (Rule 7.17) names it there too.
    accepted(&program(
        "scenario t {\n  at 0 {\n    led HostLed.Caps on\n    press K0\n    expect { kb Modifier.LShift HostKey.A; cc ConsumerControl.VolumeUp }\n  }\n}\n",
    ));
}

#[test]
fn a_qualified_name_that_names_nothing() {
    // `std` is a package, not a module imported as `std`, and the
    // built-in constants are no declaration of it (Rules 10.3, 10.14).
    let src =
        program("scenario t {\n  at 0 {\n    press std.A\n    expect { kb std.LShift }\n  }\n}\n");
    assert_eq!(
        found(&src),
        [
            ("unknown_name", "std.A".to_string()),
            ("unknown_name", "std.LShift".to_string())
        ]
    );
    let lines = check(&src).lines(&src);
    assert!(
        lines[1].message.contains("std.LShift"),
        "{}",
        lines[1].message
    );
    // A name of a type that does not have it.
    assert_eq!(
        found(&program(
            "scenario t { at 0 { expect { kb HostKey.LShift } } }\n"
        )),
        [("unknown_name", "HostKey.LShift".to_string())]
    );
}

#[test]
fn a_qualified_name_of_the_wrong_kind() {
    // A host key is no input source, and a key no host key.
    assert_eq!(
        found(&program("scenario t { at 0 { press HostKey.A } }\n")),
        [("unknown_name", "HostKey.A".to_string())]
    );
    assert_eq!(
        found(&program(
            "scenario t { at 0 { expect { cc HostKey.A } } }\n"
        )),
        [("unknown_name", "HostKey.A".to_string())]
    );
    assert_eq!(
        found(&program("scenario t { at 0 { expect { kb K0 } } }\n")),
        [("unknown_name", "K0".to_string())]
    );
}

#[test]
fn a_shadowed_built_in_is_written_qualified() {
    // The module's own `A` hides the built-in (Rule 7.17): `kb A` names
    // the constant, which is no host key; `kb HostKey.A` names the key.
    let src = |expect: &str| {
        format!(
            "{}const A: Int = 1;\nkeymap keys {{ _ => HostKey.A; }}\n\
             main = Firmware {{ hardware: Pad, keymap: keys }};\n\
             scenario t {{ at 0 {{ press K0; expect {{ kb {expect} }} }} }}\n",
            common::keyboard(1)
        )
    };
    assert!(check(&src("HostKey.A")).is_accepted());
    assert_eq!(codes(&src("A")), ["unknown_name"]);
}
