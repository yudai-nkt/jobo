mod common;
use common::*;
use jobo_syntax::Code;

const CH4_PAD: &str = "hardware Pad {
  board: VirtualBoard;                     // from a board library (Rule 10.10)

  keys {
    K0 = direct(D2, active: Low);
    K1 = direct(D3, active: Low);
    K2 = direct(D4, active: Low);
    K3 = direct(D5, active: Low);
    KE = direct(D8, active: Low);       // the encoder's push switch
  };
  encoder E0 = encoder(a: D6, b: D7, resolution: 4);
  indicator CapsInd = led(D9, lit: High);

  layout {
    K0 K1 KE;
    K2 K3 _;
  };

  debounce: debounce(press: eager(5ms), release: eager(5ms));
  host: usb();
}

bind CapsInd = host.caps_lock;          // behavior layer (Rule 4.25)
";

/// TV 11.27's program, verbatim from ch. 11.
const TV_11_27: &str = "import std.tap_hold.{tap_or_hold, by_term};

type Layer = Nav;
const Term = 200ms;
state layers: Set<Layer> = #{};

keyset Pad {
  keys { K0 K1; };
  indicator NavInd;
  layout { K0 K1; };
}

hardware MacroPad implements Pad {
  board: VirtualBoard;
  keys { K0 = direct(D2, active: Low); K1 = direct(D3, active: Low); };
  indicator NavInd = led(D9, lit: High);
  host: usb();
}

behavior momentary(l: Layer) involves await, writes {
  scoped layers |= #{l};
  match await { release(self) => (); };
}

resident watch { loop { match await { press(other _) => (); }; }; }
bind NavInd = Nav in layers;
mapping swap(c, mods) { if c == Kb(A) { Kb(B); } else { c; }; }

base main_keys {
  grid { momentary(Nav)  tap_or_hold(tap: A, hold: LCtrl, term: Term, decide: by_term); };
}
layer nav_keys { K1 => B; _ => None; }
keymap keys(src) = chain layers { Nav => nav_keys(src); } over main_keys(src);

main = Firmware { hardware: MacroPad, keymap: keys };";

#[test]
fn ch4_first_example() {
    accepts(CH4_PAD);
}

#[test]
fn board_and_connector() {
    accepts("export connector FootprintX {\n  positions { p0: Io; vcc: Power; gnd: Ground; };\n}");
    accepts(
        "export board VirtualBoard implements FootprintX {\n  mcu: mcu.SomeMcu;\n  pins { D2 = P0_02; };\n  FootprintX { p0 = D2; };\n  reserved: [P0_10, P0_11];\n}",
    );
    accepts("board B implements X, Y { mcu: mcu.M; }");
}

#[test]
fn matrix_and_halves() {
    accepts(
        "hardware H {\n  matrix Mx = matrix(rows: [R0, R1], cols: [C0, C1], diodes: ColToRow);\n  round_robin RR = round_robin(pins: [P0, P1, P2], interrupt: P3);\n  keys { Mx { K00 K01; K10 K11; }; Kx = direct(D9, active: Low); Ky = Mx(R0, C1, RowToCol); Kz = RR(drive: P0, read: P1); };\n  halves { LeftHalf: VirtualBoard; RightHalf: VirtualBoard; link: serial(LeftHalf.D1, RightHalf.D1); host_half: detected(by: usb_power(D0)); handedness: pin(D5, low: LeftHalf, high: RightHalf); link_timeout: 500ms; };\n  boot_keys: #{K00};\n  latency: 20ms;\n}",
    );
}

#[test]
fn keyset() {
    accepts(
        "keyset Pad {\n  keys { K0 K1; };\n  indicator NavInd;\n  encoder E0;\n  layout { K0 K1; };\n  halves { LeftHalf: K0; RightHalf: K1; };\n}",
    );
    accepts("keyset Ext extends Ortho { keys { XL; }; layout wide { L0 L1 XL R0 R1; }; }");
}

#[test]
fn hardware_implements() {
    accepts("hardware MacroPad implements Pad { board: AnyBoardWith(FootprintX); }");
}

#[test]
fn tv_11_28_row_outside_section() {
    assert_eq!(
        first_error("hardware Pad {\n  board VirtualBoard;\n}"),
        (Code::RowOutsideSection, 2)
    );
    assert_eq!(codes("hardware H { K0 K1; }"), [Code::RowOutsideSection]);
}

#[test]
fn rows_follow_cell_rules() {
    assert_eq!(
        codes("hardware H { layout { K0 K1 + K2; }; }"),
        [Code::GridCell]
    );
}

#[test]
fn list_inside_hardware_only() {
    accepts("hardware H { matrix Mx = matrix(rows: [R0], cols: [C0], diodes: PerKey); }");
    assert_eq!(codes("const P = [D0];"), [Code::ListOutsideHardware]);
}

#[test]
fn test_block() {
    accepts(
        "scenario tap_quickly {\n  at 0 { press K1 }\n  at 120 {\n    release K1\n    expect { kb A; kb }\n  }\n  at 130 {\n    step E0 cw\n    expect { cc VolumeUp; cc }\n  }\n  at 140 { led Caps on; expect { ind CapsInd on } }\n  at 150 {\n    suspend\n    expect { bootloader RightHalf; reset }\n  }\n  at 160 { resume }\n  at 170 { expect { bootloader } }\n  at 180 {\n    press ui.K2\n    expect { kb LShift A }\n  }\n}",
    );
}

#[test]
fn scenario_settings() {
    accepts(
        "scenario t {\n  keyset Ortho;\n  keymap keys;\n  deferral_capacity 4;\n  at 0 { press K0 }\n}\ntest u { assert 1 + 1 == 2; }\nscenario v { keymap { _ => A; }; at 0 { press K0; expect { kb A } } }",
    );
}

#[test]
fn test_line_errors() {
    assert!(!codes("scenario t { at 0 { press } }").is_empty());
    assert!(!codes("scenario t { press K0 }").is_empty());
    assert!(!codes("scenario t { at 0 { step E0 up } }").is_empty());
}

#[test]
fn tv_11_22_duplicate_test() {
    assert_eq!(
        first_error(
            "scenario tap_quickly { at 0 { press K1 }; at 120 { release K1; expect { kb A; kb } } }\ntest tap_quickly { assert true; }"
        ),
        (Code::DuplicateTest, 2)
    );
}

#[test]
fn tv_11_27_many_kinds() {
    accepts(TV_11_27);
}

#[test]
fn every_prefix_terminates() {
    // An editor sees every prefix of a file while it is typed: each must
    // parse to an end, without a panic.
    for end in 0..TV_11_27.len() {
        let _ = jobo_syntax::parse_module(&TV_11_27[..end]);
    }
    for end in 0..CH4_PAD.len() {
        let _ = jobo_syntax::parse_module(&CH4_PAD[..end]);
    }
}
