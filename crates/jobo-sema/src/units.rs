//! The modules a program imports, each checked as a *unit* with the
//! passes the entry module goes through (names, types, effects,
//! constants), so their declarations can be lowered (plan 6). The
//! standard library is trusted (Rule 9.1): a unit's own diagnostics are
//! kept apart and shown nowhere.

use std::collections::HashMap;

use crate::Checked;
use crate::Loader;
use crate::diag::Diagnostic;
use crate::effects;
use crate::eval;
use crate::modules::{self, Imported};
use crate::names::ModuleTable;

/// A unit, by index into [`Units::list`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct UnitId(pub u32);

/// An imported module, checked.
pub(crate) struct Unit {
    pub path: Vec<String>,
    pub module: Imported,
    pub checked: Checked,
    /// The values of its constants, by item.
    pub consts: HashMap<u32, eval::Value>,
    /// The guarded parameters of its functions and behaviors, by item
    /// (Rule 5.3): their arguments are checked where they are used.
    pub guarded: HashMap<u32, Vec<u32>>,
    pub errors: Vec<Diagnostic>,
}

/// Every module reachable through imports from an entry module, each
/// path once, in the order first met.
#[derive(Default)]
pub(crate) struct Units {
    pub list: Vec<Unit>,
}

/// Loads and checks the modules reachable from the entry module whose
/// table is `entry`.
pub(crate) fn load(entry: &ModuleTable, loader: &dyn Loader) -> Units {
    let mut units = Units::default();
    let mut queue: Vec<Vec<String>> = entry.imported.iter().map(|m| m.path.clone()).collect();
    let mut next = 0;
    while next < queue.len() {
        let path = queue[next].clone();
        next += 1;
        if units.list.iter().any(|u| u.path == path) {
            continue;
        }
        let parts: Vec<&str> = path.iter().map(String::as_str).collect();
        let Some(module) = modules::load(loader, &parts) else {
            continue;
        };
        let mut errors = Vec::new();
        let checked = Checked::new(&module.tree, true, loader, &mut errors);
        let view = checked.view(&module.tree);
        // What the modules it imports guard is not known here: each of
        // their function-typed parameters counts as guarded.
        let lists = effects::check(&view, &|_, _| None, &mut errors);
        let consts = eval::check(&view, &lists, &mut errors);
        queue.extend(checked.table.imported.iter().map(|m| m.path.clone()));
        units.list.push(Unit {
            path,
            module,
            checked,
            consts,
            guarded: lists.guarded,
            errors,
        });
    }
    units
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
        let mut errors = Vec::new();
        let checked = Checked::new(&tree, false, &loader, &mut errors);
        load(&checked.table, &loader)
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
        assert_eq!(paths(&u), vec![path("std.a"), path("std.b")]);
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
        assert_eq!(paths(&u), vec![path("std.a"), path("std.b")]);
    }
}
