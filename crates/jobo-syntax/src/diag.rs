//! Diagnostics: syntax errors (Rule 11.22).

use std::fmt;

use crate::Span;

/// The kind of a syntax error. The names are this implementation's;
/// the conformance suite does not depend on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Code {
    /// A character outside the ASCII range outside a comment (Rule 11.2).
    NonAscii,
    /// The file is not UTF-8 (Rule 11.2).
    InvalidUtf8,
    /// A block comment not closed by the end of the file (Rule 11.3).
    UnclosedComment,
    /// A malformed literal, such as `200m` (Rule 11.6).
    BadLiteral,
    /// A literal above `Int.MAX` or `Duration.MAX` (Rule 11.6).
    LiteralTooLarge,
    /// A character that starts no token (Rule 11.2).
    UnexpectedChar,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::NonAscii => "non_ascii",
            Code::InvalidUtf8 => "invalid_utf8",
            Code::UnclosedComment => "unclosed_comment",
            Code::BadLiteral => "bad_literal",
            Code::LiteralTooLarge => "literal_too_large",
            Code::UnexpectedChar => "unexpected_char",
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One syntax error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: Code,
    pub span: Span,
    pub message: String,
}

impl Diagnostic {
    pub fn new(code: Code, span: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            code,
            span,
            message: message.into(),
        }
    }
}
