//! Imported modules come from the loader: the compiler knows nothing of
//! the standard library's contents. The package `intrinsic` is the
//! implementation's (Rules 10.2, 10.10) and never comes from the loader.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_sema::{Modules, check};

fn found(src: &str, modules: &[(&str, &str)]) -> Vec<(u32, &'static str)> {
    let index = jobo_syntax::LineIndex::new(src);
    let a = check(src, &Modules(modules));
    assert!(a.syntax.is_empty(), "{:?}", a.lines(src));
    a.lines(src)
        .into_iter()
        .map(|l| (index.line_col(l.span.start).0, l.code))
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
fn intrinsic_mcu_is_the_implementations() {
    assert_eq!(
        found(
            "import intrinsic.mcu;\nboard B { mcu: mcu.Virtual; pins { D0 = P0; }; }",
            &[]
        ),
        []
    );
}

#[test]
fn the_package_intrinsic_never_comes_from_the_loader() {
    // A loader's module of that package is not consulted.
    let m = [("intrinsic.extra", "export const X = 1;")];
    assert_eq!(
        found("import intrinsic.extra;", &m),
        [(1, "unknown_module")]
    );
    assert_eq!(
        found(
            "import intrinsic.mcu.{Virtual};\nconst Y = 1;",
            &[("intrinsic.mcu", "export const Virtual = 1;")]
        ),
        []
    );
}

#[test]
fn std_mcu_is_gone() {
    assert_eq!(found("import std.mcu;", &[]), [(1, "unknown_module")]);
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
