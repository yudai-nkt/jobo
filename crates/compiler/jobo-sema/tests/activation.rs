//! Taking presses and lingering behaviors (Rules 5.5, 5.14).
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

/// Keys K0, K1, K2; a keymap whose entries are `entries` (line 10), then
/// `rest` from line 11.
fn program(entries: &str, rest: &str) -> String {
    format!(
        "import intrinsic.mcu;\n\
         board Bd {{ mcu: mcu.Virtual; pins {{ D1 = P1; D2 = P2; D3 = P3; }}; }}\n\
         hardware Pad {{\n\
           board: Bd;\n\
           keys {{ K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); K2 = direct(D1, active: Low); }};\n\
           layout {{ K0 K1 K2; }};\n\
           debounce: debounce(press: eager(5ms), release: eager(5ms)); host: usb();\n\
         }}\n\
         main = Firmware {{ hardware: Pad, keymap: keys }};\n\
         keymap keys {{ {entries} _ => A; }}\n\
         {rest}"
    )
}

const ONE_SHOT: &str = "behavior one_shot(m: Modifier) involves await, claim {\n\
  match await { release(self) => (); };\n\
  claim m;\n\
  match await {\n\
    press(self)  => { take; end m; };\n\
    press(other) => {\n\
      match await {\n\
        release(other) => end m;\n\
        press(self)    => { take; end m; };\n\
      };\n\
    };\n\
  };\n\
}";

#[test]
fn tv_5_26_a_lingering_behavior_that_waits_for_its_keys_press() {
    let src = program("K0 => one_shot(LShift);", ONE_SHOT);
    assert_eq!(found(&src), []);
    // Without the inner `press(self)` arm (the wait on line 17).
    let without = ONE_SHOT.replace("press(self)    => { take; end m; };\n", "");
    assert_ne!(without, ONE_SHOT);
    let src = program("K0 => one_shot(LShift);", &without);
    assert_eq!(found(&src), [(17, "lingering_without_press")]);
}

#[test]
fn tv_5_31_lingering_without_waiting_for_the_keys_press() {
    let late = "behavior late() involves await, claim {\n\
                  match await { release(self) => (); };\n\
                  match await { after(500ms) => claim A; };\n\
                }";
    assert_eq!(
        found(&program("K0 => late();", late)),
        [(13, "lingering_without_press")]
    );
    // A behavior the keymap cannot start has no input source.
    assert_eq!(found(&program("", late)), []);
}

#[test]
fn a_press_of_the_key_must_be_taken_or_finish() {
    let ignored = "behavior ignore() involves await {\n\
                     match await { release(self) => (); };\n\
                     match await { press(self) => (); };\n\
                     match await { after(1s) => (); };\n\
                   }";
    assert_eq!(
        found(&program("K0 => ignore();", ignored)),
        [(14, "lingering_without_press")]
    );
    let finished = "behavior done() involves await {\n\
                      match await { release(self) => (); };\n\
                      match await { press(self) => (); };\n\
                    }";
    assert_eq!(found(&program("K0 => done();", finished)), []);
}

#[test]
fn a_loop_is_followed_round() {
    let looping = "behavior again() involves await {\n\
                     loop {\n\
                       match await { release(self) => (); after(1s) => return; };\n\
                     };\n\
                   }";
    assert_eq!(
        found(&program("K0 => again();", looping)),
        [(13, "lingering_without_press")]
    );
}

#[test]
fn tv_5_32_taking_a_release() {
    assert_eq!(
        found(&program(
            "",
            "behavior grab() involves await { match await { release(other) => take; }; }"
        )),
        [(11, "take_not_press")]
    );
    assert_eq!(
        found(&program(
            "",
            "behavior grab() involves await { match await { press(other) => take; }; }"
        )),
        []
    );
    assert_eq!(
        found(&program(
            "",
            "behavior grab() involves await { match await { press(other) | after(1s) => take; }; }"
        )),
        [(11, "take_not_press")]
    );
    assert_eq!(
        found(&program("", "behavior grab() involves await { take; }")),
        [(11, "take_not_press")]
    );
}

#[test]
fn lingering_is_checked_through_layer_blocks() {
    // `late` is reachable only from the layer block on line 11.
    let late = "layer lay { K0 => late(); _ => None; }\n\
                behavior late() involves await, claim {\n\
                  match await { release(self) => (); };\n\
                  match await { after(500ms) => claim A; };\n\
                }";
    assert_eq!(found(&program("", late)), [(14, "lingering_without_press")]);
}
