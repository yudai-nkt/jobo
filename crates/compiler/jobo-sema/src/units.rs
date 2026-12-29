//! The modules a program imports, each checked as a *unit* with the
//! passes the entry module goes through (names, types, effects,
//! constants, matches), before the modules that import it (Rules 7.6,
//! 10.13), so that they can use what it found and its declarations can
//! be lowered. The standard library is trusted (Rule 9.1): a unit's own
//! diagnostics are kept apart and shown nowhere.

use std::collections::HashMap;
use std::rc::Rc;

use jobo_syntax::ast;

use crate::Checked;
use crate::Loader;
use crate::diag::Diagnostic;
use crate::modules::{self, Imported};
use crate::names::ModuleTable;
use crate::{closures, control, defer, effects, eval, patterns};

/// A unit, by index into [`Units::list`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct UnitId(pub u32);

/// An imported module, checked.
pub(crate) struct Unit {
    pub path: Vec<String>,
    pub module: Rc<Imported>,
    pub checked: Checked,
    /// The values of its constants, by item.
    pub consts: HashMap<u32, eval::Value>,
    /// The effect lists of its functions, behaviors and anonymous
    /// functions, and their guarded parameters (Rule 5.3), whose
    /// arguments are checked where they are used.
    pub lists: effects::Lists,
    /// Its boards and connectors, lowered in its own names (Rule 10.10).
    pub boards: crate::hardware::Boards,
    pub errors: Vec<Diagnostic>,
}

/// Every module reachable through imports from an entry module, each
/// path once, in Rule 10.13's module order: a module after the modules
/// it imports.
#[derive(Default)]
pub(crate) struct Units {
    pub list: Vec<Unit>,
}

/// Loads and checks the modules reachable through `imports`, the entry
/// module's.
pub(crate) fn load(imports: &[ast::Import], loader: &dyn Loader) -> Units {
    let mut units = Units::default();
    let mut visiting = Vec::new();
    for imp in imports {
        visit(path_of(imp), loader, &mut units, &mut visiting);
    }
    units
}

fn path_of(imp: &ast::Import) -> Vec<String> {
    imp.path.iter().map(|n| n.text.clone()).collect()
}

/// Checks the module at `path` after the modules it imports. A module
/// already `visiting` closes an import cycle: the module that imports it
/// is checked without it.
fn visit(
    path: Vec<String>,
    loader: &dyn Loader,
    units: &mut Units,
    visiting: &mut Vec<Vec<String>>,
) {
    let parts: Vec<&str> = path.iter().map(String::as_str).collect();
    if parts.first() == Some(&modules::INTRINSIC)
        || units.at(&parts).is_some()
        || visiting.contains(&path)
    {
        return;
    }
    let Some(module) = modules::load(loader, &parts) else {
        return;
    };
    visiting.push(path.clone());
    for imp in &module.tree.imports {
        visit(path_of(imp), loader, units, visiting);
    }
    visiting.pop();
    let mut errors = Vec::new();
    let checked = Checked::new(&module.tree, true, HashMap::new(), units, &mut errors);
    let (lists, consts, boards) = {
        let view = checked.view(&module.tree);
        closures::check(&view, &mut errors);
        let guarded = units.guarded_of(&checked.table);
        let lists = effects::check(&view, &guarded, &mut errors);
        let here = Some(UnitId(units.list.len() as u32));
        let consts = eval::check(&view, &lists, units, here, &mut errors);
        patterns::check(&view, &consts, &mut errors);
        control::check(&view, &mut errors);
        defer::check(&view, &mut errors);
        let boards = crate::hardware::boards(&view, units, &mut errors);
        (lists, consts, boards)
    };
    units.list.push(Unit {
        path,
        module: Rc::new(module),
        checked,
        consts,
        lists,
        boards,
        errors,
    });
}

impl Unit {
    /// Whether the unit has an error inside `span` (warnings do not
    /// count).
    pub(crate) fn has_error_in(&self, span: jobo_syntax::Span) -> bool {
        self.errors.iter().any(|e| {
            e.severity() == jobo_diag::Severity::Error
                && span.start <= e.span.start
                && e.span.end <= span.end
        })
    }
}

impl Units {
    /// The unit of the module at `path`.
    pub(crate) fn at(&self, path: &[&str]) -> Option<UnitId> {
        self.list
            .iter()
            .position(|u| u.path.iter().map(String::as_str).eq(path.iter().copied()))
            .map(|i| UnitId(i as u32))
    }

    /// The guarded parameters of item `i` of `table.imported[m]`, for the
    /// effects check of the module whose table is `table`. `None` for a
    /// module without a unit: every function-typed parameter counts.
    pub(crate) fn guarded_of<'a>(
        &'a self,
        table: &'a ModuleTable,
    ) -> impl Fn(u32, u32) -> Option<Vec<u32>> + 'a {
        move |m, i| {
            let u = self.of(table, m)?;
            Some(
                self.list[u.0 as usize]
                    .lists
                    .guarded
                    .get(&i)
                    .cloned()
                    .unwrap_or_default(),
            )
        }
    }

    /// The unit of `table.imported[m]`, by its path.
    pub(crate) fn of(&self, table: &ModuleTable, m: u32) -> Option<UnitId> {
        let path = &table.imported.get(m as usize)?.path;
        self.list
            .iter()
            .position(|u| &u.path == path)
            .map(|i| UnitId(i as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Modules;
    use crate::infer::DeclTy;
    use crate::names::DeclId;

    const ENTRY: &str = "import std.a;\nimport std.a.{f};\nimport std.b;\n";

    fn units_of(entry: &str, modules: &[(&str, &str)]) -> Units {
        let loader = Modules(modules);
        let tree = jobo_syntax::parse_module(entry).tree;
        load(&tree.imports, &loader)
    }

    fn paths(u: &Units) -> Vec<Vec<String>> {
        u.list.iter().map(|u| u.path.clone()).collect()
    }

    fn path(p: &str) -> Vec<String> {
        p.split('.').map(String::from).collect()
    }

    #[test]
    fn each_path_is_one_unit() {
        let u = units_of(
            ENTRY,
            &[
                ("std.a", "import std.b;\nexport fn f() -> HostKey { B; }\n"),
                ("std.b", "export fn g() -> HostKey { C; }\n"),
            ],
        );
        assert_eq!(paths(&u), vec![path("std.b"), path("std.a")]);
    }

    #[test]
    fn a_unit_is_checked() {
        let u = units_of(
            "import std.a;\n",
            &[("std.a", "export fn f() -> HostKey { B; }\n")],
        );
        assert_eq!(u.list.len(), 1);
        let unit = &u.list[0];
        assert!(unit.errors.is_empty(), "{:?}", unit.errors);
        let view = unit.checked.view(&unit.module.tree);
        assert!(matches!(
            view.decl_ty(DeclId(0)),
            Some(DeclTy::Callable { .. })
        ));
    }

    #[test]
    fn a_units_errors_are_kept_apart() {
        let modules = [("std.a", "export fn f() -> HostKey { 1; }\n")];
        let u = units_of("import std.a;\n", &modules);
        assert!(!u.list[0].errors.is_empty());
        let analysis = crate::check("import std.a;\n", &Modules(&modules));
        assert!(analysis.is_accepted(), "{:?}", analysis.semantic);
    }

    #[test]
    fn an_import_cycle_ends() {
        let u = units_of(
            "import std.a;\n",
            &[
                ("std.a", "import std.b;\nexport fn f() -> HostKey { B; }\n"),
                ("std.b", "import std.a;\nexport fn g() -> HostKey { C; }\n"),
            ],
        );
        assert_eq!(paths(&u), vec![path("std.b"), path("std.a")]);
    }
    fn unit_codes(module: &str) -> Vec<&'static str> {
        let u = units_of("import std.a;\n", &[("std.a", module)]);
        u.list[0].errors.iter().map(|e| e.code()).collect()
    }

    #[test]
    fn imports_come_first() {
        let u = units_of(
            "import std.a;\n",
            &[
                ("std.a", "import std.b;\nexport fn f() -> HostKey { B; }\n"),
                ("std.b", "export fn g() -> HostKey { C; }\n"),
            ],
        );
        assert_eq!(paths(&u), vec![path("std.b"), path("std.a")]);
    }

    #[test]
    fn a_library_has_the_programs_input_source() {
        let codes = unit_codes(
            "export behavior b() involves await { match await { release(self) => (); }; }\n\
             export fn k(s: InputSource) -> Bool { match s { Key(_) => true; _ => false; }; }\n",
        );
        assert!(codes.is_empty(), "{codes:?}");
    }

    #[test]
    fn a_library_names_no_key() {
        let codes = unit_codes("export fn k(s: InputSource) -> Bool { s == Key(K0); }\n");
        assert!(codes.contains(&"unknown_name"), "{codes:?}");
    }

    #[test]
    fn a_library_match_needs_a_catch_all() {
        let codes =
            unit_codes("export fn k(s: InputSource) -> Bool { match s { Key(_) => true; }; }\n");
        assert_eq!(codes, ["not_exhaustive"]);
    }
    #[test]
    fn a_library_grid_has_no_layout() {
        let codes = unit_codes(
            "export fn k(s: PhysicalKey) -> Int { match s { grid { 1 2; }; _ => 0; }; }\n",
        );
        assert_eq!(codes, ["no_layout"]);
    }
}
