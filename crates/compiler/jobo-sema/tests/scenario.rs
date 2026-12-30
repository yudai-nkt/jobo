//! Timelines (Rule 11.21), resolved in the entry module's names.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use jobo_ir::{Expected, Scenario, ScenarioInput, ScenarioLine};
use jobo_sema::{Analysis, Line};

/// A keyboard of keys K0 and K1, encoder E0 and indicator CapsInd.
const PROGRAM: &str = "import intrinsic.mcu;\n\
board Bd { mcu: mcu.Virtual; pins { D0 = P0; D1 = P1; D6 = P6; D7 = P7; D9 = P9; }; }\n\
hardware Pad {\n\
  board: Bd;\n\
  keys { K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); };\n\
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);\n\
  indicator CapsInd = led(D9, lit: High);\n\
  debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
  host: usb();\n\
}\n\
bind CapsInd = host.caps_lock;\n\
keymap keys { K0 => A; K1 => B; E0.cw => VolumeUp; E0.ccw => VolumeDown; }\n\
main = Firmware { hardware: Pad, keymap: keys };\n";

fn analysis() -> Analysis {
    let a = common::check(PROGRAM);
    assert!(a.is_accepted(), "{:?}", a.lines(PROGRAM));
    a
}

fn scenario(src: &str) -> Result<Scenario, Vec<Line>> {
    analysis().scenario(src)
}

fn lines(src: &str) -> Vec<ScenarioLine> {
    match scenario(src) {
        Ok(Scenario { lines }) => lines,
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn inputs_and_expectations() {
    let got = lines("at 0 { press K0 }\nat 30 {\n  release K0\n  expect { kb }\n}");
    assert_eq!(
        got,
        [
            ScenarioLine {
                at: 0,
                input: Some(ScenarioInput::Press(0)),
                expect: vec![]
            },
            ScenarioLine {
                at: 30_000,
                input: Some(ScenarioInput::Release(0)),
                expect: vec![Expected::Kb {
                    mods: 0,
                    keys: vec![]
                }]
            },
        ]
    );
}

#[test]
fn microseconds() {
    // Times are milliseconds with up to three decimals.
    assert_eq!(lines("at 0.5 { expect { kb } }")[0].at, 500);
    assert_eq!(lines("at 0.001 { expect { kb } }")[0].at, 1);
}

#[test]
fn reports_steps_leds_and_indicators() {
    let got = lines(
        "at 1 {\n  step E0 ccw\n  expect { kb LCtrl C; cc VolumeUp }\n}\n\
         at 2 {\n  led Caps on\n  expect { ind CapsInd on }\n}\n\
         at 3 { expect { bootloader } }",
    );
    assert_eq!(got[0].input, Some(ScenarioInput::Step(0, false)));
    // `C` is host key 2, `LCtrl` modifier bit 0, `VolumeUp` control 0.
    assert_eq!(
        got[0].expect,
        [
            Expected::Kb {
                mods: 1,
                keys: vec![2]
            },
            Expected::Cc(vec![0])
        ]
    );
    assert_eq!(got[1].input, Some(ScenarioInput::Led(1, true)));
    assert_eq!(got[1].expect, [Expected::Ind(0, true)]);
    assert_eq!(
        got[2],
        ScenarioLine {
            at: 3_000,
            input: None,
            expect: vec![Expected::Bootloader]
        }
    );
}

#[test]
fn an_unknown_name() {
    let err = scenario("at 3 { press K9 }").unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].code, "unknown_name");
}

#[test]
fn times_go_forward() {
    // Final review, Important 2 (Rule 6.13): it panicked in the runtime.
    let err = scenario("at 10 { press K0 }\nat 5 { release K0 }").unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].code, "time_order");
}

fn errors(src: &str) -> Vec<&'static str> {
    match scenario(src) {
        Ok(_) => Vec::new(),
        Err(e) => e.iter().map(|l| l.code).collect(),
    }
}

#[test]
fn rule_4_14_order_at_one_time() {
    assert_eq!(
        errors("at 0 { press K0 }\nat 50 { press K1; release K0 }"),
        ["same_time_order"]
    );
    // Host events, releases, steps, then presses.
    assert_eq!(
        errors("at 0 { press K1 }\nat 10 { led Caps on; release K1; step E0 cw; press K0 }"),
        Vec::<&str>::new()
    );
}

#[test]
fn presses_and_releases_alternate() {
    assert_eq!(
        errors("at 0 { press K0 }\nat 10 { press K0 }\nat 20 { release K0 }"),
        ["input_alternation"]
    );
    assert_eq!(errors("at 0 { release K0 }"), ["input_alternation"]);
}

#[test]
fn two_inputs_in_one_at_are_two_lines() {
    let got = lines("at 0 { press K0 }\nat 50 {\n  release K0\n  press K1\n  expect { kb A }\n}");
    let kb_a = Expected::Kb {
        mods: 0,
        keys: vec![0],
    };
    assert_eq!(
        got[1..],
        [
            ScenarioLine {
                at: 50_000,
                input: Some(ScenarioInput::Release(0)),
                expect: vec![]
            },
            ScenarioLine {
                at: 50_000,
                input: Some(ScenarioInput::Press(1)),
                expect: vec![kb_a]
            },
        ]
    );
}

/// The (code, text at the span) of every error of `src`.
fn found(src: &str) -> Vec<(&'static str, &str)> {
    match scenario(src) {
        Ok(_) => Vec::new(),
        Err(e) => e
            .iter()
            .map(|l| (l.code, &src[l.span.start as usize..l.span.end as usize]))
            .collect(),
    }
}

#[test]
fn an_at_time_not_greater_is_an_error() {
    // Review Focus 3: the same time twice, at the second `at`'s time.
    let src = "at 10 { press K0 }\nat 10.000 { release K0 }";
    let err = scenario(src).unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].code, "time_order");
    assert_eq!(err[0].span.start as usize, src.find("10.000").unwrap());
    assert_eq!(found(src), [("time_order", "10.000")]);
    // An earlier time after a later one.
    assert_eq!(
        found("at 20 { press K0 }\nat 10 { release K0 }"),
        [("time_order", "10")]
    );
}

#[test]
fn same_time_order_is_still_checked() {
    assert_eq!(
        found("at 0 { press K0 }\nat 50 { press K1; release K0 }"),
        [("same_time_order", "K0")]
    );
}

#[test]
fn a_syntax_error_is_reported() {
    // Vector notation in a scenario (Review Focus 4).
    assert_eq!(
        found("physical 0 { closes K0 }"),
        [("unknown_node", "physical")]
    );
    assert_eq!(found("at 0 { press K0 release K0 }")[0].0, "node_end");
}

#[test]
fn the_empty_timeline() {
    assert_eq!(lines(""), []);
    assert_eq!(lines("// nothing happens\n"), []);
}

// ---- Qualified names (https://github.com/yudai-nkt/jobo/issues/129) ----

#[test]
fn qualified_names_resolve_as_bare_ones() {
    // A built-in constant qualified by its type (Rule 7.17) is the same
    // constant; a name is resolved as in the entry module (Rule 10.5).
    let bare = "at 1 {\n  led Caps on\n  step E0 ccw\n  expect { kb LCtrl C; cc VolumeUp; ind CapsInd on }\n}";
    let qualified = "at 1 {\n  led HostLed.Caps on\n  step E0 ccw\n  expect { kb Modifier.LCtrl HostKey.C; cc ConsumerControl.VolumeUp; ind CapsInd on }\n}";
    assert_eq!(lines(qualified), lines(bare));
}

#[test]
fn a_qualified_name_that_names_nothing_is_an_error() {
    // `std` is a package, not a module imported as `std`; the built-in
    // constants are no declaration of it (Rules 10.3, 10.14).
    let src = "at 0 {\n  press std.A\n  expect { kb std.LShift }\n}";
    assert_eq!(
        found(src),
        [("unknown_name", "std.A"), ("unknown_name", "std.LShift")]
    );
    let err = scenario(src).unwrap_err();
    assert!(err[0].message.contains("`std.A`"), "{}", err[0].message);
    assert!(
        err[1].message.contains("`std.LShift`"),
        "{}",
        err[1].message
    );
    assert_eq!(
        found("at 0 { step Pad.E9 cw }"),
        [("unknown_name", "Pad.E9")]
    );
}

#[test]
fn a_name_of_the_wrong_kind_is_an_error() {
    // A key is pressed, an encoder stepped, a host LED changed; a report
    // holds host keys and modifiers, or consumer controls.
    assert_eq!(found("at 0 { press E0 }"), [("unknown_name", "E0")]);
    assert_eq!(found("at 0 { step K0 cw }"), [("unknown_name", "K0")]);
    assert_eq!(
        found("at 0 { led HostKey.A on }"),
        [("unknown_name", "HostKey.A")]
    );
    assert_eq!(
        found("at 0 { expect { kb ConsumerControl.Mute } }"),
        [("unknown_name", "ConsumerControl.Mute")]
    );
    assert_eq!(found("at 0 { expect { cc A } }"), [("unknown_name", "A")]);
    assert_eq!(
        found("at 0 { expect { ind K0 on } }"),
        [("unknown_name", "K0")]
    );
}

#[test]
fn the_entry_module_shadows_a_built_in_in_a_timeline() {
    // A timeline apart from any module sees the entry module's names
    // (Rule 10.15), so the module's own `A` hides the built-in one, which
    // is then written qualified (Rule 7.17).
    let program = PROGRAM
        .replace("K0 => A;", "K0 => HostKey.A;")
        .replace("main = ", "const A: Int = 1;\nmain = ");
    let a = common::check(&program);
    assert!(a.is_accepted(), "{:?}", a.lines(&program));
    let bare = "at 0 { expect { kb A } }";
    let err = a.scenario(bare).unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].code, "unknown_name");
    assert_eq!(
        &bare[err[0].span.start as usize..err[0].span.end as usize],
        "A"
    );
    assert!(a.scenario("at 0 { expect { kb HostKey.A } }").is_ok());
}
