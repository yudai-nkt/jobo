//! Compile-time evaluation (Rules 7.8–7.10, 3.12): constants,
//! compile-time parameters, divisors, key intents and saturation.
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

/// Keys K0, K1, a keymap whose entries are `entries` (on line 10), then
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

const TOH: &str = "behavior toh(tap t: Behavior, hold h: Behavior, term d: Duration) involves await, t, h {\n\
  match await { release(self) => (); after(d) => (); };\n\
}\n";

#[test]
fn tv_3_24_a_key_intent_that_adds_and_suppresses_one_modifier() {
    assert_eq!(
        found("const Bad = intent(Equal, add: #{LShift}, suppress: #{LShift});"),
        [(1, "intent_conflict")]
    );
}

#[test]
fn tv_3_25_adding_a_suppressed_modifier() {
    assert_eq!(
        found("const Bad = LShift + intent(Delete, suppress: #{LShift, RShift});"),
        [(1, "intent_conflict")]
    );
}

#[test]
fn tv_3_31_a_consumer_control_takes_no_modifier() {
    let f = found(&program("K0 => LShift + VolumeUp;", ""));
    assert_eq!(f, [(10, "type_mismatch")]);
    let f = found(&program("K0 => VolumeUp + LShift;", ""));
    assert_eq!(f, [(10, "type_mismatch")]);
}

#[test]
fn tv_3_32_any_output_item_is_accepted_anywhere() {
    let src = program(
        "K0 => toh(tap: us.Plus, hold: RCtrl, term: 200ms);\n\
         K1 => toh(tap: VolumeUp, hold: LCtrl + LShift, term: 200ms);",
        &format!("import std.us;\n{TOH}"),
    );
    // The import after the keymap is a syntax error; put it first.
    let src = src.replacen(
        "import intrinsic.mcu;\n",
        "import intrinsic.mcu;\nimport std.us;\n",
        1,
    );
    let src = src.replacen("\nimport std.us;\nbehavior", "\nbehavior", 1);
    assert_eq!(found(&src), []);
}

#[test]
fn tv_3_33_several_modifiers_added_in_a_row() {
    let src = "const CtrlShiftT = LCtrl + LShift + T;\n\
               const SameChord = LShift + (LCtrl + T);\n\
               const CtrlAlt = LCtrl + LAlt;\n\
               const Equal1 = CtrlShiftT == SameChord;";
    assert_eq!(found(src), []);
}

#[test]
fn tv_3_34_two_keys_in_one_key_intent() {
    assert_eq!(found("const Both = LShift + A + B;"), [(1, "two_keys")]);
    // At run time the right operand's key is kept: no error there.
    assert_eq!(found("fn both(x: KeyIntent) -> KeyIntent { x + B; }"), []);
}

#[test]
fn tv_7_12_a_divisor_that_is_not_compile_time() {
    assert_eq!(
        found("fn cycle(x: Int) -> Int {\n  var y = x;\n  (y + 1) % y;\n}"),
        [(3, "divisor_not_constant")]
    );
}

#[test]
fn tv_7_13_compile_time_parameters() {
    let src = "fn wrap(i: Int, n: Int) -> Int { i % n; }\n\
               fn wrap_ok(i: Int, const n: Int) -> Int { i % n; }\n\
               const Zero = 0;\n\
               const Wrapped = wrap(5, Zero);\n\
               const Fine = wrap(5, 3);\n\
               const AlsoFine = wrap_ok(5, 3);";
    assert_eq!(found(src), [(4, "division_by_zero")]);
}

#[test]
fn a_compile_time_parameter_passes_through_calls() {
    let base = "fn wrap_ok(i: Int, const n: Int) -> Int { i % n; }\n";
    // `n` of `g` is required at compile time, since `wrap_ok` needs it.
    assert_eq!(
        found(&format!(
            "{base}fn g(x: Int, n: Int) -> Int {{ wrap_ok(x, n); }}\nconst Z = g(1, 0);"
        )),
        [(3, "division_by_zero")]
    );
    assert_eq!(
        found(&format!(
            "{base}fn h(y: Int) -> Int {{\n  var z = y;\n  wrap_ok(1, z);\n}}"
        )),
        [(4, "not_compile_time")]
    );
}

#[test]
fn a_divisor_of_zero() {
    assert_eq!(
        found("fn f(x: Int) -> Int { x / (2 - 2); }"),
        [(1, "division_by_zero")]
    );
}

#[test]
fn tv_7_16_saturation_in_a_constant() {
    let src = "const BIG = 2_000_000_000 * 2;\nconst SHORT = 100ms - 200ms;";
    assert_eq!(
        found(src),
        [(1, "constant_saturation"), (2, "constant_saturation")]
    );
    assert!(check(src).is_accepted());
    assert_eq!(check(src).warnings().count(), 2);
}

#[test]
fn saturation_left_to_right() {
    assert_eq!(
        found("const P = (Int.MAX + 1) + (-1);"),
        [(1, "constant_saturation")]
    );
    assert_eq!(found("const Q = Int.MAX + (1 + (-1));"), []);
    assert_eq!(
        found("const M = Int.MIN / -1;"),
        [(1, "constant_saturation")]
    );
    assert_eq!(found("const D = 5ms * -1;"), [(1, "constant_saturation")]);
    assert_eq!(found("const N = -Int.MIN;"), [(1, "constant_saturation")]);
    // `%` has the sign of its left operand: 1, then -1.
    assert_eq!(
        found("const R = Int.MAX + 7 % -2;"),
        [(1, "constant_saturation")]
    );
    assert_eq!(found("const R = Int.MAX + -7 % 2;"), []);
    assert_eq!(
        found("const S = -7 % 2 + Int.MIN;"),
        [(1, "constant_saturation")]
    );
}

#[test]
fn tv_7_50_saturation_in_a_keymap_entry() {
    let src = program(
        "K0 => toh(tap: A, hold: LCtrl, term: 1000000s * 2_000_000_000);",
        TOH,
    );
    assert_eq!(found(&src), [(10, "constant_saturation")]);
}

#[test]
fn review_focus_2_saturation_inside_a_function_is_reported_at_the_constant() {
    let src = "fn inc(x: Int) -> Int { x + 1; }\nconst C = inc(Int.MAX);";
    assert_eq!(found(src), [(2, "constant_saturation")]);
}

#[test]
fn constants_in_a_cycle() {
    assert_eq!(
        found("const A = B;\nconst B = A;"),
        [(1, "constant_cycle"), (2, "constant_cycle")]
    );
    assert_eq!(found("const C = C;"), [(1, "constant_cycle")]);
}

#[test]
fn review_focus_1_a_deep_constant_chain() {
    let mut src = String::from("const C0 = 1;\n");
    for i in 1..500 {
        src.push_str(&format!("const C{i} = C{} + 1;\n", i - 1));
    }
    // C499 is 500: 500 * 4294967 fits in an `Int`, 500 * 4294968 does not.
    src.push_str("const T = C499 * 4294967;\nconst U = C499 * 4294968;\n");
    assert_eq!(found(&src), [(502, "constant_saturation")]);
}

#[test]
fn a_constant_cycle_through_a_function() {
    assert_eq!(
        found("const X = f();\nfn f() -> Int { X + 1; }"),
        [(1, "constant_cycle")]
    );
}

#[test]
fn a_constant_that_is_not_compile_time() {
    assert_eq!(
        found("const Y = host.caps_lock;"),
        [(1, "not_compile_time")]
    );
    assert_eq!(
        found("fn caps() -> Bool { host.caps_lock; }\nconst Z = caps();"),
        [(2, "not_compile_time")]
    );
    assert_eq!(found("const W = { let a = 2; a * 3; };"), []);
}

#[test]
fn tv_7_62_a_local_variable_as_a_divisor() {
    let src = "fn per_row(i: Int) -> Int { let cols = 4; i % cols; }\n\
               fn scaled(i: Int, n: Int) -> Int { let m = n * 2; i / m; }\n\
               const S = scaled(10, 5);\n\
               fn counter(i: Int) -> Int { var c = 4; i % c; }";
    assert_eq!(found(src), [(4, "divisor_not_constant")]);
}

#[test]
fn a_let_of_zero_is_a_division_by_zero() {
    assert_eq!(
        found("fn f(x: Int) -> Int { let z = 0; x / z; }"),
        [(1, "division_by_zero")]
    );
    // Through a parameter: at the use that gives it.
    let src = "fn s(i: Int, n: Int) -> Int { let m = n - 5; i / m; }\n\
               const Ok = s(1, 6);\n\
               const Bad = s(1, 5);";
    assert_eq!(found(src), [(3, "division_by_zero")]);
    // Through another `let`.
    assert_eq!(
        found("fn f(x: Int) -> Int { let a = 2; let b = a - 2; x % b; }"),
        [(1, "division_by_zero")]
    );
}

#[test]
fn a_let_bounds_a_range_loop() {
    assert_eq!(
        found("fn f() -> Int { let n = 8; var s = 0; for i in 0..n { s := s + i; }; s; }"),
        []
    );
}

#[test]
fn a_let_that_saturates_is_reported_once() {
    assert_eq!(
        found("fn f() -> Int {\n  let k = 2_000_000_000 * 2;\n  k - 1;\n}"),
        [(2, "constant_saturation")]
    );
}

#[test]
fn a_pattern_binding_is_not_compile_time() {
    assert_eq!(
        found("fn f(x: Int, o: Option<Int>) -> Int { match o { Some(n) => x / n; None => 0; }; }"),
        [(1, "divisor_not_constant")]
    );
}

#[test]
fn a_state_initializer_must_be_compile_time() {
    assert_eq!(
        found("state x: Bool = host.caps_lock;"),
        [(1, "not_compile_time")]
    );
    assert_eq!(found("const N = 2;\nstate y: Int = N * 3;"), []);
}

#[test]
fn reading_state_is_not_compile_time() {
    // Final review of m2-plan2a, Important 1.
    let src = "state x: Bool = false;\nconst C: Bool = x;\nconst D: Bool = base_value(x);";
    assert_eq!(
        found(src),
        [(2, "not_compile_time"), (3, "not_compile_time")]
    );
    let src = "state x: Bool = false;\nstate y: Bool = x;";
    assert_eq!(found(src), [(2, "not_compile_time")]);
    assert_eq!(found("state x: Bool = x;"), [(1, "not_compile_time")]);
}

#[test]
fn not_compile_time_says_where_it_must_be() {
    let text = |src: &str| check(src).lines(src)[0].message.clone();
    assert!(
        text("state x: Bool = host.caps_lock;").contains("a state's initial value must be"),
        "{}",
        text("state x: Bool = host.caps_lock;")
    );
    assert!(
        text("const C: Bool = host.caps_lock;").contains("a constant's value must be"),
        "{}",
        text("const C: Bool = host.caps_lock;")
    );
}

#[test]
fn a_constant_holds_a_function() {
    // Rule 7.13: a function value is a compile-time value, called at
    // compile time like the function it names.
    let src = "fn double(x: Int) -> Int { x * 2; }\n\
               const F: (Int) -> Int = double;\n\
               const X = F(4);\n\
               const Y = 10 / (X - 8);";
    assert_eq!(found(src), [(4, "division_by_zero")]);
    let anon = "const F: (Int) -> Int = fn(x) { x * 2; };\n\
                const X = F(4);\n\
                const Y = 10 / (X - 8);";
    assert_eq!(found(anon), [(3, "division_by_zero")]);
}
