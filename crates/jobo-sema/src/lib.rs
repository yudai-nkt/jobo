//! Semantic analysis of one entry module: the standard library's
//! modules, names, types and coercions (plan 3a), on the tree that
//! `jobo-syntax` builds.

mod builtins;
mod diag;
mod features;
mod infer;
mod modules;
mod names;
mod types;

pub use diag::{Code, DiagKind, Diagnostic, Immutable, TypeDesc};
pub use features::Feature;
pub use jobo_diag::Severity;
use jobo_syntax::{Parse, Span, ast};

/// The result of checking a module: the syntax errors, or, when there
/// are none, the semantic diagnostics. A program is accepted when it has
/// no error; it may have warnings.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub syntax: Vec<jobo_syntax::Diagnostic>,
    pub semantic: Vec<Diagnostic>,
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
        };
    }
    let mut errors = Vec::new();
    let gate = features::gate(&parse.tree, false, &mut errors);
    let (table, resolutions) = names::resolve(&parse.tree, &gate, loader, &mut errors);
    let mut tys = types::Types::default();
    let info = types::lower_all(&parse.tree, &gate, &table, &mut tys, &mut errors);
    let mut cx = infer::Ctx::new(
        &parse.tree,
        &gate,
        &table,
        &resolutions,
        &info,
        &mut tys,
        &mut errors,
    );
    infer::infer_all(&mut cx);
    Analysis {
        syntax: Vec::new(),
        semantic: errors,
    }
}
