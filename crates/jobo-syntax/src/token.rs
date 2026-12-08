//! Tokens (Rules 11.3–11.6).

use std::fmt;

use crate::Span;

/// The reserved words of Rule 11.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyword {
    As,
    Await,
    Become,
    Behavior,
    Bind,
    Board,
    Chain,
    Claim,
    Connector,
    Const,
    Deferring,
    Else,
    End,
    Export,
    Extends,
    False,
    Fn,
    For,
    Grid,
    Hardware,
    If,
    Implements,
    Import,
    In,
    Involves,
    Keymap,
    Keyset,
    Let,
    Loop,
    Main,
    Mapping,
    Match,
    Over,
    Resident,
    Return,
    Scoped,
    SelfValue,
    State,
    Take,
    Tap,
    Test,
    True,
    Type,
    Var,
    While,
    With,
}

const KEYWORDS: [(&str, Keyword); 46] = [
    ("as", Keyword::As),
    ("await", Keyword::Await),
    ("become", Keyword::Become),
    ("behavior", Keyword::Behavior),
    ("bind", Keyword::Bind),
    ("board", Keyword::Board),
    ("chain", Keyword::Chain),
    ("claim", Keyword::Claim),
    ("connector", Keyword::Connector),
    ("const", Keyword::Const),
    ("deferring", Keyword::Deferring),
    ("else", Keyword::Else),
    ("end", Keyword::End),
    ("export", Keyword::Export),
    ("extends", Keyword::Extends),
    ("false", Keyword::False),
    ("fn", Keyword::Fn),
    ("for", Keyword::For),
    ("grid", Keyword::Grid),
    ("hardware", Keyword::Hardware),
    ("if", Keyword::If),
    ("implements", Keyword::Implements),
    ("import", Keyword::Import),
    ("in", Keyword::In),
    ("involves", Keyword::Involves),
    ("keymap", Keyword::Keymap),
    ("keyset", Keyword::Keyset),
    ("let", Keyword::Let),
    ("loop", Keyword::Loop),
    ("main", Keyword::Main),
    ("mapping", Keyword::Mapping),
    ("match", Keyword::Match),
    ("over", Keyword::Over),
    ("resident", Keyword::Resident),
    ("return", Keyword::Return),
    ("scoped", Keyword::Scoped),
    ("self", Keyword::SelfValue),
    ("state", Keyword::State),
    ("take", Keyword::Take),
    ("tap", Keyword::Tap),
    ("test", Keyword::Test),
    ("true", Keyword::True),
    ("type", Keyword::Type),
    ("var", Keyword::Var),
    ("while", Keyword::While),
    ("with", Keyword::With),
];

impl Keyword {
    pub fn from_word(word: &str) -> Option<Keyword> {
        KEYWORDS.iter().find(|(w, _)| *w == word).map(|(_, k)| *k)
    }

    pub fn as_str(self) -> &'static str {
        KEYWORDS.iter().find(|(_, k)| *k == self).unwrap().0
    }
}

/// The punctuation of Rule 11.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Punct {
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    HashBrace,
    Comma,
    Semi,
    Colon,
    Dot,
    DotDot,
    FatArrow,
    Arrow,
    At,
    Eq,
    ColonEq,
    PlusEq,
    MinusEq,
    BarEq,
    AmpEq,
    EqEq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    AndAnd,
    OrOr,
    Bar,
    Amp,
}

/// Longest first, so that the first match is the longest token.
pub(crate) const PUNCTS: [(&str, Punct); 37] = [
    ("#{", Punct::HashBrace),
    ("..", Punct::DotDot),
    ("=>", Punct::FatArrow),
    ("->", Punct::Arrow),
    (":=", Punct::ColonEq),
    ("+=", Punct::PlusEq),
    ("-=", Punct::MinusEq),
    ("|=", Punct::BarEq),
    ("&=", Punct::AmpEq),
    ("==", Punct::EqEq),
    ("!=", Punct::NotEq),
    ("<=", Punct::LtEq),
    (">=", Punct::GtEq),
    ("&&", Punct::AndAnd),
    ("||", Punct::OrOr),
    ("{", Punct::LBrace),
    ("}", Punct::RBrace),
    ("(", Punct::LParen),
    (")", Punct::RParen),
    ("[", Punct::LBracket),
    ("]", Punct::RBracket),
    (",", Punct::Comma),
    (";", Punct::Semi),
    (":", Punct::Colon),
    (".", Punct::Dot),
    ("@", Punct::At),
    ("=", Punct::Eq),
    ("<", Punct::Lt),
    (">", Punct::Gt),
    ("+", Punct::Plus),
    ("-", Punct::Minus),
    ("*", Punct::Star),
    ("/", Punct::Slash),
    ("%", Punct::Percent),
    ("!", Punct::Bang),
    ("|", Punct::Bar),
    ("&", Punct::Amp),
];

impl Punct {
    pub fn as_str(self) -> &'static str {
        PUNCTS.iter().find(|(_, p)| *p == self).unwrap().0
    }
}

/// What a token is. Names carry no text; it is read from the source by
/// the token's span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    UpperName,
    LowerName,
    Keyword(Keyword),
    Int(u64),
    /// A duration literal, in microseconds.
    Duration(u64),
    /// A lone `_`: the wildcard of patterns, the gap of grids.
    Underscore,
    /// `…`, only when lexing the specification's examples (TV 11.1).
    Ellipsis,
    Punct(Punct),
    Eof,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::UpperName => f.write_str("an upper name"),
            TokenKind::LowerName => f.write_str("a lower name"),
            TokenKind::Keyword(k) => write!(f, "`{}`", k.as_str()),
            TokenKind::Int(_) => f.write_str("an integer literal"),
            TokenKind::Duration(_) => f.write_str("a duration literal"),
            TokenKind::Underscore => f.write_str("`_`"),
            TokenKind::Ellipsis => f.write_str("`…`"),
            TokenKind::Punct(p) => write!(f, "`{}`", p.as_str()),
            TokenKind::Eof => f.write_str("the end of the file"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// Whitespace or a comment comes directly before the token (grid
    /// cells, Rule 11.17).
    pub trivia_before: bool,
}

/// A comment; `doc` for one starting with exactly `///`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comment {
    pub span: Span,
    pub doc: bool,
}
