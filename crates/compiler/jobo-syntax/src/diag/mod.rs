//! Diagnostics: syntax errors (Rule 11.22).

mod render;

use crate::ast::BinOp;
use crate::{Keyword, Punct, Span, TokenKind};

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
    /// Two test or scenario blocks of one name in a module (Rule 11.21).
    DuplicateTest,
    /// A scenario part after the start of the timeline (Rule 11.21).
    PartAfterTimeline,
    /// Two nodes of a timeline without an end between them (Rule 11.21).
    NodeEnd,
    /// A property with a space around its `=` (Rule 11.21).
    PropertySpace,
    /// A malformed time in a timeline (Rule 11.21).
    BadTime,
    /// A node that is not one of the timeline's here (Rule 11.21).
    UnknownNode,
    /// A node with the wrong arguments or children (Rule 11.21).
    NodeShape,
    /// A character a timeline's comment cannot contain (Rule 11.21).
    CommentChar,
    /// A word that KDL reserves, as a name in a timeline (Rule 11.21).
    KdlKeyword,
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
            Code::PartAfterTimeline => "part_after_timeline",
            Code::NodeEnd => "node_end",
            Code::PropertySpace => "property_space",
            Code::BadTime => "bad_time",
            Code::UnknownNode => "unknown_node",
            Code::NodeShape => "node_shape",
            Code::CommentChar => "comment_char",
            Code::KdlKeyword => "kdl_keyword",
        }
    }
}

/// One syntax error: where, and what went wrong as data. Text comes from
/// [`Diagnostic::render`].
pub type Diagnostic = jobo_diag::Diagnostic<DiagKind>;

impl DiagKind {
    /// The coarse, stable category of the error.
    pub fn code(&self) -> Code {
        match self {
            DiagKind::UnexpectedChar { .. } => Code::UnexpectedChar,
            DiagKind::UnclosedComment => Code::UnclosedComment,
            DiagKind::NonAscii | DiagKind::ByteOrderMark => Code::NonAscii,
            DiagKind::BadLiteral => Code::BadLiteral,
            DiagKind::LiteralTooLarge { .. } => Code::LiteralTooLarge,
            DiagKind::InvalidUtf8 => Code::InvalidUtf8,
            DiagKind::Expected { .. }
            | DiagKind::KeymapNeedsParameter
            | DiagKind::BlockParameter
            | DiagKind::BindTarget
            | DiagKind::CompoundAssignment { .. }
            | DiagKind::UnionOutsideScoped
            | DiagKind::EmptyGrid => Code::UnexpectedToken,
            DiagKind::MissingSemicolon { .. } => Code::MissingSemicolon,
            DiagKind::ExtraSemicolon => Code::ExtraSemicolon,
            DiagKind::UnclosedBrace => Code::UnclosedDelimiter,
            DiagKind::ChainedComparison => Code::ChainedComparison,
            DiagKind::ListOperand | DiagKind::ListOutsideHardware => Code::ListOutsideHardware,
            DiagKind::RecordInHead => Code::RecordInHead,
            DiagKind::NotAPlace => Code::NotAPlace,
            DiagKind::ReservedWord { .. } => Code::ReservedWord,
            DiagKind::WrongCase { .. } | DiagKind::PatternPathCase => Code::WrongCase,
            DiagKind::NestingTooDeep { .. } => Code::NestingTooDeep,
            DiagKind::UnknownAnnotation => Code::UnknownAnnotation,
            DiagKind::PromoteNotOnMain => Code::PromoteNotOnMain,
            DiagKind::ImportAfterDeclaration => Code::ImportAfterDeclaration,
            DiagKind::EmptyEffects => Code::EmptyEffects,
            DiagKind::GridCell { .. } => Code::GridCell,
            DiagKind::OutcomeArity { .. } => Code::OutcomeSubject,
            DiagKind::LetInBranch => Code::LetInBranch,
            DiagKind::RowOutsideSection => Code::RowOutsideSection,
            DiagKind::DuplicateTest => Code::DuplicateTest,
            DiagKind::PartAfterTimeline => Code::PartAfterTimeline,
            DiagKind::NodeEnd => Code::NodeEnd,
            DiagKind::PropertySpace => Code::PropertySpace,
            DiagKind::BadTime => Code::BadTime,
            DiagKind::UnknownNode { .. } => Code::UnknownNode,
            DiagKind::NodeShape { .. } => Code::NodeShape,
            DiagKind::CommentChar { .. } => Code::CommentChar,
            DiagKind::KdlKeyword => Code::KdlKeyword,
        }
    }
}

impl jobo_diag::Kind for DiagKind {
    fn code(&self) -> &'static str {
        DiagKind::code(self).as_str()
    }

    fn severity(&self) -> jobo_diag::Severity {
        jobo_diag::Severity::Error
    }

    fn render(&self, src: &str, span: Span, out: &mut String) {
        render::render(self, src, span, out)
    }
}

/// What went wrong. Variants carry the facts a message needs, never text:
/// source text is quoted by span, the diagnostic's own unless a field
/// names another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagKind {
    /// A character that starts no token.
    UnexpectedChar {
        c: char,
    },
    UnclosedComment,
    /// Non-ASCII text outside a comment: the diagnostic's span.
    NonAscii,
    ByteOrderMark,
    /// A number with a unit that is not `us`, `ms` or `s`: the span.
    BadLiteral,
    /// A literal above its type's maximum: the span.
    LiteralTooLarge {
        max: LiteralMax,
    },
    InvalidUtf8,
    /// Something else was expected here.
    Expected {
        what: What,
        found: Found,
    },
    /// An item not ended by `;`; `after_item` in a braced list of items.
    MissingSemicolon {
        found: Found,
        after_item: bool,
    },
    ExtraSemicolon,
    /// The end of the file inside braces.
    UnclosedBrace,
    /// `keymap k() = …;`
    KeymapNeedsParameter,
    /// A keymap, base or layer block parameter not written `(name: Type)`.
    BlockParameter,
    /// `bind` followed by something other than a value path.
    BindTarget,
    /// `x += e` and the like.
    CompoundAssignment {
        op: BinOp,
    },
    ChainedComparison,
    /// A record literal in a head expression: the span.
    RecordInHead,
    /// A list literal as an operand inside a hardware argument.
    ListOperand,
    ListOutsideHardware,
    /// `x |= s` without `scoped`.
    UnionOutsideScoped,
    NotAPlace,
    ImportAfterDeclaration,
    EmptyEffects,
    /// An annotation other than `expect` and `promote`: its name is the span.
    UnknownAnnotation,
    PromoteNotOnMain,
    ReservedWord {
        word: Keyword,
        role: NameRole,
    },
    /// A name of the wrong case: the span.
    WrongCase {
        role: NameRole,
        upper: bool,
    },
    /// A value path in a pattern with no upper-case name.
    PatternPathCase,
    NestingTooDeep {
        limit: u32,
    },
    /// A row directly in a declaration: the row is the span.
    RowOutsideSection,
    LetInBranch,
    /// A second argument to an outcome.
    OutcomeArity {
        takes: OutcomeTakes,
    },
    EmptyGrid,
    /// A grid cell that is not one: the cell's text and its row's.
    GridCell {
        cell: Span,
        row: Span,
    },
    /// A second test or scenario block of a name: the name is the span.
    DuplicateTest,
    /// `keyset`, `keymap` or `deferral_capacity` in a scenario block after
    /// its timeline started: the word is the span.
    PartAfterTimeline,
    /// A node of a timeline that starts on the line of the node before it,
    /// with no `;` between them: the start of the second is the span.
    NodeEnd,
    /// A property of a timeline's node with a space between its name, `=` and
    /// value (Rule 11.21): the `=` is the span.
    PropertySpace,
    /// A time of a timeline that is not a decimal integer literal without
    /// `_`, at most `Int.MAX`, optionally followed by `.` and one to three
    /// digits, with no trivia inside: the time as written is the span.
    BadTime,
    /// A node of a timeline whose name is not one that may stand where it
    /// does: the name is the span. `vector` when the name is one of the
    /// vector notation of ch. 2, which a scenario cannot use.
    UnknownNode {
        vector: bool,
    },
    /// A node of a timeline whose name may stand here, with the wrong
    /// arguments, properties or children: its name, or the property's, is
    /// the span. `shape` is the form the node has.
    NodeShape {
        shape: Shape,
    },
    /// A character that a comment in a timeline cannot contain, so that
    /// KDL reads the comment alike (Rule 11.21): the character is the span.
    CommentChar {
        c: char,
    },
    /// `true`, `false`, `null`, `inf` or `nan` alone, as a node's name or
    /// value in a timeline: KDL v2 does not read it as an identifier, so
    /// the timeline would not be KDL (Rule 11.21). The word is the span.
    KdlKeyword,
}

/// The form of a node of a timeline, for a node written otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// `at 200 { … }`, with at least one child.
    At,
    /// `expect { … }`, last in its `at` node, once, with at least one
    /// output.
    Expect,
    /// `press K0`, `release K0`.
    Key,
    /// `step E0 cw`.
    Step,
    /// `led Caps on`.
    Led,
    /// `kb LShift A`, `kb`, and the same for `cc`.
    Report,
    /// `ind CapsInd on`.
    Ind,
    /// `bootloader`, `bootloader RightHalf`.
    Bootloader,
    /// `suspend`, `resume`, `reset`: no arguments.
    Bare,
    /// A property `name=value`, which only the vector notation of ch. 2
    /// has.
    Property,
}

/// The maximum a literal exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiteralMax {
    Int,
    Duration,
}

/// The token found where something else was expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub kind: TokenKind,
    pub span: Span,
}

/// What was expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Punct(Punct),
    Name(NameRole),
    EndOf(Part),
    Choice(Choice),
    /// `over` after a layer chain.
    OverAfterChain,
    NameAfterDot,
    Expression,
    /// `in` of a `for` loop.
    In,
    /// `:=` or `|=` after a scoped place.
    ScopedAssign,
    Declaration,
    EffectAfterComma,
    /// `->` after the parameter types of a function type.
    FnTypeArrow,
    Label,
    /// `on`, `off` or `_` in an LED outcome.
    LedState,
    Outcome,
    IntLiteral,
    /// `assert`, the start of a test block's item.
    Assertion,
    /// `assert`, where a line of a pre-#77 scenario stands in a test block:
    /// the hint names the `scenario` block.
    AssertionOrScenario,
    /// A node of a timeline.
    Node,
    /// An argument of a node: a name or a time.
    NodeValue,
    /// A time of a timeline.
    Time,
}

/// What a name, or a list of them, stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameRole {
    Name,
    Annotation,
    BaseBlock,
    Behavior,
    Board,
    Connector,
    Constant,
    Encoder,
    Function,
    Half,
    Hardware,
    HostLed,
    Indicator,
    Key,
    Keymap,
    Keyset,
    Layer,
    LayerBlock,
    LoopVariable,
    Mapping,
    Module,
    Parameter,
    Pattern,
    Resident,
    SharedState,
    TestBlock,
    Scenario,
    Type,
    Variable,
    Variant,
    Warning,
}

/// A fragment whose end was expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Expression,
    Pattern,
    Type,
}

/// A pair of contextual keywords in a test line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    OnOff,
    CwCcw,
}

impl Choice {
    /// The two words; the first means true.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Choice::OnOff => ("on", "off"),
            Choice::CwCcw => ("cw", "ccw"),
        }
    }
}

/// What an outcome takes, when it was given more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeTakes {
    Subject,
    Duration,
    Pattern,
}
