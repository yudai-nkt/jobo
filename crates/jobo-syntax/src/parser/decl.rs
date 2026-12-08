//! Keymaps, bases, layers, chains, residents, bindings and mappings
//! (Rules 11.18, 11.19).

use super::Parser;
use crate::ast::*;
use crate::{Code, Keyword, Punct, TokenKind};

impl Parser<'_> {
    /// `KeymapDecl ::= "keymap" LowerName (BlockParam? MatchBody | "(" Params ")" "=" Expr ";")`
    pub(crate) fn parse_keymap_decl(&mut self) -> Option<DeclKind> {
        self.bump();
        let name = self.parse_cased_name(false, "a keymap")?;
        if self.at(Punct::LBrace) {
            let body = self.parse_match_body();
            return Some(DeclKind::Keymap {
                name,
                form: KeymapForm::Match { param: None, body },
            });
        }
        if !self.expect(Punct::LParen) {
            return None;
        }
        let open = self.prev_span();
        let mut params = self.parse_params();
        if self.at(Punct::LBrace) {
            let param = self.block_param(open, &mut params);
            let body = self.parse_match_body();
            return Some(DeclKind::Keymap {
                name,
                form: KeymapForm::Match { param, body },
            });
        }
        if params.is_empty() {
            let span = open.to(self.prev_span());
            self.error(
                Code::UnexpectedToken,
                span,
                "a keymap of the form `keymap k(…) = …;` has a parameter",
            );
        }
        self.expect(Punct::Eq);
        let value = self.parse_expr();
        self.expect_semi();
        Some(DeclKind::Keymap {
            name,
            form: KeymapForm::Expr { params, value },
        })
    }

    /// `BlockParam ::= "(" LowerName ":" Type ")"`: one parameter with its
    /// type, no label and no `const`.
    fn block_param(&mut self, open: crate::Span, params: &mut Vec<Param>) -> Option<Param> {
        let ok = params.len() == 1
            && params[0].ty.is_some()
            && params[0].label.is_none()
            && !params[0].is_const;
        if !ok {
            let span = open.to(self.prev_span());
            self.error(
                Code::UnexpectedToken,
                span,
                "the parameter of a keymap, base or layer block is written `(name: Type)`",
            );
        }
        params.drain(..).next()
    }

    /// `BaseDecl` and `LayerDecl`: `("base" | "layer") LowerName BlockParam? MatchBody`
    pub(crate) fn parse_block_decl(&mut self) -> Option<DeclKind> {
        let is_base = self.at_word("base");
        self.bump();
        let what = if is_base {
            "a base block"
        } else {
            "a layer block"
        };
        let name = self.parse_cased_name(false, what)?;
        let param = if self.eat(Punct::LParen) {
            let open = self.prev_span();
            let mut params = self.parse_params();
            self.block_param(open, &mut params)
        } else {
            None
        };
        let body = self.parse_match_body();
        Some(if is_base {
            DeclKind::Base { name, param, body }
        } else {
            DeclKind::Layer { name, param, body }
        })
    }

    /// `ResidentDecl ::= "resident" LowerName (Block | "=" Expr ";")`
    pub(crate) fn parse_resident_decl(&mut self) -> Option<DeclKind> {
        self.bump();
        let name = self.parse_cased_name(false, "a resident")?;
        let body = if self.at(Punct::LBrace) {
            ResidentBody::Block(self.parse_block())
        } else {
            self.expect(Punct::Eq);
            let e = self.parse_expr();
            self.expect_semi();
            ResidentBody::Expr(e)
        };
        Some(DeclKind::Resident { name, body })
    }

    /// `BindDecl ::= "bind" ValuePath "=" Expr ";"`
    pub(crate) fn parse_bind_decl(&mut self) -> DeclKind {
        self.bump();
        let target = self.parse_head();
        if !is_value_path(&target) {
            self.error(
                Code::UnexpectedToken,
                target.span,
                "`bind` names an indicator: `bind CapsInd = …;`",
            );
        }
        self.expect(Punct::Eq);
        let value = self.parse_expr();
        self.expect_semi();
        DeclKind::Bind { target, value }
    }

    /// `MappingDecl ::= "mapping" LowerName "(" LowerName "," LowerName ","? ")" Block`
    pub(crate) fn parse_mapping_decl(&mut self) -> Option<DeclKind> {
        self.bump();
        let name = self.parse_cased_name(false, "a mapping")?;
        self.expect(Punct::LParen);
        let claim = self.parse_cased_name(false, "a parameter")?;
        self.expect(Punct::Comma);
        let mods = self.parse_cased_name(false, "a parameter")?;
        self.eat(Punct::Comma);
        self.expect(Punct::RParen);
        let body = self.parse_block();
        Some(DeclKind::Mapping {
            name,
            claim,
            mods,
            body,
        })
    }

    /// `ChainExpr ::= "chain" HeadExpr "{" (UpperName "=>" Expr ";")* "}" "over" Expr`.
    /// The expression after `over` extends as far as an expression can.
    pub(crate) fn parse_chain(&mut self) -> Expr {
        let start = self.bump().span;
        if !self.enter() {
            return self.error_expr();
        }
        let head = self.parse_head();
        let mut entries = Vec::new();
        if self.expect(Punct::LBrace) {
            entries = self.nested(|p| {
                p.parse_items(|p| {
                    if p.ellipsis && p.kind() == TokenKind::Ellipsis {
                        p.bump();
                        return None;
                    }
                    let name = p.parse_cased_name(true, "a layer")?;
                    p.expect(Punct::FatArrow);
                    Some((name, p.parse_expr()))
                })
            });
        }
        if !self.eat_kw(Keyword::Over) {
            let t = self.peek();
            let message = format!(
                "expected `over` after a layer chain, found {}",
                self.describe(t)
            );
            self.error(Code::UnexpectedToken, t.span, message);
        }
        let over = self.parse_expr();
        self.leave();
        let span = start.to(over.span);
        Expr {
            kind: ExprKind::Chain {
                head: Box::new(head),
                entries,
                over: Box::new(over),
            },
            span,
        }
    }
}

/// `ValuePath ::= (LowerName ".")* UpperName ("." Name)*`
fn is_value_path(e: &Expr) -> bool {
    fn names(e: &Expr, out: &mut Vec<bool>) -> bool {
        match &e.kind {
            ExprKind::Name(n) => {
                out.push(n.is_upper());
                true
            }
            ExprKind::Field { expr, name } => {
                names(expr, out) && {
                    out.push(name.is_upper());
                    true
                }
            }
            _ => false,
        }
    }
    let mut upper = Vec::new();
    names(e, &mut upper) && upper.contains(&true)
}
