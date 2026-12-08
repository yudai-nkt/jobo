//! Lexer and parser for the concrete syntax of ch. 11.

mod diag;
mod lexer;
mod span;
mod token;

pub use diag::{Code, Diagnostic};
pub use lexer::{DURATION_MAX, INT_MAX, LexOptions, Lexed, lex};
pub use span::{LineIndex, Span};
pub use token::{Comment, Keyword, Punct, Token, TokenKind};
