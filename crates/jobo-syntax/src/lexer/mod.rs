//! The lexer: source text to tokens and trivia (Rules 11.2–11.6).

pub mod token;

use crate::{Code, Comment, Diagnostic, Keyword, Span, Token, TokenKind};
use token::PUNCTS;

/// `Int.MAX` (Rule 7.8).
pub const INT_MAX: u64 = (1 << 31) - 1;
/// `Duration.MAX`, in microseconds (Rule 7.9).
pub const DURATION_MAX: u64 = (1 << 63) - 1;

#[derive(Debug, Clone, Copy, Default)]
pub struct LexOptions {
    /// Read `…` as an `Ellipsis` token instead of a syntax error. Only the
    /// examples of the specification use it (TV 11.1).
    pub ellipsis: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Lexed {
    /// The tokens, ending with `Eof`.
    pub tokens: Vec<Token>,
    pub comments: Vec<Comment>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Splits `src` into tokens and trivia, taking the longest token at each
/// point (Rule 11.3). After an error it continues with the next character.
pub fn lex(src: &str, opts: LexOptions) -> Lexed {
    Lexer {
        src,
        pos: 0,
        trivia: false,
        out: Lexed::default(),
        opts,
    }
    .run()
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    trivia: bool,
    out: Lexed,
    opts: LexOptions,
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Lexer<'_> {
    fn run(mut self) -> Lexed {
        while let Some(c) = self.peek() {
            let start = self.pos;
            match c {
                ' ' | '\t' | '\n' | '\r' => {
                    self.pos += 1;
                    self.trivia = true;
                }
                '/' if self.rest().starts_with("//") => self.line_comment(),
                '/' if self.rest().starts_with("/*") => self.block_comment(),
                '0'..='9' => self.number(),
                'A'..='Z' | 'a'..='z' | '_' => self.name(),
                '…' if self.opts.ellipsis => {
                    self.pos += c.len_utf8();
                    self.push(TokenKind::Ellipsis, start);
                }
                c if !c.is_ascii() => self.non_ascii(),
                _ => {
                    if let Some((text, p)) = PUNCTS.iter().find(|(t, _)| self.rest().starts_with(t))
                    {
                        self.pos += text.len();
                        self.push(TokenKind::Punct(*p), start);
                    } else {
                        self.pos += 1;
                        self.error(
                            Code::UnexpectedChar,
                            start,
                            format!("unexpected character {c:?}"),
                        );
                        self.trivia = true;
                    }
                }
            }
        }
        let end = self.src.len();
        self.out.tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(end, end),
            trivia_before: self.trivia,
        });
        self.out
    }

    fn rest(&self) -> &str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.out.tokens.push(Token {
            kind,
            span: Span::new(start, self.pos),
            trivia_before: self.trivia,
        });
        self.trivia = false;
    }

    fn error(&mut self, code: Code, start: usize, message: String) {
        self.out
            .diagnostics
            .push(Diagnostic::new(code, Span::new(start, self.pos), message));
    }

    fn line_comment(&mut self) {
        let start = self.pos;
        let len = self.rest().find('\n').unwrap_or(self.rest().len());
        let text = &self.rest()[..len];
        let doc = text.starts_with("///") && !text.starts_with("////");
        self.pos += len;
        self.out.comments.push(Comment {
            span: Span::new(start, self.pos),
            doc,
        });
        self.trivia = true;
    }

    /// Block comments nest (Rule 11.3).
    fn block_comment(&mut self) {
        let start = self.pos;
        let mut depth = 0;
        while self.pos < self.src.len() {
            if self.rest().starts_with("/*") {
                depth += 1;
                self.pos += 2;
            } else if self.rest().starts_with("*/") {
                depth -= 1;
                self.pos += 2;
                if depth == 0 {
                    break;
                }
            } else {
                self.pos += self.peek().map_or(1, char::len_utf8);
            }
        }
        if depth > 0 {
            self.error(
                Code::UnclosedComment,
                start,
                "this block comment is not closed by the end of the file".into(),
            );
        }
        self.out.comments.push(Comment {
            span: Span::new(start, self.pos),
            doc: false,
        });
        self.trivia = true;
    }

    /// A run of characters outside the ASCII range is one error.
    fn non_ascii(&mut self) {
        let start = self.pos;
        let bom = self.peek() == Some('\u{feff}');
        while let Some(c) = self.peek() {
            if c.is_ascii() || (c == '…' && self.opts.ellipsis) {
                break;
            }
            self.pos += c.len_utf8();
        }
        let message = if bom {
            "a byte order mark is not allowed; code is ASCII (save the file as UTF-8 without BOM)"
                .to_string()
        } else {
            format!(
                "{:?} is outside the ASCII range; only comments may contain it",
                &self.src[start..self.pos]
            )
        };
        self.error(Code::NonAscii, start, message);
        self.trivia = true;
    }

    fn name(&mut self) {
        let start = self.pos;
        let len = self
            .rest()
            .find(|c: char| !is_name_char(c))
            .unwrap_or(self.rest().len());
        self.pos += len;
        let word = &self.src[start..self.pos];
        let kind = if word == "_" {
            TokenKind::Underscore
        } else if let Some(k) = Keyword::from_word(word) {
            TokenKind::Keyword(k)
        } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
            TokenKind::UpperName
        } else {
            TokenKind::LowerName
        };
        self.push(kind, start);
    }

    /// `IntLit ::= Digit ("_"? Digit)*`, optionally followed by a unit
    /// (Rule 11.6). The whole run of name characters is one literal, so
    /// `200m` and `5msx` are errors rather than a literal and a name.
    fn number(&mut self) {
        let start = self.pos;
        let len = self
            .rest()
            .find(|c: char| !is_name_char(c))
            .unwrap_or(self.rest().len());
        self.pos += len;
        let text = &self.src[start..self.pos];
        let digits_end = text
            .find(|c: char| !(c.is_ascii_digit() || c == '_'))
            .unwrap_or(text.len());
        let (digits, unit) = text.split_at(digits_end);
        let well_formed = !digits.ends_with('_')
            && !digits.contains("__")
            && matches!(unit, "" | "us" | "ms" | "s");
        if !well_formed {
            self.error(
                Code::BadLiteral,
                start,
                format!("`{text}` is not a literal; a duration ends with `us`, `ms` or `s`"),
            );
            self.push(TokenKind::Int(0), start);
            return;
        }
        let value = digits
            .bytes()
            .filter(u8::is_ascii_digit)
            .try_fold(0u64, |v, d| {
                v.checked_mul(10)?.checked_add(u64::from(d - b'0'))
            });
        let scale = match unit {
            "s" => Some(1_000_000),
            "ms" => Some(1_000),
            "us" => Some(1),
            _ => None,
        };
        let (kind, max, what) = match scale {
            None => (value.map(TokenKind::Int), INT_MAX, "Int.MAX"),
            Some(s) => (
                value
                    .and_then(|v| v.checked_mul(s))
                    .map(TokenKind::Duration),
                DURATION_MAX,
                "Duration.MAX",
            ),
        };
        match kind {
            Some(TokenKind::Int(v) | TokenKind::Duration(v)) if v <= max => {
                self.push(kind.unwrap(), start)
            }
            _ => {
                self.error(
                    Code::LiteralTooLarge,
                    start,
                    format!("`{text}` exceeds `{what}`"),
                );
                self.push(
                    if scale.is_some() {
                        TokenKind::Duration(0)
                    } else {
                        TokenKind::Int(0)
                    },
                    start,
                );
            }
        }
    }
}
