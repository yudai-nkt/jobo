//! Lexer and parser for the concrete syntax of ch. 11.

pub mod ast;
mod diag;
mod lexer;
mod parser;

pub use diag::{
    Choice, Code, DiagKind, Diagnostic, Found, LiteralMax, NameRole, OutcomeTakes, Part, Shape,
    What,
};
pub use jobo_diag::{LineIndex, Severity, Span};
pub use lexer::token::{Comment, Keyword, Punct, Token, TokenKind};
pub use lexer::{DURATION_MAX, INT_MAX, LexOptions, Lexed, lex};

pub use parser::fragment::{FragmentKind, parse_fragment};
pub use parser::timeline::{TimelineMode, VECTOR_NODES};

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
        p.expect_eof(Part::Expression);
        Parse {
            tree,
            diagnostics: p.finish(),
        }
    })
}

/// Parses scenario lines: the items of a test block (Rule 11.21),
/// without the block around them.
pub fn parse_scenario(src: &str) -> Parse<Vec<ast::TestItem>> {
    parser::on_parser_stack(|| {
        let mut p = Parser::new(src, LexOptions::default());
        let tree = p.parse_scenario();
        Parse {
            tree,
            diagnostics: p.finish(),
        }
    })
}

/// Parses a timeline (Rule 11.21), the whole of `src`. In scenario mode
/// its `at` nodes are checked into events; in vector mode the nodes of
/// ch. 2's vector notation are read too, and only the nodes are kept.
pub fn parse_timeline(src: &str, mode: TimelineMode) -> Parse<ast::Timeline> {
    parser::on_parser_stack(|| {
        let mut p = Parser::new(src, LexOptions::default());
        let tree = p.parse_timeline(mode, false);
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
                    Span::new(at, at + 1),
                    DiagKind::InvalidUtf8,
                )],
            }
        }
    }
}
