//! Lexer and parser for the concrete syntax of ch. 11.

pub mod ast;
mod diag;
mod lexer;
mod parser;
mod sexpr;
mod span;
mod token;

pub use diag::{Code, Diagnostic};
pub use lexer::{DURATION_MAX, INT_MAX, LexOptions, Lexed, lex};
pub use sexpr::{sexpr_expr, sexpr_pattern, sexpr_type};
pub use span::{LineIndex, Span};
pub use token::{Comment, Keyword, Punct, Token, TokenKind};

use parser::Parser;

/// A parse result: the tree, and the syntax errors found, in source order.
/// The tree is complete even when there are errors; parts that could not
/// be read are `Error` nodes.
#[derive(Debug, Clone)]
pub struct Parse<T> {
    pub tree: T,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses one expression, the whole of `src`.
pub fn parse_expr(src: &str) -> Parse<ast::Expr> {
    let mut p = Parser::new(src, LexOptions::default());
    let tree = p.parse_expr();
    p.expect_eof("the end of the expression");
    Parse {
        tree,
        diagnostics: p.finish(),
    }
}
