//! Timelines (Rule 11.21), resolved against a program's symbols.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_ir::{Expected, Scenario, ScenarioInput, ScenarioLine, Symbols};

fn symbols() -> Symbols {
    Symbols {
        keys: vec!["K0".into(), "K1".into()],
        encoders: vec!["E0".into()],
        indicators: vec!["CapsInd".into()],
        ..Symbols::default()
    }
}

fn lines(src: &str) -> Vec<ScenarioLine> {
    match jobo_sema::scenario(&symbols(), src) {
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
    let err = jobo_sema::scenario(&symbols(), "at 3 { press K9 }").unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].code, "unknown_name");
}

#[test]
fn times_go_forward() {
    // Final review, Important 2 (Rule 6.13): it panicked in the runtime.
    let err =
        jobo_sema::scenario(&symbols(), "at 10 { press K0 }\nat 5 { release K0 }").unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].code, "time_order");
}

fn errors(src: &str) -> Vec<&'static str> {
    match jobo_sema::scenario(&symbols(), src) {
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
    match jobo_sema::scenario(&symbols(), src) {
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
    let err = jobo_sema::scenario(&symbols(), src).unwrap_err();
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
