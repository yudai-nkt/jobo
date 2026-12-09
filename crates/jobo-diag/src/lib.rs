//! Diagnostics shared by the compiler's phases: the envelope (a span, a
//! severity, a stable code), and helpers for rendering messages. Each
//! phase keeps its own kind of diagnostic, which holds the facts of the
//! error as data; one renderer per phase turns it into text.

mod span;
pub mod text;

pub use span::{LineIndex, Span};

/// Whether a diagnostic rejects the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    /// The program is accepted; the diagnostic points at something
    /// probably unintended (Rule 7.20).
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// What a phase's diagnostic kind tells the envelope.
pub trait Kind {
    /// The coarse, stable category, such as `type_mismatch`.
    fn code(&self) -> &'static str;
    fn severity(&self) -> Severity;
    /// Appends the message, in English, to `out`. `src` is the checked
    /// text and `span` the diagnostic's; source text the message quotes
    /// is read from it by span (a span outside it quotes nothing).
    fn render(&self, src: &str, span: Span, out: &mut String);
    /// Another place the diagnostic concerns, such as a duplicate's first
    /// declaration.
    fn related(&self) -> Option<Span> {
        None
    }
}

/// One diagnostic: where, and what as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic<K> {
    pub span: Span,
    pub kind: K,
}

impl<K: Kind> Diagnostic<K> {
    pub fn new(span: Span, kind: K) -> Self {
        Diagnostic { span, kind }
    }

    pub fn code(&self) -> &'static str {
        self.kind.code()
    }

    pub fn severity(&self) -> Severity {
        self.kind.severity()
    }

    pub fn related(&self) -> Option<Span> {
        self.kind.related()
    }

    /// The message, in English; `src` is the checked text.
    pub fn render(&self, src: &str) -> String {
        let mut out = String::new();
        self.kind.render(src, self.span, &mut out);
        out
    }
}
