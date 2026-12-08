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

pub use parser::fragment::{FragmentKind, parse_fragment};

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
    parser::on_parser_stack(|| {
        let mut p = Parser::new(src, LexOptions::default());
        let tree = p.parse_expr();
        p.expect_eof("the end of the expression");
        Parse {
            tree,
            diagnostics: p.finish(),
        }
    })
}

/// Parses a module (Rule 11.8).
pub fn parse_module(src: &str) -> Parse<ast::Module> {
    parser::on_parser_stack(|| {
        let mut p = Parser::new(src, LexOptions::default());
        let tree = p.parse_module();
        Parse {
            tree,
            diagnostics: p.finish(),
        }
    })
}

/// Parses a module from bytes: a file that is not UTF-8 is a syntax error
/// at its first invalid byte (Rule 11.2).
pub fn parse_bytes(bytes: &[u8]) -> Parse<ast::Module> {
    match std::str::from_utf8(bytes) {
        Ok(src) => parse_module(src),
        Err(e) => {
            let at = e.valid_up_to();
            Parse {
                tree: ast::Module::default(),
                diagnostics: vec![Diagnostic::new(
                    Code::InvalidUtf8,
                    Span::new(at, at + 1),
                    "the file is not UTF-8 text",
                )],
            }
        }
    }
}
