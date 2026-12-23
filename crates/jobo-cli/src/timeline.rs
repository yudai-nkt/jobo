//! Writing a timeline (Rules 6.13, 11.21): times in milliseconds, inputs
//! and outputs as node text.

use jobo_ir::builtin_constants::{CONSUMER_CONTROLS, HOST_KEYS, HOST_LEDS, MODIFIERS};
use jobo_ir::{Expected, ScenarioInput, Symbols};

/// An input as a node of a timeline: `press K0`, `step E0 cw`,
/// `led Caps on`, `suspend`. Keys and encoders carry the names the
/// program's keyset gives them.
pub fn input_text(symbols: &Symbols, i: ScenarioInput) -> String {
    fn name(names: &[String], n: u16) -> &str {
        names.get(n as usize).map_or("?", String::as_str)
    }
    let word = |on: bool, yes: &'static str, no: &'static str| if on { yes } else { no };
    match i {
        ScenarioInput::Press(k) => format!("press {}", name(&symbols.keys, k)),
        ScenarioInput::Release(k) => format!("release {}", name(&symbols.keys, k)),
        ScenarioInput::Step(e, cw) => format!(
            "step {} {}",
            name(&symbols.encoders, e),
            word(cw, "cw", "ccw")
        ),
        ScenarioInput::Led(l, on) => format!(
            "led {} {}",
            HOST_LEDS.get(l as usize).copied().unwrap_or("?"),
            word(on, "on", "off")
        ),
        ScenarioInput::Suspend => "suspend".into(),
        ScenarioInput::Resume => "resume".into(),
    }
}

/// An output as a node of a timeline: `kb LShift A` (modifiers first),
/// `kb` for the empty report, `cc VolumeUp`, `ind CapsInd on`,
/// `bootloader`, `reset`.
pub fn output_text(symbols: &Symbols, e: &Expected) -> String {
    let join = |head: &str, names: Vec<&str>| {
        let mut s = head.to_string();
        for n in names {
            s.push(' ');
            s.push_str(n);
        }
        s
    };
    match e {
        Expected::Kb { mods, keys } => join(
            "kb",
            (0..8)
                .filter(|m| mods & (1 << m) != 0)
                .map(|m| MODIFIERS[m])
                .chain(keys.iter().map(|&k| HOST_KEYS[k as usize]))
                .collect(),
        ),
        Expected::Cc(cs) => join(
            "cc",
            cs.iter().map(|&c| CONSUMER_CONTROLS[c as usize]).collect(),
        ),
        Expected::Ind(i, on) => {
            let name = symbols
                .indicators
                .get(*i as usize)
                .map_or("?", String::as_str);
            format!("ind {name} {}", if *on { "on" } else { "off" })
        }
        Expected::Bootloader => "bootloader".into(),
        Expected::Reset => "reset".into(),
    }
}

/// A timeline as text: for each `(time in us, inputs, outputs)` one `at`
/// node. An `at` with one input and no output is on one line, any other
/// has a line for each input and one `expect` with the outputs.
pub fn write_timeline(lines: &[(u64, Vec<String>, Vec<String>)]) -> String {
    let mut out = String::new();
    for (t, inputs, outputs) in lines {
        out.push_str("at ");
        out.push_str(&ms(*t));
        if let ([one], []) = (inputs.as_slice(), outputs.as_slice()) {
            out.push_str(" { ");
            out.push_str(one);
            out.push_str(" }\n");
            continue;
        }
        out.push_str(" {\n");
        for i in inputs {
            out.push_str("    ");
            out.push_str(i);
            out.push('\n');
        }
        if !outputs.is_empty() {
            out.push_str("    expect { ");
            out.push_str(&outputs.join("; "));
            out.push_str(" }\n");
        }
        out.push_str("}\n");
    }
    out
}

/// A time in µs as a timeline writes it: whole milliseconds without a
/// fraction (`120`), otherwise up to three fraction digits with trailing
/// zeros dropped (`25.001`, `0.5`).
pub fn ms(micros: u64) -> String {
    let (whole, frac) = (micros / 1_000, micros % 1_000);
    if frac == 0 {
        return whole.to_string();
    }
    let digits = format!("{frac:03}");
    format!("{whole}.{}", digits.trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::{input_text, ms, output_text, write_timeline};
    use jobo_ir::builtin_constants::{CONSUMER_CONTROLS, HOST_KEYS, HOST_LEDS, index};
    use jobo_ir::{Expected, ScenarioInput, Symbols};

    fn symbols() -> Symbols {
        Symbols {
            keys: vec!["K0".into(), "K1".into()],
            encoders: vec!["E0".into()],
            indicators: vec!["CapsInd".into()],
            ..Symbols::default()
        }
    }

    #[test]
    fn every_input_as_node_text() {
        let caps = index(HOST_LEDS, "Caps").unwrap() as u8;
        let table = [
            (ScenarioInput::Press(1), "press K1"),
            (ScenarioInput::Release(0), "release K0"),
            (ScenarioInput::Step(0, true), "step E0 cw"),
            (ScenarioInput::Step(0, false), "step E0 ccw"),
            (ScenarioInput::Led(caps, true), "led Caps on"),
            (ScenarioInput::Led(caps, false), "led Caps off"),
            (ScenarioInput::Suspend, "suspend"),
            (ScenarioInput::Resume, "resume"),
        ];
        for (input, text) in table {
            assert_eq!(input_text(&symbols(), input), text);
        }
    }

    #[test]
    fn every_output_as_node_text() {
        let a = index(HOST_KEYS, "A").unwrap() as u8;
        let b = index(HOST_KEYS, "B").unwrap() as u8;
        let shift = index(jobo_ir::builtin_constants::MODIFIERS, "LShift").unwrap();
        let ctrl = index(jobo_ir::builtin_constants::MODIFIERS, "LCtrl").unwrap();
        let up = index(CONSUMER_CONTROLS, "VolumeUp").unwrap() as u16;
        let mute = index(CONSUMER_CONTROLS, "Mute").unwrap() as u16;
        let kb = |mods, keys: &[u8]| Expected::Kb {
            mods,
            keys: keys.to_vec(),
        };
        let table = [
            (kb(0, &[]), "kb"),
            (kb(0, &[a]), "kb A"),
            (kb(1 << ctrl | 1 << shift, &[a, b]), "kb LCtrl LShift A B"),
            (Expected::Cc(vec![]), "cc"),
            (Expected::Cc(vec![up, mute]), "cc VolumeUp Mute"),
            (Expected::Ind(0, true), "ind CapsInd on"),
            (Expected::Ind(0, false), "ind CapsInd off"),
            (Expected::Bootloader, "bootloader"),
            (Expected::Reset, "reset"),
        ];
        for (e, text) in table {
            assert_eq!(output_text(&symbols(), &e), text);
        }
    }

    #[test]
    fn at_nodes() {
        let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let lines = [
            (0, v(&["press K0"]), v(&[])),
            (120_000, v(&["release K0"]), v(&["kb A", "kb"])),
            (200_000, v(&[]), v(&["kb LCtrl"])),
        ];
        assert_eq!(
            write_timeline(&lines),
            "at 0 { press K0 }\nat 120 {\n    release K0\n    expect { kb A; kb }\n}\nat 200 {\n    expect { kb LCtrl }\n}\n"
        );
    }

    #[test]
    fn times_in_milliseconds() {
        assert_eq!(ms(0), "0");
        assert_eq!(ms(500), "0.5");
        assert_eq!(ms(120_000), "120");
        assert_eq!(ms(25_001), "25.001");
        assert_eq!(ms(1_500), "1.5");
    }
}
