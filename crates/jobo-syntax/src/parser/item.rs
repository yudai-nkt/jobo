//! Modules, imports, annotations, declarations, types and parameters
//! (Rules 11.8–11.12).

use super::Parser;
use crate::ast::*;
use crate::{Code, Keyword, Punct, TokenKind};

impl Parser<'_> {
    // ---- Annotations (Rule 11.9) ----

    /// `Annotation*`
    pub(crate) fn parse_annotations(&mut self) -> Vec<Annotation> {
        let mut out = Vec::new();
        while self.at(Punct::At) && self.peek_at(1).kind == TokenKind::LowerName {
            out.push(self.parse_annotation());
        }
        out
    }

    /// `Annotation ::= "@" LowerName "(" LowerName ("," LowerName)* ","? ")"`
    pub(crate) fn parse_annotation(&mut self) -> Annotation {
        let at = self.bump();
        let name = self
            .parse_cased_name(false, "an annotation")
            .unwrap_or(Name {
                text: String::new(),
                span: at.span,
            });
        let mut args = Vec::new();
        if self.expect(Punct::LParen) {
            args = self.parse_list(Punct::RParen, |p| p.parse_cased_name(false, "a warning"));
        }
        Annotation {
            name,
            args,
            span: at.span.to(self.prev_span()),
        }
    }

    // ---- Types (Rule 11.10) ----

    /// `Type ::= TypePath ("<" Type,* ">")? | "(" ")" | FnType`
    pub(crate) fn parse_type(&mut self) -> Type {
        let start = self.peek().span;
        if !self.enter() {
            return Type::Error(start);
        }
        let ty = if self.eat(Punct::LParen) {
            let params = self.parse_list(Punct::RParen, |p| Some(p.parse_type()));
            if self.eat(Punct::Arrow) {
                let ret = self.parse_type();
                Type::Fn {
                    params,
                    span: start.to(self.prev_span()),
                    ret: Box::new(ret),
                }
            } else if params.is_empty() {
                Type::Unit(start.to(self.prev_span()))
            } else {
                let t = self.peek();
                let message = format!(
                    "expected `->` after the parameter types of a function type, found {}",
                    self.describe(t)
                );
                self.error(Code::UnexpectedToken, t.span, message);
                Type::Error(start)
            }
        } else {
            match self.parse_type_path() {
                Some(path) => {
                    let args = if self.eat(Punct::Lt) {
                        self.parse_list(Punct::Gt, |p| Some(p.parse_type()))
                    } else {
                        vec![]
                    };
                    Type::Path {
                        path,
                        args,
                        span: start.to(self.prev_span()),
                    }
                }
                None => Type::Error(start),
            }
        };
        self.leave();
        ty
    }

    /// `TypePath ::= (Name ".")* UpperName`
    pub(crate) fn parse_type_path(&mut self) -> Option<Vec<Name>> {
        let mut path = vec![self.parse_name("a type")?];
        while self.at(Punct::Dot)
            && matches!(
                self.peek_at(1).kind,
                TokenKind::UpperName | TokenKind::LowerName
            )
        {
            self.bump();
            let t = self.bump();
            path.push(self.name_of(t));
        }
        let last = path.last().unwrap();
        if !last.is_upper() {
            let (span, text) = (last.span, last.text.clone());
            self.error(
                Code::WrongCase,
                span,
                format!("`{text}`: a type has an upper name"),
            );
        }
        Some(path)
    }

    // ---- Parameters (Rule 11.12) ----

    /// `Params? ")"`, after the opening parenthesis.
    pub(crate) fn parse_params(&mut self) -> Vec<Param> {
        self.parse_list(Punct::RParen, |p| p.parse_param())
    }

    /// `Param ::= "const"? (Label LowerName | LowerName) (":" Type)?`
    pub(crate) fn parse_param(&mut self) -> Option<Param> {
        let doc = self.doc_before();
        let is_const = self.eat_kw(Keyword::Const);
        let label = if self.label_at(0) && self.peek_at(1).kind == TokenKind::LowerName {
            self.parse_label()
        } else {
            None
        };
        let name = self.parse_cased_name(false, "a parameter")?;
        let ty = self.eat(Punct::Colon).then(|| self.parse_type());
        Some(Param {
            doc,
            is_const,
            label,
            name,
            ty,
        })
    }

    /// The doc comments directly before the current token (Rule 11.3).
    pub(crate) fn doc_before(&self) -> Option<crate::Span> {
        None
    }

    // ---- Until Task 4 ----

    pub(crate) fn parse_match(&mut self) -> Expr {
        let t = self.bump();
        self.error(
            Code::UnexpectedToken,
            t.span,
            "`match` is not supported yet",
        );
        self.error_expr()
    }

    pub(crate) fn parse_chain(&mut self) -> Expr {
        let t = self.bump();
        self.error(
            Code::UnexpectedToken,
            t.span,
            "`chain` is not supported yet",
        );
        self.error_expr()
    }
}
