//! Tokens (Rules 11.3–11.6).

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
    Scenario,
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

const KEYWORDS: [(&str, Keyword); 47] = [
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
    ("scenario", Keyword::Scenario),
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
    BarEq,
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
pub(crate) const PUNCTS: [(&str, Punct); 34] = [
    ("#{", Punct::HashBrace),
    ("..", Punct::DotDot),
    ("=>", Punct::FatArrow),
    ("->", Punct::Arrow),
    (":=", Punct::ColonEq),
    ("|=", Punct::BarEq),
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

impl TokenKind {
    /// How a message names a token of this kind.
    pub(crate) fn describe(self, out: &mut String) {
        let (open, text, close) = match self {
            TokenKind::UpperName => ("", "an upper name", ""),
            TokenKind::LowerName => ("", "a lower name", ""),
            TokenKind::Keyword(k) => ("`", k.as_str(), "`"),
            TokenKind::Int(_) => ("", "an integer literal", ""),
            TokenKind::Duration(_) => ("", "a duration literal", ""),
            TokenKind::Underscore => ("", "`_`", ""),
            TokenKind::Ellipsis => ("", "`…`", ""),
            TokenKind::Punct(p) => ("`", p.as_str(), "`"),
            TokenKind::Eof => ("", "the end of the file", ""),
        };
        out.push_str(open);
        out.push_str(text);
        out.push_str(close);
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
