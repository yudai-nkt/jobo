//! Semantic analysis of one entry module: the standard library's
//! modules, names, types and coercions (plan 3a), on the tree that
//! `jobo-syntax` builds.

mod activation;
mod assembly;
mod builtins;
mod closures;
mod control;
mod defer;
mod device;
mod diag;
mod effects;
mod eval;
mod features;
mod graph;
mod handover;
mod hardware;
mod infer;
mod lower;
mod modules;
mod names;
mod patterns;
mod program;
mod scenario;
mod spin;
mod structures;
mod test_blocks;
mod types;
mod units;
mod walk;

pub use diag::{
    CellProblem, Code, CompileTimeSite, DeviceLimit, DiagKind, Diagnostic, Effect, EffectKind,
    Expected, GridProblem, Immutable, PartName, Place, Reserver, Setting, StateUse, TypeDesc,
    Witness,
};
pub use features::Feature;
pub use jobo_diag::Severity;
use std::collections::HashMap;
use std::rc::Rc;

use jobo_syntax::{Parse, Span, ast};

/// The result of checking a module: the syntax errors, or, when there
/// are none, the semantic diagnostics. A program is accepted when it has
/// no error; it may have warnings.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub syntax: Vec<jobo_syntax::Diagnostic>,
    pub semantic: Vec<Diagnostic>,
    /// The program lowered to the IR: for an accepted entry module whose
    /// constructs the lowering handles.
    pub ir: Option<jobo_ir::Program>,
    /// The names of the IR's keys, encoders, indicators, functions and
    /// behaviors: `Some` whenever `ir` is.
    pub symbols: Option<jobo_ir::Symbols>,
    /// The module's test and scenario blocks lowered (Rules 6.12, 6.13),
    /// apart from the program: for an accepted module with test blocks,
    /// with or without `main`.
    pub tests: Option<jobo_ir::Tests>,
    /// What the device back end cannot build (milestone 4 design, §2,
    /// §5.7), for an accepted entry module: reported by `jobo build`
    /// only, never part of the verdict (Rule 7.27).
    pub device: Vec<Diagnostic>,
    /// The entry module's names, which a timeline given apart from it is
    /// resolved in (`Analysis::scenario`): `Some` whenever `ir` is.
    names: Option<Rc<names::ModuleTable>>,
}

/// One diagnostic of an analysis, rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub span: Span,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

impl Analysis {
    pub fn is_accepted(&self) -> bool {
        self.syntax.is_empty() && self.errors().next().is_none()
    }

    /// The semantic errors.
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        self.semantic
            .iter()
            .filter(|d| d.severity() == Severity::Error)
    }

    /// The warnings.
    pub fn warnings(&self) -> impl Iterator<Item = &Diagnostic> {
        self.semantic
            .iter()
            .filter(|d| d.severity() == Severity::Warning)
    }

    /// Resolves the timeline `src` (Rule 11.21), given apart from the
    /// module, as if it stood in the entry module: its names are the
    /// module's (Rules 10.5, 10.15), its keys, encoders and indicators
    /// the program's. Its lines, or its errors rendered with positions
    /// in `src`. Without a program (`ir` is `None`), no key, encoder or
    /// indicator has a name.
    pub fn scenario(&self, src: &str) -> Result<jobo_ir::Scenario, Vec<Line>> {
        match &self.names {
            Some(t) => scenario::scenario(t, src),
            None => scenario::scenario(&names::ModuleTable::default(), src),
        }
    }

    /// The device back end's findings, rendered, in source order.
    pub fn device_lines(&self, src: &str) -> Vec<Line> {
        let mut out: Vec<Line> = self
            .device
            .iter()
            .map(|d| Line {
                span: d.span,
                severity: d.severity(),
                code: d.code(),
                message: d.render(src),
            })
            .collect();
        out.sort_by_key(|l| l.span.start);
        out
    }

    /// Every diagnostic, in source order; `src` is the checked text.
    pub fn lines(&self, src: &str) -> Vec<Line> {
        let mut out: Vec<Line> = self
            .syntax
            .iter()
            .map(|d| Line {
                span: d.span,
                severity: d.severity(),
                code: d.code(),
                message: d.render(src),
            })
            .chain(self.semantic.iter().map(|d| Line {
                span: d.span,
                severity: d.severity(),
                code: d.code(),
                message: d.render(src),
            }))
            .collect();
        out.sort_by_key(|l| l.span.start);
        out
    }
}

/// Gives the source of the modules a program imports. The compiler reads
/// no files and knows no module's contents: the caller provides them
/// (the CLI from the `std/` directory, a browser from its own store).
pub trait Loader {
    /// The source of the module at `path` (`["std", "behaviors"]`), or
    /// `None` if there is no such module.
    fn load(&self, path: &[&str]) -> Option<String>;
}

/// A loader over modules given as text, by dotted path
/// (`("std.behaviors", "export behavior noop() { }")`).
pub struct Modules<'a>(pub &'a [(&'a str, &'a str)]);

impl Loader for Modules<'_> {
    fn load(&self, path: &[&str]) -> Option<String> {
        let key = path.join(".");
        self.0
            .iter()
            .find(|(p, _)| *p == key)
            .map(|(_, src)| String::from(*src))
    }
}

/// Checks a module given as text; imported modules come from `loader`.
pub fn check(src: &str, loader: &dyn Loader) -> Analysis {
    analyze(jobo_syntax::parse_module(src), loader)
}

/// Checks a module given as bytes: a file that is not UTF-8 is a syntax
/// error (Rule 11.2).
pub fn check_bytes(bytes: &[u8], loader: &dyn Loader) -> Analysis {
    analyze(jobo_syntax::parse_bytes(bytes), loader)
}

fn analyze(parse: Parse<ast::Module>, loader: &dyn Loader) -> Analysis {
    if !parse.diagnostics.is_empty() {
        // Error nodes would only cause follow-on diagnostics.
        return Analysis {
            syntax: parse.diagnostics,
            semantic: Vec::new(),
            ir: None,
            symbols: None,
            tests: None,
            device: Vec::new(),
            names: None,
        };
    }
    let mut errors = Vec::new();
    // Test and scenario blocks become hidden declarations (Rules 6.12, 6.13).
    let (module, blocks) = test_blocks::rewrite(parse.tree, &mut errors);
    // The imported modules first, each after those it imports (Rule
    // 10.13).
    let units = units::load(&module.imports, loader);
    let checked = Checked::new(&module, false, blocks.hidden.clone(), &units, &mut errors);
    let program = &checked.view(&module);
    let errors = &mut errors;
    closures::check(program, errors);
    let guarded = units.guarded_of(&checked.table);
    let lists = effects::check(program, &guarded, errors);
    drop(guarded);
    let consts = eval::check(program, &lists, &units, None, errors);
    let lowered = hardware::check(program, &units, &consts, errors);
    let chosen = assembly::check(program, &lowered, &consts, errors);
    // What the input boundary needs of the hardware goes with the IR.
    let (boundary, target) = chosen
        .and_then(|m| hardware::boundary(program, &lowered, &consts, m.decl, m.board))
        .unwrap_or_default();
    patterns::check(program, &consts, errors);
    control::check(program, errors);
    defer::check(program, errors);
    activation::check(program, errors);
    let has_error = |e: &[Diagnostic]| e.iter().any(|d| d.severity() == Severity::Error);
    let mut lowered_ir = None;
    let mut tests = None;
    if !has_error(errors) {
        lowered_ir = lower::lower(program, &consts, &units, errors);
    }
    // The tests apart, so that they are not part of the program (Rule
    // 10.15); their lines are resolved against the tests' symbols.
    if !blocks.blocks.is_empty() && !has_error(errors) {
        tests = lower::lower_tests(program, &consts, &units, &blocks, errors);
    }
    if has_error(errors) {
        lowered_ir = None;
        tests = None;
    }
    if let Some((p, _)) = &mut lowered_ir {
        p.hardware = boundary.clone();
        p.target = target;
    }
    if let Some(t) = &mut tests {
        t.program.hardware = boundary;
        t.program.target = target;
    }
    let device = match chosen {
        Some(m) if !has_error(errors) => device::check(&lowered, m),
        _ => Vec::new(),
    };
    let errors = std::mem::take(errors);
    let names = lowered_ir.is_some().then(|| Rc::new(checked.table));
    Analysis {
        names,
        device,
        syntax: Vec::new(),
        semantic: errors,
        symbols: lowered_ir.as_ref().map(|(_, s)| s.clone()),
        ir: lowered_ir.map(|(p, _)| p),
        tests,
    }
}

/// A module named and typed: everything the passes after typing read,
/// besides the tree.
pub(crate) struct Checked {
    pub gate: features::Gate,
    pub table: names::ModuleTable,
    pub res: names::Resolutions,
    pub info: types::TypeInfo,
    pub types: types::Types,
    pub typed: infer::Typed,
    /// The test blocks' hidden declarations, by item index.
    pub hidden: HashMap<u32, test_blocks::Hidden>,
}

impl Checked {
    /// Names and types `module`; `imported` is true for a module the
    /// program imports. `units` holds the modules it imports, checked.
    pub(crate) fn new(
        module: &ast::Module,
        imported: bool,
        hidden: HashMap<u32, test_blocks::Hidden>,
        units: &units::Units,
        errors: &mut Vec<Diagnostic>,
    ) -> Checked {
        let gate = features::gate(module, imported, errors);
        let (table, res) = names::resolve(module, imported, &gate, units, errors);
        let mut types = types::Types::default();
        let info = types::lower_all(module, &gate, &table, units, &mut types, errors);
        let inputs = infer::Inputs {
            module,
            units,
            gate: &gate,
            table: &table,
            res: &res,
            info: &info,
        };
        let mut cx = infer::Ctx::new(inputs, &mut types, errors);
        infer::infer_all(&mut cx);
        let typed = cx.finish();
        Checked {
            gate,
            table,
            res,
            info,
            types,
            typed,
            hidden,
        }
    }

    /// The program the passes read: `module` with what was found.
    pub(crate) fn view<'a>(&'a self, module: &'a ast::Module) -> program::Program<'a> {
        program::Program {
            module,
            gate: &self.gate,
            table: &self.table,
            res: &self.res,
            info: &self.info,
            types: &self.types,
            typed: &self.typed,
            hidden_items: &self.hidden,
        }
    }
}

/// Names and types `module`, then gives the typed program to `passes`.
#[cfg(test)]
fn with_program(
    module: &ast::Module,
    loader: &dyn Loader,
    errors: &mut Vec<Diagnostic>,
    passes: &mut dyn FnMut(&program::Program, &mut Vec<Diagnostic>),
) {
    let units = units::load(&module.imports, loader);
    let checked = Checked::new(module, false, HashMap::new(), &units, errors);
    passes(&checked.view(module), errors);
}
