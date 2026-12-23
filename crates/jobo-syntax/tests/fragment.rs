use jobo_syntax::{FragmentKind, parse_fragment};

#[test]
fn item_fragment() {
    assert_eq!(
        parse_fragment("keys { K0 = direct(D2, active: Low); };"),
        Ok(FragmentKind::Parts)
    );
}

#[test]
fn statements_fragment() {
    assert_eq!(
        parse_fragment("scoped layers |= #{l};\nmatch await { release(self) => (); };"),
        Ok(FragmentKind::Items)
    );
}

#[test]
fn match_items_fragment() {
    assert_eq!(
        parse_fragment("K0 => A;\nE0.cw => VolumeUp;"),
        Ok(FragmentKind::MatchItems)
    );
}

#[test]
fn expr_fragment() {
    assert_eq!(parse_fragment("#{A} | #{B}"), Ok(FragmentKind::Expr));
}

#[test]
fn type_and_pattern_fragments() {
    assert_eq!(parse_fragment("(HostKey) -> Bool"), Ok(FragmentKind::Type));
    assert_eq!(parse_fragment("Some(x) | None"), Ok(FragmentKind::Expr));
    assert_eq!(parse_fragment("Tap { count }"), Ok(FragmentKind::Pattern));
}

#[test]
fn module_fragment() {
    assert_eq!(
        parse_fragment("const Term = 200ms;\ntype Layer = Nav;"),
        Ok(FragmentKind::Module)
    );
}

#[test]
fn ellipsis_item() {
    assert_eq!(
        parse_fragment(
            "hardware PadX {\n  board: AnyBoardWith(FootprintX);\n  keys {\n    K0 = direct(FootprintX.p3, active: Low);\n    …\n  };\n}"
        ),
        Ok(FragmentKind::Module)
    );
}

#[test]
fn ellipsis_in_lists_and_expressions() {
    assert!(parse_fragment("f(a, …)").is_ok());
    assert!(parse_fragment("fn f(…) { …; }").is_ok());
    assert!(parse_fragment("match x { A => …; … }").is_ok());
}

#[test]
fn ellipsis_only_in_fragments() {
    assert!(
        !jobo_syntax::parse_module("const A = …;")
            .diagnostics
            .is_empty()
    );
}

#[test]
fn not_jobo() {
    assert!(parse_fragment("press K0 → kb{A}").is_err());
}

#[test]
fn ellipsis_among_variants() {
    // TV 7.2: `type Layer = Layer0 | Layer1 | … | Layer39;`
    assert_eq!(
        parse_fragment("type Layer = Layer0 | Layer1 | … | Layer39;"),
        Ok(FragmentKind::Module)
    );
}

#[test]
fn ellipsis_among_chain_entries() {
    // TV 8.18
    assert_eq!(
        parse_fragment(
            "keymap keys(src) = chain layers { Layer0 => k0(src); …; Layer39 => k39(src); } over main_keys(src);"
        ),
        Ok(FragmentKind::Module)
    );
}

#[test]
fn elided_scenario_parts() {
    assert_eq!(
        parse_fragment("scenario s {\n  …;\n  at 0 { press K0 }\n}"),
        Ok(FragmentKind::Module)
    );
    assert_eq!(
        parse_fragment("scenario s {\n  keymap keys;\n  …\n  at 0 { press K0 }\n}"),
        Ok(FragmentKind::Module)
    );
}
