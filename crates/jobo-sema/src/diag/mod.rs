//! Semantic errors, as data (see `jobo-syntax`'s diagnostics).

mod render;

use jobo_syntax::Span;

use crate::features::Feature;

/// The coarse, stable category of a semantic error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Code {
    /// A feature of a later step (Rule 7.26).
    LeftOut,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::LeftOut => "left_out",
        }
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
        match self.kind {
            DiagKind::LeftOut { .. } => Code::LeftOut,
        }
    }

    /// The message, in English; `src` is the checked text.
    pub fn render(&self, src: &str) -> String {
        render::render(self, src)
    }
}

/// What went wrong. Variants carry facts, never text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagKind {
    /// The program uses a feature this implementation leaves out.
    LeftOut { feature: Feature },
}
