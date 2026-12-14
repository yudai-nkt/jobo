//! Scenario lines (Rule 11.21), resolved against a program's symbols.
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
    let got = lines("0ms press K0; 30ms release K0 expect kb{};");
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
    // Duration literals have no fractions; a case's `0.5` (ms) is written
    // `500us` by the runner (Review Focus 1, Task 4).
    assert_eq!(lines("500us;")[0].at, 500);
    assert_eq!(lines("1us;")[0].at, 1);
}

#[test]
fn reports_steps_leds_and_indicators() {
    let got = lines(
        "1ms step(E0, ccw) expect kb{LCtrl + C}, cc{VolumeUp};\n\
         2ms led(Caps, on) expect ind(CapsInd, on);\n\
         3ms expect bootloader;",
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
    let err = jobo_sema::scenario(&symbols(), "3ms press K9;").unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].code, "unknown_name");
}

#[test]
fn times_go_forward() {
    // Final review, Important 2 (Rule 6.12): it panicked in the runtime.
    let err = jobo_sema::scenario(&symbols(), "10ms press K0;\n5ms release K0;").unwrap_err();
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
        errors("0ms press K0; 50ms press K1; 50ms release K0;"),
        ["same_time_order"]
    );
    // Host events, releases, steps, then presses.
    assert_eq!(
        errors(
            "0ms press K1; 10ms led(Caps, on); 10ms release K1; 10ms step(E0, cw); 10ms press K0;"
        ),
        Vec::<&str>::new()
    );
}

#[test]
fn presses_and_releases_alternate() {
    assert_eq!(
        errors("0ms press K0; 10ms press K0; 20ms release K0;"),
        ["input_alternation"]
    );
    assert_eq!(errors("0ms release K0;"), ["input_alternation"]);
}
