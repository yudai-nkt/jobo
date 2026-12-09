//! Semantic errors, as data (see `jobo-syntax`'s diagnostics).

mod render;

use jobo_syntax::Span;

/// The coarse, stable category of a semantic error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Code {}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {}
    }
}

/// One semantic error: where, and what went wrong as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub kind: DiagKind,
}

impl Diagnostic {
    pub fn new(span: Span, kind: DiagKind) -> Self {
        Diagnostic { span, kind }
    }

    pub fn code(&self) -> Code {
        match self.kind {}
    }

    /// The message, in English; `src` is the checked text.
    pub fn render(&self, src: &str) -> String {
        render::render(self, src)
    }
}

/// What went wrong. Variants carry facts, never text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagKind {}
