//! Fragments of the specification's examples (TV 11.1): code that stands
//! for an item, an expression or a declaration, with `…` for omitted code.

use super::Parser;
use crate::{Diagnostic, LexOptions};

/// What a fragment was read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FragmentKind {
    Module,
    /// The items of a block.
    Items,
    /// The items of a `match` body (branches and grids).
    MatchItems,
    /// The parts of a hardware declaration.
    Parts,
    Expr,
    Type,
    Pattern,
}

const ORDER: [FragmentKind; 7] = [
    FragmentKind::Module,
    FragmentKind::Items,
    FragmentKind::MatchItems,
    FragmentKind::Parts,
    FragmentKind::Expr,
    FragmentKind::Type,
    FragmentKind::Pattern,
];

/// Reads `src` as each kind of fragment in turn and returns the first
/// reading without a syntax error; if there is none, the diagnostics of
/// reading it as a module.
pub fn parse_fragment(src: &str) -> Result<FragmentKind, Vec<Diagnostic>> {
    super::on_parser_stack(|| fragment_on_stack(src))
}

fn fragment_on_stack(src: &str) -> Result<FragmentKind, Vec<Diagnostic>> {
    let mut module_diags = Vec::new();
    for kind in ORDER {
        let diags = read_as(src, kind);
        if diags.is_empty() {
            return Ok(kind);
        }
        if kind == FragmentKind::Module {
            module_diags = diags;
        }
    }
    Err(module_diags)
}

fn read_as(src: &str, kind: FragmentKind) -> Vec<Diagnostic> {
    let mut p = Parser::new(src, LexOptions { ellipsis: true });
    match kind {
        FragmentKind::Module => {
            p.parse_module();
        }
        FragmentKind::Items => {
            p.parse_items_in(false, &mut |p| {
                let annotations = p.parse_annotations();
                let stmt = p.parse_stmt();
                Some((annotations, stmt))
            });
        }
        FragmentKind::MatchItems => {
            p.parse_items_in(false, &mut |p| p.parse_match_item());
        }
        FragmentKind::Parts => {
            p.in_hardware = true;
            p.parse_items_in(false, &mut |p| p.parse_part(false));
        }
        FragmentKind::Expr => {
            p.parse_expr();
            p.expect_eof("the end of the expression");
        }
        FragmentKind::Type => {
            p.parse_type();
            p.expect_eof("the end of the type");
        }
        FragmentKind::Pattern => {
            p.parse_pattern();
            p.expect_eof("the end of the pattern");
        }
    }
    p.finish()
}
