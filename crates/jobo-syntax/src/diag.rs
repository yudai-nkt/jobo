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
    /// A token the grammar does not allow here.
    UnexpectedToken,
    /// An item not ended by `;` (Rule 11.7).
    MissingSemicolon,
    /// A `;` where no item ends (Rule 11.7).
    ExtraSemicolon,
    /// Braces not closed by the end of the file.
    UnclosedDelimiter,
    /// `a < b < c` (Rule 11.14).
    ChainedComparison,
    /// A list literal outside a hardware declaration (Rule 11.14).
    ListOutsideHardware,
    /// A record literal in a head expression (Rule 11.14).
    RecordInHead,
    /// An assignment to something that is not a place (Rule 11.13).
    NotAPlace,
    /// A reserved word used as a name (Rule 11.5).
    ReservedWord,
    /// A name of the wrong case for what it names (Rule 11.4).
    WrongCase,
    /// Nesting deeper than the parser allows.
    NestingTooDeep,
    /// An annotation other than `expect` and `promote` (Rule 11.9).
    UnknownAnnotation,
    /// `@promote` on something other than `main` (Rule 11.9).
    PromoteNotOnMain,
    /// An import after a top-level item (Rule 11.8).
    ImportAfterDeclaration,
    /// `involves` with no effect (Rule 11.12).
    EmptyEffects,
    /// A grid cell that is not a gap or a cell expression (Rule 11.17).
    GridCell,
    /// An outcome with more than one argument (Rule 11.17).
    OutcomeSubject,
    /// A branch whose body declares a variable (Rule 11.17).
    LetInBranch,
    /// A row directly in a hardware, keyset, board or connector declaration (Rule 11.20).
    RowOutsideSection,
    /// Two test blocks of one name in a module (Rule 11.21).
    DuplicateTest,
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
            Code::UnexpectedToken => "unexpected_token",
            Code::MissingSemicolon => "missing_semicolon",
            Code::ExtraSemicolon => "extra_semicolon",
            Code::UnclosedDelimiter => "unclosed_delimiter",
            Code::ChainedComparison => "chained_comparison",
            Code::ListOutsideHardware => "list_outside_hardware",
            Code::RecordInHead => "record_in_head",
            Code::NotAPlace => "not_a_place",
            Code::ReservedWord => "reserved_word",
            Code::WrongCase => "wrong_case",
            Code::NestingTooDeep => "nesting_too_deep",
            Code::UnknownAnnotation => "unknown_annotation",
            Code::PromoteNotOnMain => "promote_not_on_main",
            Code::ImportAfterDeclaration => "import_after_declaration",
            Code::EmptyEffects => "empty_effects",
            Code::GridCell => "grid_cell",
            Code::OutcomeSubject => "outcome_subject",
            Code::LetInBranch => "let_in_branch",
            Code::RowOutsideSection => "row_outside_section",
            Code::DuplicateTest => "duplicate_test",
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
