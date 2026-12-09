mod common;
use common::*;
use jobo_syntax::{Code, parse_expr, sexpr_expr};

fn sexpr(src: &str) -> String {
    let p = parse_expr(src);
    assert!(p.diagnostics.is_empty(), "{src:?}: {:#?}", p.diagnostics);
    sexpr_expr(&p.tree)
}

#[test]
fn patterns() {
    accepts(
        "fn f(o: Option<Int>) -> Int { match o { Some(x) if x > 0 => x; Some(-1) | None => 0; _ => 1; }; }",
    );
    assert_eq!(
        sexpr("match o { Some(x) => x; Some(-1) | None => 0; Layer.Nav => 2; (A) => 3; }"),
        "(match o {(=> (Some x) x) (=> (| (Some -1) None) 0) (=> Layer.Nav 2) (=> A 3)})"
    );
}

#[test]
fn literal_patterns() {
    accepts("fn f(n: Int) -> Int { match n { 0 => 1; true => 2; 200ms => 3; () => 4; _ => 5; }; }");
}

#[test]
fn record_pattern() {
    accepts(
        "fn f(t: Tap) -> Int { match t { Tap { count } => count; Tap { count: n, last: _ } => n; }; }",
    );
}

#[test]
fn tv_11_21_record_in_head() {
    accepts("fn f() -> Int { match (Tap { count: 1 }) { Tap { count } => count; }; }");
    assert_eq!(
        codes("fn g() -> Int { match Tap { count: 1 } { Tap { count } => count; }; }"),
        [Code::RecordInHead]
    );
    assert_eq!(
        codes("fn h() { while Pos { x: 1 } == p { (); }; }"),
        [Code::RecordInHead]
    );
}

#[test]
fn tv_11_13_if_without_else() {
    accepts(
        "type Layer = Nav | Sym;\nfn f(l: Layer) -> Int {\n  if l == Nav { return 1; };\n  0;\n}",
    );
}

#[test]
fn wait() {
    accepts(
        "behavior b() { match await deferring { release(self) => tap Backspace; press(other Key(k)) if k != K0 => become LShift; after(200ms) | full => (); led(Caps, on) => (); led(_, _) => (); began(x) | ended(_) => (); suspend => (); resume => (); }; }",
    );
}

#[test]
fn other_is_keyword() {
    accepts(
        "behavior b() { match await { press(other) => (); release(deferred _) => (); press(K0) => (); }; }",
    );
}

#[test]
fn tv_11_29_two_subjects() {
    assert_eq!(
        codes("behavior b() { match await { press(self, K0) => (); }; }")[0],
        Code::OutcomeSubject
    );
}

#[test]
fn let_in_branch() {
    assert_eq!(
        codes("fn f(x: Int) -> Int { match x { _ => let y = 1; }; }")[0],
        Code::LetInBranch
    );
}

#[test]
fn tv_11_15_operator_cell() {
    assert_eq!(
        codes("base main_keys {\n  grid { A LCtrl + C; };\n}")[0],
        Code::GridCell
    );
    assert_eq!(codes("base b { grid { A -1; }; }")[0], Code::GridCell);
    assert_eq!(
        codes("base b { grid { A T { count: 1 }; }; }")[0],
        Code::GridCell
    );
}

#[test]
fn tv_11_16_call_is_one_cell() {
    let s = sexpr(
        "match src { grid { tap_or_hold(tap: A, hold: LCtrl, term: 200ms, decide: by_term)  (LShift + B); }; }",
    );
    assert_eq!(s.matches("(row ").count(), 1);
    assert!(s.contains("(row (call tap_or_hold (tap: A) (hold: LCtrl) (term: 200ms) (decide: by_term)) (+ LShift B))"), "{s}");
}

#[test]
fn grid_cells_and_gaps() {
    let s = sexpr("match s { grid ansi { Q W _ toggle(Game).x; }; }");
    assert!(
        s.contains("(grid ansi (row Q W _ (. (call toggle Game) x)))"),
        "{s}"
    );
    // A space before `(` starts a new cell.
    let s = sexpr("match s { grid { f (a); }; }");
    assert!(s.contains("(row f a)"), "{s}");
    let s = sexpr("match s { grid { #{A} /* gap */ _ 1 self; _ _ _ _; }; }");
    assert!(s.contains("(row #(A) _ 1 self) (row _ _ _ _)"), "{s}");
}

#[test]
fn keymap_forms() {
    accepts("keymap keys { K0 => A; E0.cw => VolumeUp; _ => None; }");
    accepts(
        "keymap keys(src) = chain layers {\n  Sym => sym_keys(src);\n  Nav => nav_keys(src);\n} over main_keys(src);",
    );
    accepts("layer nav(src: Ortho.InputSource) { _ => None; }");
    accepts("keymap keys(src: Ortho.InputSource) { grid { A B; }; }");
    accepts(
        "base main_keys {\n  grid {\n    A  S  bspc_shift();\n    _  tap_or_hold(tap: Space, hold: momentary(Nav), term: 200ms, decide: by_term)  (LCtrl + C);\n  };\n  E0.cw  => VolumeUp;\n}",
    );
}

#[test]
fn over_takes_full_expression() {
    accepts(
        "keymap keys(src) = chain layers { Nav => n(src); } over match alpha { _ => m(src); };",
    );
    assert_eq!(
        sexpr("chain layers { Nav => n; } over a | b"),
        "(chain layers (Nav n) (over (| a b)))"
    );
}

#[test]
fn resident_bind_mapping() {
    accepts("resident watch { loop { match await { press(other _) => (); }; }; }");
    accepts("resident typing = track_typing(idle: 150ms);");
    accepts("bind CapsInd = host.caps_lock;");
    accepts("bind ui.NavInd = Nav in layers;");
    accepts("mapping swap(c, mods,) { if c == Kb(A) { Kb(B); } else { c; }; }");
}

#[test]
fn match_items_take_annotations() {
    accepts("fn f(x: Int) -> Int { match x { @expect(unreachable) _ => 1; }; }");
    assert_eq!(
        codes("fn f(x: Int) -> Int { match x { @promote(all) _ => 1; }; }"),
        [Code::PromoteNotOnMain]
    );
}
