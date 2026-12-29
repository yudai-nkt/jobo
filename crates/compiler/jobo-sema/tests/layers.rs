//! Layer blocks and chains (Rules 8.4–8.10), and blocks that read no
//! state (Rules 8.1, 6.5).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

/// The hardware of ch. 8's vectors: keys K0 to K9 and an encoder E0,
/// and `main` with the keymap `keys`.
const HARDWARE: &str = "import intrinsic.mcu;\n\
\n\
connector FootprintX {\n\
  positions { p0: Io; p1: Io; p2: Io; p3: Io; p4: Io; p5: Io; p6: Io; vcc: Power; gnd: Ground; };\n\
}\n\
\n\
connector FootprintY {\n\
  positions { p0: Io; p1: Io; p2: Io; p3: Io; vcc: Power; gnd: Ground; };\n\
}\n\
\n\
board VirtualBoard implements FootprintX {\n\
  mcu: mcu.Virtual;\n\
  pins {\n\
    D0 = P0; D1 = P1; D2 = P2; D3 = P3; D4 = P4; D5 = P5; D6 = P6;\n\
    D7 = P7; D8 = P8; D9 = P9; D10 = P10; D11 = P11; D12 = P12; D13 = P13;\n\
    D14 = P14; D15 = P15; D16 = P16; D17 = P17; D18 = P18; D19 = P19; D20 = P20;\n\
  };\n\
  FootprintX { p0 = D0; p1 = D1; p2 = D2; p3 = D3; p4 = D4; p5 = D5; p6 = D6; };\n\
  parts { Led = P21; };\n\
}\n\
\n\
hardware Pad {\n\
  board: VirtualBoard;\n\
  keys {\n\
    K0 = direct(D0, active: Low);\n\
    K1 = direct(D1, active: Low);\n\
    K2 = direct(D2, active: Low);\n\
    K3 = direct(D3, active: Low);\n\
    K4 = direct(D4, active: Low);\n\
    K5 = direct(D5, active: Low);\n\
    K6 = direct(D6, active: Low);\n\
    K7 = direct(D7, active: Low);\n\
    K8 = direct(D8, active: Low);\n\
    K9 = direct(D9, active: Low);\n\
  };\n\
  encoder E0 = encoder(a: D10, b: D11, resolution: 4);\n\
  layout { K0 K1 K2 K3 K4 K5 K6 K7 K8 K9; };\n\
  debounce: debounce(press: eager(5ms), release: eager(5ms));\n\
  host: usb();\n\
}\n\
\n\
main = Firmware { hardware: Pad, keymap: keys };\n\
";

/// The (line, code) of every diagnostic of `rest`, after ch. 8's
/// hardware; line 1 is the first line of `rest`.
fn found(rest: &str) -> Vec<(u32, &'static str)> {
    let src = format!("{HARDWARE}{rest}");
    let skip = HARDWARE.lines().count() as u32;
    let index = jobo_syntax::LineIndex::new(&src);
    let a = check(&src);
    assert!(
        a.syntax.is_empty(),
        "syntax errors in {rest:?}: {:?}",
        a.lines(&src)
    );
    a.lines(&src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0 - skip, l.code))
        .collect()
}

/// The messages of `rest`'s diagnostics.
fn messages(rest: &str) -> Vec<String> {
    let src = format!("{HARDWARE}{rest}");
    check(&src)
        .lines(&src)
        .into_iter()
        .map(|l| l.message)
        .collect()
}

const LAYER: &str = "type Layer = Nav | Sym | Game;\nstate layers: Set<Layer> = #{};\n";

#[test]
fn tv_8_7_entries_coerce_to_options() {
    let rest = format!(
        "{LAYER}behavior momentary(l: Layer) involves await {{ match await {{ release(self) => (); }}; }}\n\
         layer nav_keys {{ K2 => Left; K3 => LCtrl + C; K4 => momentary(Sym); _ => None; }}\n\
         keymap keys {{ _ => A; }}"
    );
    assert_eq!(found(&rest), []);
}

#[test]
fn a_layer_block_gives_an_option() {
    let rest = "layer nav_keys { _ => None; }\n\
                fn f(src: InputSource) -> Behavior { nav_keys(src); }\n\
                keymap keys { _ => A; }";
    assert_eq!(found(rest), [(2, "type_mismatch")]);
}

#[test]
fn tv_8_10_a_layer_block_that_forgets_a_key() {
    let rest = "layer nav_keys { K0 => None; K1 => None; K2 => Left; K3 => None; K4 => None;\n\
                K5 => None; K6 => None; K7 => None; K8 => None;\n\
                E0.cw => PageDown; E0.ccw => None; }\n\
                keymap keys { _ => A; }";
    assert_eq!(found(rest), [(1, "not_exhaustive")]);
}

#[test]
fn tv_8_21_a_base_block_that_reads_state() {
    let rest = "state mac: Bool = false;\n\
                base main_keys { K0 => if mac { LGui; } else { LCtrl; }; _ => A; }\n\
                keymap keys(src) = main_keys(src);";
    assert_eq!(found(rest), [(2, "effect_not_allowed_here")]);
    assert!(
        messages(rest)[0].contains("a base or layer block"),
        "{:?}",
        messages(rest)
    );
}

#[test]
fn a_layer_block_that_reads_state_is_an_error() {
    let rest = "state mac: Bool = false;\n\
                layer nav_keys { K0 => if mac { LGui; } else { LCtrl; }; _ => None; }\n\
                keymap keys { _ => A; }";
    assert_eq!(found(rest), [(2, "effect_not_allowed_here")]);
}

#[test]
fn a_block_reading_host_state_is_an_error() {
    let rest = "base main_keys { K0 => if host.caps_lock { A; } else { B; }; _ => A; }\n\
                keymap keys(src) = main_keys(src);";
    assert_eq!(found(rest), [(1, "effect_not_allowed_here")]);
}

#[test]
fn the_keymap_still_reads_state_and_host() {
    let rest = "state mac: Bool = false;\n\
                base main_keys { _ => A; }\n\
                keymap keys(src) = if mac && host.caps_lock { B; } else { main_keys(src); };";
    assert_eq!(found(rest), []);
}

#[test]
fn a_scoped_add_place_must_be_a_state() {
    let rest = "behavior b() involves await { var s = #{A}; scoped s |= #{B}; match await { release(self) => (); }; }\n\
                keymap keys { _ => A; }";
    assert_eq!(found(rest), [(1, "not_state")]);
}

#[test]
fn tv_8_17_a_scoped_add_to_a_non_set() {
    let rest = "type Mode = Mac | Win;\n\
                state mode: Mode = Mac;\n\
                behavior hold_win() involves await, writes { scoped mode |= #{Win}; match await { release(self) => (); }; }\n\
                keymap keys { _ => A; }";
    assert_eq!(found(rest), [(3, "not_set")]);
}

#[test]
fn a_scoped_add_value_has_the_set_type() {
    let rest = format!(
        "{LAYER}type Mode = Mac | Win;\n\
         behavior b() involves await, writes {{ scoped layers |= #{{Win}}; match await {{ release(self) => (); }}; }}\n\
         keymap keys {{ _ => A; }}"
    );
    assert_eq!(found(&rest), [(4, "type_mismatch")]);
}

#[test]
fn a_scoped_add_is_writes() {
    let rest = format!(
        "{LAYER}behavior b() involves await, reads {{ scoped layers |= #{{Nav}}; match await {{ release(self) => (); }}; }}\n\
         keymap keys {{ _ => A; }}"
    );
    assert_eq!(found(&rest), [(3, "effect_not_listed")]);
}

/// The layers and blocks of ch. 8's dynamic program.
const BLOCKS: &str = "type Layer = Nav | Sym | Numpad;\n\
    state layers: Set<Layer> = #{};\n\
    base main_keys { _ => A; }\n\
    layer nav_keys { K2 => Left; _ => None; }\n\
    layer sym_keys { K2 => N1; _ => None; }\n\
    layer num_keys { K2 => N7; _ => None; }\n";

#[test]
fn tv_8_11_an_entry_of_another_type() {
    let rest = "type Layer = Nav | Sym;\n\
                type Mode = Mac | Win;\n\
                state layers: Set<Layer> = #{};\n\
                layer nav_keys { _ => None; }\n\
                layer mac_keys { _ => None; }\n\
                base main_keys { _ => A; }\n\
                keymap keys(src) = chain layers { Nav => nav_keys(src); Mac => mac_keys(src); } over main_keys(src);";
    assert_eq!(found(rest), [(7, "not_a_layer")]);
}

#[test]
fn tv_8_12_a_layer_listed_twice() {
    let rest = format!(
        "{BLOCKS}keymap keys(src) = chain layers {{\n\
           Nav => nav_keys(src);\n\
           Sym => sym_keys(src);\n\
           Nav => num_keys(src);\n\
         }} over main_keys(src);"
    );
    assert_eq!(found(&rest), [(10, "duplicate_layer")]);
}

#[test]
fn tv_8_13_a_chain_over_a_non_set() {
    let rest = "type Layer = Nav | Sym;\n\
                state current: Layer = Nav;\n\
                layer nav_keys { _ => None; }\n\
                base main_keys { _ => A; }\n\
                keymap keys(src) = chain current { Nav => nav_keys(src); } over main_keys(src);";
    assert_eq!(found(rest), [(5, "not_set")]);
}

#[test]
fn a_chain_head_must_be_a_state() {
    let rest = format!(
        "{BLOCKS}keymap keys(src) = chain src {{ Nav => nav_keys(src); }} over main_keys(src);"
    );
    assert_eq!(found(&rest), [(7, "not_state")]);
}

#[test]
fn a_chain_over_a_set_of_bools() {
    let rest = format!(
        "{BLOCKS}state s: Set<Bool> = #{{}};\n\
         keymap keys(src) = chain s {{ Nav => nav_keys(src); }} over main_keys(src);"
    );
    assert_eq!(found(&rest), [(8, "not_set")]);
}

#[test]
fn a_chain_outside_a_keymap_is_one_error() {
    // In a function the keymap calls: nothing more at the call.
    let rest = format!(
        "{BLOCKS}fn f(src: InputSource) -> Behavior {{ chain layers {{ Nav => nav_keys(src); }} over main_keys(src); }}\n\
         keymap keys(src) = f(src);"
    );
    assert_eq!(found(&rest), [(7, "chain_outside_keymap")]);
    // In a block: no `reads` of the head.
    let rest = format!(
        "{BLOCKS}base other(src: InputSource) {{ K0 => chain layers {{ Nav => nav_keys(src); }} over A; _ => A; }}\n\
         keymap keys(src) = other(src);"
    );
    assert_eq!(found(&rest), [(7, "chain_outside_keymap")]);
    // In a constant: not also `not_compile_time`.
    let rest = format!(
        "{BLOCKS}const C: Behavior = chain layers {{ Nav => A; }} over B;\n\
         keymap keys(src) = main_keys(src);"
    );
    assert_eq!(found(&rest), [(7, "chain_outside_keymap")]);
}

#[test]
fn a_scoped_add_to_a_local_is_one_error() {
    let rest = format!(
        "{LAYER}behavior b() involves await, writes {{ var x = 1; scoped x |= #{{Nav}}; match await {{ release(self) => (); }}; }}\n\
         keymap keys {{ _ => A; }}"
    );
    assert_eq!(found(&rest), [(3, "not_state")]);
}

#[test]
fn a_chain_over_a_set_of_bools_says_what_a_layer_set_is() {
    let rest = format!(
        "{BLOCKS}state s: Set<Bool> = #{{}};\n\
         keymap keys(src) = chain s {{ Nav => nav_keys(src); }} over main_keys(src);"
    );
    let m = messages(&rest);
    assert!(
        m[0].contains("an enumeration whose variants carry no values"),
        "{m:?}"
    );
}

#[test]
fn a_chain_over_a_set_already_reported_is_one_error() {
    let rest = format!(
        "{BLOCKS}type L2 = P(Int) | Q;\n\
         state ls: Set<L2> = #{{}};\n\
         keymap keys(src) = chain ls {{ Q => nav_keys(src); }} over main_keys(src);"
    );
    assert_eq!(found(&rest), [(8, "not_enumerable")]);
}

#[test]
fn a_block_performing_another_effect_gets_the_pure_reason() {
    let rest = format!(
        "{BLOCKS}fn clear() -> Behavior involves writes {{ layers := #{{}}; A; }}\n\
         base other {{ K0 => clear(); _ => A; }}\n\
         keymap keys(src) = other(src);"
    );
    let m = messages(&rest);
    assert!(m[0].contains("may call only pure functions"), "{m:?}");
}

#[test]
fn tv_8_19_a_tri_layer_by_hand() {
    let rest = "type Layer = Nav | Sym | Game;\n\
                state layers: Set<Layer> = #{};\n\
                base main_keys { _ => A; }\n\
                layer nav_keys { K2 => Left; _ => None; }\n\
                layer sym_keys { K2 => N1; _ => None; }\n\
                layer game_keys { K2 => Space; _ => None; }\n\
                layer adjust_keys { K0 => bootloader(); _ => None; }\n\
                fn pick(top: Option<Behavior>, rest: Behavior) -> Behavior {\n\
                  match top { Some(b) => b; None => rest; };\n\
                }\n\
                keymap keys(src) = pick(\n\
                  if Nav in layers && Sym in layers { adjust_keys(src); } else { None; },\n\
                  chain layers {\n\
                    Sym  => sym_keys(src);\n\
                    Nav  => nav_keys(src);\n\
                    Game => game_keys(src);\n\
                  } over main_keys(src));";
    assert_eq!(found(rest), []);
}

#[test]
fn tv_8_22_a_fallback_that_reads_state() {
    let rest = "type Layer = Nav | Sym | Game;\n\
                state layers: Set<Layer> = #{};\n\
                layer nav_keys { K2 => Left; _ => None; }\n\
                layer sym_keys { K2 => N1; _ => None; }\n\
                layer game_keys { K2 => Space; _ => None; }\n\
                base qwerty_keys { _ => Q; }\n\
                base colemak_keys { _ => W; }\n\
                type Alpha = Qwerty | Colemak;\n\
                state alpha: Alpha = Qwerty;\n\
                behavior use_alpha(a: Alpha) involves writes { alpha := a; }\n\
                keymap keys(src) = chain layers {\n\
                  Sym  => sym_keys(src);\n\
                  Nav  => nav_keys(src);\n\
                  Game => game_keys(src);\n\
                } over match alpha { Qwerty => qwerty_keys(src); Colemak => colemak_keys(src); };";
    assert_eq!(found(rest), []);
}

#[test]
fn an_encoder_pattern_names_a_direction() {
    // Final review of plan 3d, Important 2: only `cw` and `ccw` follow an
    // encoder, and nothing follows a direction.
    let bogus = "keymap keys { E0.bogus => A; _ => B; }";
    assert_eq!(found(bogus), [(1, "unknown_name")]);
    let deeper = "keymap keys { E0.cw.bogus => A; _ => B; }";
    assert_eq!(found(deeper), [(1, "unknown_name")]);
    let fine = "keymap keys { E0.cw => A; E0.ccw => C; _ => B; }";
    assert_eq!(found(fine), []);
}
