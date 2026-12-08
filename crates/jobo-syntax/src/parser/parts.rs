//! Hardware, keyset, board and connector declarations (Rule 11.20).

use super::Parser;
use crate::ast::*;
use crate::{Code, Keyword, Punct, TokenKind};

const PART_KINDS: [&str; 4] = ["matrix", "round_robin", "encoder", "indicator"];

impl Parser<'_> {
    /// `HardwareDecl`, `KeysetDecl`, `BoardDecl`, `ConnectorDecl`.
    pub(crate) fn parse_hardware_like(&mut self) -> Option<DeclKind> {
        let kw = self.bump();
        let what = match kw.kind {
            TokenKind::Keyword(Keyword::Hardware) => "a hardware declaration",
            TokenKind::Keyword(Keyword::Keyset) => "a keyset",
            TokenKind::Keyword(Keyword::Board) => "a board",
            _ => "a connector",
        };
        let name = self.parse_cased_name(true, what)?;
        let kind = match kw.kind {
            TokenKind::Keyword(Keyword::Hardware) => {
                let implements = self
                    .eat_kw(Keyword::Implements)
                    .then(|| self.parse_type_path_type());
                let parts = self.parse_parts(true);
                DeclKind::Hardware {
                    name,
                    implements,
                    parts,
                }
            }
            TokenKind::Keyword(Keyword::Keyset) => {
                let extends = self
                    .eat_kw(Keyword::Extends)
                    .then(|| self.parse_type_path_type());
                let parts = self.parse_parts(true);
                DeclKind::Keyset {
                    name,
                    extends,
                    parts,
                }
            }
            TokenKind::Keyword(Keyword::Board) => {
                let mut implements = Vec::new();
                if self.eat_kw(Keyword::Implements) {
                    implements.push(self.parse_type_path_type());
                    while self.eat(Punct::Comma) {
                        implements.push(self.parse_type_path_type());
                    }
                }
                let parts = self.parse_parts(true);
                DeclKind::Board {
                    name,
                    implements,
                    parts,
                }
            }
            _ => {
                let parts = self.parse_parts(true);
                DeclKind::Connector { name, parts }
            }
        };
        Some(kind)
    }

    /// `Parts ::= "{" (Annotation* Part ";")* "}"`. `top` for the parts
    /// directly in a declaration, where a row cannot stand.
    fn parse_parts(&mut self, top: bool) -> Vec<Part> {
        if !self.expect(Punct::LBrace) {
            return vec![];
        }
        if !self.enter() {
            return vec![];
        }
        let saved = std::mem::replace(&mut self.in_hardware, true);
        let parts = self.nested(|p| p.parse_items(|p| p.parse_part(top)));
        self.in_hardware = saved;
        self.leave();
        parts
    }

    /// `Part`, told apart by its first tokens in the order Rule 11.20 gives.
    pub(crate) fn parse_part(&mut self, top: bool) -> Option<Part> {
        let annotations = self.parse_annotations();
        self.reject_promote(&annotations);
        let start = self.peek();
        let next = self.peek_at(1).kind;
        let is_name = |k: TokenKind| matches!(k, TokenKind::UpperName | TokenKind::LowerName);
        let kind = if start.kind == TokenKind::Ellipsis && self.ellipsis {
            self.bump();
            PartKind::Elided
        } else if self.label_at(0) && next == TokenKind::Punct(Punct::Colon) {
            let label = self.parse_label()?;
            self.bump();
            PartKind::Setting {
                label,
                value: self.parse_list_value(),
            }
        } else if is_name(start.kind) && next == TokenKind::Punct(Punct::Eq) {
            self.bump();
            self.bump();
            PartKind::Wiring {
                name: self.name_of(start),
                value: self.parse_expr(),
            }
        } else if start.kind == TokenKind::UpperName && next == TokenKind::Punct(Punct::Colon) {
            self.bump();
            self.bump();
            PartKind::Half {
                name: self.name_of(start),
                cells: self.parse_row()?,
            }
        } else if start.kind == TokenKind::LowerName
            && PART_KINDS.contains(&self.text(start))
            && next == TokenKind::UpperName
            && matches!(
                self.peek_at(2).kind,
                TokenKind::Punct(Punct::Eq | Punct::Semi)
            )
        {
            self.bump();
            let name_tok = self.bump();
            let value = self.eat(Punct::Eq).then(|| self.parse_expr());
            PartKind::Named {
                kind: self.name_of(start),
                name: self.name_of(name_tok),
                value,
            }
        } else if is_name(start.kind)
            && (next == TokenKind::Punct(Punct::LBrace)
                || (is_name(next) && self.peek_at(2).kind == TokenKind::Punct(Punct::LBrace)))
        {
            self.bump();
            let second = if is_name(self.kind()) {
                let t = self.bump();
                Some(self.name_of(t))
            } else {
                None
            };
            PartKind::Section {
                name: self.name_of(start),
                second,
                parts: self.parse_parts(false),
            }
        } else if top {
            let mut end = self.pos;
            while !matches!(
                self.tokens[end].kind,
                TokenKind::Punct(Punct::Semi | Punct::RBrace) | TokenKind::Eof
            ) {
                end += 1;
            }
            let last = self.tokens[end.saturating_sub(1)].span;
            let span = start.span.to(last);
            let text = &self.src[span.start as usize..span.end as usize];
            self.error(
                Code::RowOutsideSection,
                span,
                format!(
                    "`{text}` is not a setting (`name: value;`), a wiring (`name = value;`) or a section, and a row stands only inside a section"
                ),
            );
            return None;
        } else {
            PartKind::Row(self.parse_row()?)
        };
        Some(Part {
            annotations,
            kind,
            span: start.span.to(self.prev_span()),
        })
    }
}
