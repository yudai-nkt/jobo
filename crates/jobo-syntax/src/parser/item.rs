//! Modules, imports, annotations, declarations, types and parameters
//! (Rules 11.8–11.12).

use super::Parser;
use crate::ast::*;
use crate::{Code, Keyword, Punct, TokenKind};

impl Parser<'_> {
    // ---- Modules and imports (Rule 11.8) ----

    /// `Module ::= Import* TopItem*`
    pub(crate) fn parse_module(&mut self) -> Module {
        let mut module = Module::default();
        while self.at_kw(Keyword::Import) {
            if let Some(i) = self.parse_import() {
                module.imports.push(i);
            }
        }
        while !self.at_eof() {
            let t = self.peek();
            if t.kind == TokenKind::Punct(Punct::Semi) {
                self.bump();
                self.error(
                    Code::ExtraSemicolon,
                    t.span,
                    "unexpected `;`: no item ends here",
                );
                continue;
            }
            if t.kind == TokenKind::Keyword(Keyword::Import) {
                self.error(
                    Code::ImportAfterDeclaration,
                    t.span,
                    "imports come before every declaration of the module",
                );
                if let Some(i) = self.parse_import() {
                    module.imports.push(i);
                }
                continue;
            }
            if t.kind == TokenKind::Ellipsis && self.ellipsis {
                self.bump();
                self.eat(Punct::Semi);
                module.items.push(TopItem::Elided(t.span));
                continue;
            }
            let start = self.pos;
            let before = self.diag_count();
            let item = self.parse_top_item();
            // Recover only from an item that did not reach its end: one
            // that ended with its `;` or `}` despite an error (a name of
            // the wrong case) leaves nothing to skip.
            let ended = item.is_some()
                && matches!(
                    self.tokens[self.pos.saturating_sub(1)].kind,
                    TokenKind::Punct(Punct::Semi | Punct::RBrace)
                );
            if let Some(item) = item {
                module.items.push(item);
            }
            if self.diag_count() > before && !ended {
                self.recover_top(start);
            }
        }
        self.check_test_names(&module);
        module
    }

    /// After an error in a top-level item, skips to where the next one can
    /// start: past a `;` or a closing `}` at the item's level, or to a word
    /// that begins a declaration.
    fn recover_top(&mut self, start: usize) {
        if self.pos == start {
            self.bump();
        }
        let mut depth = 0i32;
        loop {
            match self.kind() {
                TokenKind::Eof => return,
                TokenKind::Punct(
                    Punct::LBrace | Punct::HashBrace | Punct::LParen | Punct::LBracket,
                ) => depth += 1,
                TokenKind::Punct(Punct::RParen | Punct::RBracket) => depth = (depth - 1).max(0),
                TokenKind::Punct(Punct::RBrace) => {
                    depth -= 1;
                    self.bump();
                    if depth <= 0 {
                        // The item's own braces closed: a `;` may follow.
                        if depth == 0 {
                            self.eat(Punct::Semi);
                        }
                        return;
                    }
                    continue;
                }
                TokenKind::Punct(Punct::Semi) if depth <= 0 => {
                    self.bump();
                    return;
                }
                TokenKind::Keyword(k) if depth <= 0 && starts_declaration(k) => return,
                TokenKind::LowerName
                    if depth <= 0
                        && (self.at_word("base") || self.at_word("layer"))
                        && self.peek_at(1).kind == TokenKind::LowerName =>
                {
                    return;
                }
                TokenKind::Punct(Punct::At) if depth <= 0 => return,
                _ => {}
            }
            self.bump();
        }
    }

    /// `Import ::= "import" ModulePath ("." "{" ImportName,* "}")? ";"`
    fn parse_import(&mut self) -> Option<Import> {
        let start = self.bump().span;
        let mut path = vec![self.parse_cased_name(false, "a module")?];
        let mut names = None;
        while self.eat(Punct::Dot) {
            if self.eat(Punct::LBrace) {
                names = Some(self.parse_list1(Punct::RBrace, "a name", |p| p.parse_name("a name")));
                break;
            }
            path.push(self.parse_cased_name(false, "a module")?);
        }
        let span = start.to(self.prev_span());
        self.expect_semi();
        Some(Import { path, names, span })
    }

    /// The `;` that ends a declaration ending with an expression (Rule 11.7).
    pub(crate) fn expect_semi(&mut self) {
        if !self.eat(Punct::Semi) {
            let at = self.prev_span().end_point();
            let found = self.peek();
            let message = format!("expected `;`, found {}", self.describe(found));
            self.error(Code::MissingSemicolon, at, message);
        }
    }

    // ---- Declarations (Rule 11.9) ----

    /// `TopItem ::= Annotation* "export"? Declaration | TestBlock`
    fn parse_top_item(&mut self) -> Option<TopItem> {
        let doc = self.doc_before();
        let start = self.peek().span;
        if self.at_kw(Keyword::Test) {
            return self.parse_test_block().map(TopItem::Test);
        }
        let annotations = self.parse_annotations();
        let export = self.eat_kw(Keyword::Export);
        let kind = self.parse_decl_kind()?;
        if !matches!(kind, DeclKind::Main { .. }) {
            self.reject_promote(&annotations);
        }
        Some(TopItem::Decl(Box::new(Decl {
            annotations,
            export,
            doc,
            kind,
            span: start.to(self.prev_span()),
        })))
    }

    fn parse_decl_kind(&mut self) -> Option<DeclKind> {
        let t = self.peek();
        let kind = match t.kind {
            TokenKind::Keyword(Keyword::Type) => self.parse_type_decl()?,
            TokenKind::Keyword(Keyword::Const) => {
                self.bump();
                let name = self.parse_cased_name(true, "a constant")?;
                let ty = self.eat(Punct::Colon).then(|| self.parse_type());
                self.expect(Punct::Eq);
                let value = self.parse_expr();
                self.expect_semi();
                DeclKind::Const { name, ty, value }
            }
            TokenKind::Keyword(Keyword::State) => {
                self.bump();
                let name = self.parse_cased_name(false, "a shared state variable")?;
                self.expect(Punct::Colon);
                let ty = self.parse_type();
                self.expect(Punct::Eq);
                let value = self.parse_expr();
                self.expect_semi();
                DeclKind::State { name, ty, value }
            }
            TokenKind::Keyword(Keyword::Main) => {
                self.bump();
                self.expect(Punct::Eq);
                let value = self.parse_expr();
                self.expect_semi();
                DeclKind::Main { value }
            }
            TokenKind::Keyword(Keyword::Fn) => {
                self.bump();
                let name = self.parse_cased_name(false, "a function")?;
                self.expect(Punct::LParen);
                let params = self.parse_params();
                let ret = self.eat(Punct::Arrow).then(|| self.parse_type());
                let effects = self.parse_effects();
                let body = self.parse_block();
                DeclKind::Fn {
                    name,
                    params,
                    ret,
                    effects,
                    body,
                }
            }
            TokenKind::Keyword(Keyword::Behavior) => {
                self.bump();
                let name = self.parse_cased_name(false, "a behavior")?;
                self.expect(Punct::LParen);
                let params = self.parse_params();
                let effects = self.parse_effects();
                let body = self.parse_block();
                DeclKind::Behavior {
                    name,
                    params,
                    effects,
                    body,
                }
            }
            TokenKind::Keyword(Keyword::Keymap) => self.parse_keymap_decl()?,
            TokenKind::Keyword(
                Keyword::Hardware | Keyword::Keyset | Keyword::Board | Keyword::Connector,
            ) => self.parse_hardware_like()?,
            TokenKind::Keyword(Keyword::Resident) => self.parse_resident_decl()?,
            TokenKind::Keyword(Keyword::Bind) => self.parse_bind_decl(),
            TokenKind::Keyword(Keyword::Mapping) => self.parse_mapping_decl()?,
            TokenKind::LowerName
                if (self.at_word("base") || self.at_word("layer"))
                    && self.peek_at(1).kind == TokenKind::LowerName =>
            {
                self.parse_block_decl()?
            }
            _ => {
                let message = format!("expected a declaration, found {}", self.describe(t));
                self.error(Code::UnexpectedToken, t.span, message);
                return None;
            }
        };
        Some(kind)
    }

    /// `TypeDecl ::= "type" UpperName "=" (Variants | RecordType) ";"`
    fn parse_type_decl(&mut self) -> Option<DeclKind> {
        self.bump();
        let name = self.parse_cased_name(true, "a type")?;
        self.expect(Punct::Eq);
        let body = if self.eat(Punct::LBrace) {
            TypeBody::Record(self.parse_list(Punct::RBrace, |p| {
                let doc = p.doc_before();
                let label = p.parse_label()?;
                p.expect(Punct::Colon);
                Some(Field {
                    doc,
                    label,
                    ty: p.parse_type(),
                })
            }))
        } else {
            let mut variants = Vec::new();
            let mut first = true;
            loop {
                let mut doc = self.doc_before();
                let bar = self.eat(Punct::Bar);
                if !bar && !first {
                    break;
                }
                if bar && doc.is_none() {
                    doc = self.doc_before();
                }
                first = false;
                if self.ellipsis && self.kind() == TokenKind::Ellipsis {
                    // `Layer0 | … | Layer39` in the specification's examples.
                    self.bump();
                    continue;
                }
                let Some(vname) = self.parse_cased_name(true, "a variant") else {
                    break;
                };
                let fields = if self.eat(Punct::LParen) {
                    self.parse_list1(Punct::RParen, "a type", |p| Some(p.parse_type()))
                } else {
                    vec![]
                };
                variants.push(Variant {
                    doc,
                    name: vname,
                    fields,
                });
            }
            TypeBody::Variants(variants)
        };
        self.expect_semi();
        Some(DeclKind::Type { name, body })
    }

    /// `Effects ::= "involves" Effect ("," Effect)*`
    fn parse_effects(&mut self) -> Option<Vec<Name>> {
        let kw = self.peek();
        if !self.eat_kw(Keyword::Involves) {
            return None;
        }
        let mut effects = Vec::new();
        loop {
            let t = self.peek();
            match t.kind {
                TokenKind::Keyword(Keyword::Await | Keyword::Claim) | TokenKind::LowerName => {
                    self.bump();
                    effects.push(self.name_of(t));
                }
                _ => break,
            }
            if !self.eat(Punct::Comma) {
                break;
            }
            if !matches!(
                self.kind(),
                TokenKind::Keyword(Keyword::Await | Keyword::Claim) | TokenKind::LowerName
            ) {
                let t = self.peek();
                let message = format!("expected an effect after `,`, found {}", self.describe(t));
                self.error(Code::UnexpectedToken, t.span, message);
                break;
            }
        }
        if effects.is_empty() {
            self.error(
                Code::EmptyEffects,
                kw.span,
                "`involves` needs at least one effect; a declaration without it is pure",
            );
        }
        Some(effects)
    }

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
            args = self.parse_list1(Punct::RParen, "a warning", |p| {
                p.parse_cased_name(false, "a warning")
            });
        }
        if !name.text.is_empty() && name.text != "expect" && name.text != "promote" {
            let message = format!(
                "unknown annotation `@{}`: the annotations are `@expect` and `@promote`",
                name.text
            );
            self.error(Code::UnknownAnnotation, name.span, message);
        }
        Annotation {
            name,
            args,
            span: at.span.to(self.prev_span()),
        }
    }

    /// `@promote` is allowed only on `main` (Rule 11.9).
    pub(crate) fn reject_promote(&mut self, annotations: &[Annotation]) {
        for a in annotations.iter().filter(|a| a.name.text == "promote") {
            self.error(
                Code::PromoteNotOnMain,
                a.span,
                "`@promote` is allowed only on `main`: promotions are build settings of the program",
            );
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
                        self.parse_list1(Punct::Gt, "a type", |p| Some(p.parse_type()))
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

    /// A `TypePath` where a type path, not any type, is written (after
    /// `implements` and `extends`).
    pub(crate) fn parse_type_path_type(&mut self) -> Type {
        let start = self.peek().span;
        match self.parse_type_path() {
            Some(path) => Type::Path {
                path,
                args: vec![],
                span: start.to(self.prev_span()),
            },
            None => Type::Error(start),
        }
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
}

/// A reserved word that begins a top-level item.
fn starts_declaration(k: Keyword) -> bool {
    matches!(
        k,
        Keyword::Type
            | Keyword::Const
            | Keyword::State
            | Keyword::Fn
            | Keyword::Behavior
            | Keyword::Keymap
            | Keyword::Resident
            | Keyword::Bind
            | Keyword::Mapping
            | Keyword::Main
            | Keyword::Hardware
            | Keyword::Keyset
            | Keyword::Board
            | Keyword::Connector
            | Keyword::Test
            | Keyword::Export
            | Keyword::Import
    )
}
