//! Imported modules come from the loader: the compiler knows nothing of
//! the standard library's contents (`std.mcu`, whose descriptions a
//! program cannot write, Rule 10.10, is the one exception).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_sema::{Modules, check};

fn found(src: &str, modules: &[(&str, &str)]) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src, &Modules(modules));
    assert!(a.syntax.is_empty(), "{:?}", a.lines(src));
    a.lines(src)
        .into_iter()
        .map(|(span, code, _)| (index.line_col(span.start).0, code))
        .collect()
}

#[test]
fn a_module_the_loader_does_not_have_is_unknown() {
    assert_eq!(
        found("import std.behaviors.{noop};", &[]),
        [(1, "unknown_module")]
    );
    // Its names were reported with it.
    assert_eq!(
        found("import std.us;\nconst P = us.Plus;", &[]),
        [(1, "unknown_module")]
    );
}

#[test]
fn what_the_loader_gives_is_what_is_imported() {
    let lib = "export behavior noop() { }\nexport behavior other() { }\nbehavior hidden() { }";
    let m = [("std.behaviors", lib)];
    assert_eq!(
        found("import std.behaviors.{other};\nconst B = other();", &m),
        []
    );
    // Not exported (Rule 10.4).
    assert_eq!(
        found("import std.behaviors.{hidden};", &m),
        [(1, "unknown_name")]
    );
    assert_eq!(
        found("import std.behaviors;\nconst B = behaviors.other();", &m),
        []
    );
}

#[test]
fn a_declaration_of_a_later_step_is_left_out_at_the_import() {
    // Each declaration on its own: `noop` is usable although `later` of the
    // same module uses `tap` (Rule 5.11).
    let lib = "export behavior noop() { }\nexport behavior later() { tap A; }";
    let m = [("std.behaviors", lib)];
    assert_eq!(
        found("import std.behaviors.{noop};\nconst B = noop();", &m),
        []
    );
    assert_eq!(
        found("import std.behaviors.{later};", &m),
        [(1, "left_out")]
    );
}

#[test]
fn std_mcu_is_the_implementations() {
    assert_eq!(
        found(
            "import std.mcu;\nboard B { mcu: mcu.HostSim; pins { D0 = P0; }; }",
            &[]
        ),
        []
    );
}

mod common;

#[test]
fn the_standard_library_parses() {
    for (path, src) in common::STD {
        let p = jobo_syntax::parse_module(src);
        assert!(p.diagnostics.is_empty(), "{path}: {:?}", p.diagnostics);
    }
}

#[test]
fn host_layout_constants_are_key_intents() {
    let src = "import std.us;\nconst P: KeyIntent = us.Plus;\nconst C = us.Colon;";
    let a = common::check(src);
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    let src = "import std.us;\nconst P: Int = us.Plus;";
    assert_eq!(common::check(src).lines(src).len(), 1);
}
