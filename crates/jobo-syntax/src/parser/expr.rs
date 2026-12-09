//! Expressions, blocks and statements (Rules 11.13–11.15).

use super::Parser;
use crate::ast::*;
use crate::{Code, Keyword, Punct, Span, TokenKind};

impl Parser<'_> {
    fn expr(&self, kind: ExprKind, span: Span) -> Expr {
        Expr { kind, span }
    }

    pub(crate) fn error_expr(&self) -> Expr {
        Expr {
            kind: ExprKind::Error,
            span: self.peek().span,
        }
    }

    /// `Expr`
    pub(crate) fn parse_expr(&mut self) -> Expr {
        if !self.enter() {
            return self.error_expr();
        }
        let e = self.parse_binary(1);
        self.leave();
        e
    }

    /// `HeadExpr`: an expression without a record literal outside `()`,
    /// `[]` and `{}`, so that the next `{` begins the body (Rule 11.14).
    pub(crate) fn parse_head(&mut self) -> Expr {
        let saved = std::mem::replace(&mut self.no_record, true);
        let e = self.parse_expr();
        self.no_record = saved;
        e
    }

    /// Runs `f` with record literals allowed again, as inside `()`, `[]`
    /// and `{}`.
    pub(crate) fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = std::mem::replace(&mut self.no_record, false);
        let x = f(self);
        self.no_record = saved;
        x
    }

    fn binop(&self) -> Option<(BinOp, u8)> {
        Some(match self.kind() {
            TokenKind::Punct(p) => match p {
                Punct::OrOr => (BinOp::Or, 1),
                Punct::AndAnd => (BinOp::And, 2),
                Punct::EqEq => (BinOp::Eq, 3),
                Punct::NotEq => (BinOp::Ne, 3),
                Punct::Lt => (BinOp::Lt, 3),
                Punct::LtEq => (BinOp::Le, 3),
                Punct::Gt => (BinOp::Gt, 3),
                Punct::GtEq => (BinOp::Ge, 3),
                Punct::Bar => (BinOp::Union, 4),
                Punct::Amp => (BinOp::Inter, 5),
                Punct::Plus => (BinOp::Add, 6),
                Punct::Minus => (BinOp::Sub, 6),
                Punct::Star => (BinOp::Mul, 7),
                Punct::Slash => (BinOp::Div, 7),
                Punct::Percent => (BinOp::Rem, 7),
                _ => return None,
            },
            TokenKind::Keyword(Keyword::In) => (BinOp::In, 3),
            _ => return None,
        })
    }

    /// Precedence climbing over Rule 11.14's table: levels 1 (`||`) to 7
    /// (`*`), all left-associative except level 3, the comparisons, which
    /// do not associate.
    fn parse_binary(&mut self, min: u8) -> Expr {
        let mut lhs = self.parse_prefix();
        let mut prev_cmp = false;
        // Each operand of a chain is one more level of the tree.
        let mut levels = 0;
        while let Some((op, prec)) = self.binop() {
            if prec < min {
                break;
            }
            if !self.enter() {
                break;
            }
            levels += 1;
            let op_tok = self.bump();
            let next = self.peek();
            if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Inter)
                && next.kind == TokenKind::Punct(Punct::Eq)
                && !next.trivia_before
            {
                // `x += e`: read as `x + e`, after reporting it.
                self.bump();
                let o = op.as_str();
                self.error(
                    Code::UnexpectedToken,
                    op_tok.span.to(next.span),
                    format!("there is no compound assignment (Rule 11.13): write `x := x {o} e`"),
                );
            }
            if prec == 3 && prev_cmp {
                self.error(
                    Code::ChainedComparison,
                    op_tok.span,
                    "comparisons do not chain: write `a < b && b < c`",
                );
            }
            let rhs = self.parse_binary(prec + 1);
            let span = lhs.span.to(rhs.span);
            lhs = self.expr(
                ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            );
            prev_cmp = prec == 3;
        }
        for _ in 0..levels {
            self.leave();
        }
        lhs
    }

    /// `PrefixExpr`
    fn parse_prefix(&mut self) -> Expr {
        let op = match self.kind() {
            TokenKind::Punct(Punct::Minus) => PrefixOp::Neg,
            TokenKind::Punct(Punct::Bang) => PrefixOp::Not,
            _ => return self.parse_postfix(),
        };
        let t = self.bump();
        if !self.enter() {
            return self.error_expr();
        }
        let operand = self.parse_prefix();
        self.leave();
        let span = t.span.to(operand.span);
        self.expr(
            ExprKind::Prefix {
                op,
                expr: Box::new(operand),
            },
            span,
        )
    }

    /// `PostfixExpr`, and a record literal after a type path.
    fn parse_postfix(&mut self) -> Expr {
        let mut e = self.parse_primary();
        // Each call or field of a chain is one more level of the tree.
        let mut levels = 0;
        loop {
            let postfix = self.at(Punct::LParen)
                || self.at(Punct::Dot)
                || (self.at(Punct::LBrace) && type_path(&e).is_some());
            if postfix {
                if !self.enter() {
                    break;
                }
                levels += 1;
            }
            if self.at(Punct::LParen) {
                e = self.parse_call(e);
            } else if self.at(Punct::Dot) {
                e = self.parse_field(e);
            } else if self.at(Punct::LBrace) && !self.no_record && type_path(&e).is_some() {
                e = self.parse_record(e);
            } else if self.at(Punct::LBrace)
                && self.no_record
                && type_path(&e).is_some()
                && self.label_at(1)
                && self.peek_at(2).kind == TokenKind::Punct(Punct::Colon)
            {
                e = self.record_in_head(e);
            } else {
                break;
            }
        }
        for _ in 0..levels {
            self.leave();
        }
        e
    }

    /// `match Tap { count: 1 } { … }`: the brace would begin the body, but
    /// `count:` cannot start a branch. Reports the record and reads it, to
    /// recover (Rule 11.14). Kept out of `parse_postfix` so that its frame,
    /// on the stack once per nesting level, stays small.
    #[inline(never)]
    #[cold]
    fn record_in_head(&mut self, path: Expr) -> Expr {
        let start = path.span;
        let e = self.parse_record(path);
        let text = self.src[start.start as usize..e.span.end as usize].to_string();
        self.error(
            Code::RecordInHead,
            e.span,
            format!("a record literal here would be read as the start of the body; write it in parentheses: `({text})`"),
        );
        e
    }

    pub(crate) fn parse_call(&mut self, callee: Expr) -> Expr {
        self.bump();
        let args = self.nested(|p| p.parse_list(Punct::RParen, |p| Some(p.parse_arg())));
        let span = callee.span.to(self.prev_span());
        self.expr(
            ExprKind::Call {
                callee: Box::new(callee),
                args,
            },
            span,
        )
    }

    /// `Arg ::= (Label ":")? Expr`
    fn parse_arg(&mut self) -> Arg {
        let label = if self.label_at(0) && self.peek_at(1).kind == TokenKind::Punct(Punct::Colon) {
            let l = self.parse_label();
            self.bump();
            l
        } else {
            None
        };
        let value = if self.in_hardware {
            self.parse_list_value()
        } else {
            self.parse_expr()
        };
        Arg { label, value }
    }

    /// An argument or setting value in a hardware declaration, where a
    /// list literal may stand as the whole value (Rule 11.14).
    pub(crate) fn parse_list_value(&mut self) -> Expr {
        let saved = (self.list_at.replace(self.pos), self.list_used);
        self.list_used = false;
        let e = self.parse_expr();
        if self.list_used && !matches!(e.kind, ExprKind::List(_)) {
            self.error(
                Code::ListOutsideHardware,
                e.span,
                "a list literal is the whole argument or setting value, not an operand",
            );
        }
        (self.list_at, self.list_used) = saved;
        e
    }

    pub(crate) fn parse_field(&mut self, base: Expr) -> Expr {
        self.bump();
        let t = self.peek();
        let name = match t.kind {
            TokenKind::UpperName | TokenKind::LowerName | TokenKind::Keyword(_) => {
                self.bump();
                self.name_of(t)
            }
            _ => {
                let message = format!("expected a name after `.`, found {}", self.describe(t));
                self.error(Code::UnexpectedToken, t.span, message);
                return base;
            }
        };
        let span = base.span.to(name.span);
        self.expr(
            ExprKind::Field {
                expr: Box::new(base),
                name,
            },
            span,
        )
    }

    /// `RecordLit ::= TypePath "{" (Label ":" Expr),* "}"`
    fn parse_record(&mut self, path_expr: Expr) -> Expr {
        let path = type_path(&path_expr).unwrap_or_default();
        self.bump();
        let fields = self.nested(|p| {
            p.parse_list(Punct::RBrace, |p| {
                let label = p.parse_label()?;
                p.expect(Punct::Colon);
                Some((label, p.parse_expr()))
            })
        });
        let span = path_expr.span.to(self.prev_span());
        self.expr(ExprKind::Record { path, fields }, span)
    }

    /// `Primary`
    pub(crate) fn parse_primary(&mut self) -> Expr {
        let t = self.peek();
        let lit = |p: &mut Self, kind| {
            p.bump();
            p.expr(kind, t.span)
        };
        match t.kind {
            TokenKind::Int(v) => lit(self, ExprKind::Int(v)),
            TokenKind::Duration(v) => lit(self, ExprKind::Duration(v)),
            TokenKind::Keyword(Keyword::True) => lit(self, ExprKind::Bool(true)),
            TokenKind::Keyword(Keyword::False) => lit(self, ExprKind::Bool(false)),
            TokenKind::Keyword(Keyword::SelfValue) => lit(self, ExprKind::SelfValue),
            TokenKind::UpperName | TokenKind::LowerName => {
                let name = self.name_of(t);
                lit(self, ExprKind::Name(name))
            }
            TokenKind::Ellipsis if self.ellipsis => lit(self, ExprKind::Elided),
            TokenKind::Punct(Punct::LParen) => self.parse_paren(),
            TokenKind::Punct(Punct::HashBrace) => {
                self.bump();
                let elems = self.nested(|p| p.parse_list(Punct::RBrace, |p| Some(p.parse_expr())));
                self.expr(ExprKind::Set(elems), t.span.to(self.prev_span()))
            }
            TokenKind::Punct(Punct::LBracket) => {
                self.bump();
                if self.list_at == Some(self.pos - 1) {
                    self.list_used = true;
                } else {
                    self.error(
                        Code::ListOutsideHardware,
                        t.span,
                        "a list literal is allowed only as an argument or a setting value in a hardware, keyset, board or connector declaration",
                    );
                }
                let elems =
                    self.nested(|p| p.parse_list(Punct::RBracket, |p| Some(p.parse_expr())));
                self.expr(ExprKind::List(elems), t.span.to(self.prev_span()))
            }
            TokenKind::Punct(Punct::LBrace) => {
                let b = self.parse_block();
                let span = b.span;
                self.expr(ExprKind::Block(b), span)
            }
            TokenKind::Punct(Punct::At) => {
                let annotation = self.parse_annotation();
                self.reject_promote(std::slice::from_ref(&annotation));
                self.expect(Punct::LParen);
                let inner = self.nested(|p| p.parse_expr());
                self.expect(Punct::RParen);
                let span = t.span.to(self.prev_span());
                self.expr(
                    ExprKind::Annotated {
                        annotation,
                        expr: Box::new(inner),
                    },
                    span,
                )
            }
            TokenKind::Keyword(Keyword::If) => self.parse_if(),
            TokenKind::Keyword(Keyword::Match) => self.parse_match(),
            TokenKind::Keyword(Keyword::Chain) => self.parse_chain(),
            TokenKind::Keyword(Keyword::Loop) => {
                self.bump();
                let body = self.parse_block();
                let span = t.span.to(body.span);
                self.expr(ExprKind::Loop(body), span)
            }
            TokenKind::Keyword(Keyword::While) => {
                self.bump();
                let cond = self.parse_head();
                let body = self.parse_block();
                let span = t.span.to(body.span);
                self.expr(
                    ExprKind::While {
                        cond: Box::new(cond),
                        body,
                    },
                    span,
                )
            }
            TokenKind::Keyword(Keyword::For) => self.parse_for(),
            TokenKind::Keyword(Keyword::Fn) => {
                self.bump();
                self.expect(Punct::LParen);
                let params = self.parse_params();
                let ret = self.eat(Punct::Arrow).then(|| self.parse_type());
                let body = self.parse_block();
                let span = t.span.to(body.span);
                self.expr(ExprKind::AnonFn { params, ret, body }, span)
            }
            _ => {
                let message = format!("expected an expression, found {}", self.describe(t));
                self.error(Code::UnexpectedToken, t.span, message);
                self.error_expr()
            }
        }
    }

    /// `()` or `( Expr )`
    fn parse_paren(&mut self) -> Expr {
        let open = self.bump();
        if self.eat(Punct::RParen) {
            return self.expr(ExprKind::Unit, open.span.to(self.prev_span()));
        }
        let mut e = self.nested(|p| p.parse_expr());
        self.expect(Punct::RParen);
        e.span = open.span.to(self.prev_span());
        e
    }

    /// `IfExpr ::= "if" HeadExpr Block ("else" (IfExpr | Block))?`
    fn parse_if(&mut self) -> Expr {
        let start = self.bump().span;
        if !self.enter() {
            return self.error_expr();
        }
        let cond = self.parse_head();
        let then = self.parse_block();
        let otherwise = if self.eat_kw(Keyword::Else) {
            if self.at_kw(Keyword::If) {
                Some(Box::new(self.parse_if()))
            } else {
                let b = self.parse_block();
                let span = b.span;
                Some(Box::new(self.expr(ExprKind::Block(b), span)))
            }
        } else {
            None
        };
        self.leave();
        let end = otherwise.as_ref().map_or(then.span, |e| e.span);
        self.expr(
            ExprKind::If {
                cond: Box::new(cond),
                then,
                otherwise,
            },
            start.to(end),
        )
    }

    /// `ForExpr ::= "for" LowerName "in" (HeadExpr | HeadExpr ".." HeadExpr) Block`
    fn parse_for(&mut self) -> Expr {
        let start = self.bump().span;
        let var = self
            .parse_cased_name(false, "a loop variable")
            .unwrap_or_else(|| Name {
                text: String::new(),
                span: self.peek().span,
            });
        if !self.eat_kw(Keyword::In) {
            let t = self.peek();
            let message = format!("expected `in`, found {}", self.describe(t));
            self.error(Code::UnexpectedToken, t.span, message);
        }
        let first = self.parse_head();
        let end = self.eat(Punct::DotDot).then(|| Box::new(self.parse_head()));
        let body = self.parse_block();
        let span = start.to(body.span);
        self.expr(
            ExprKind::For {
                var,
                start: Box::new(first),
                end,
                body,
            },
            span,
        )
    }

    // ---- Blocks and statements ----

    /// `Block ::= "{" (Annotation* Stmt ";")* "}"`
    pub(crate) fn parse_block(&mut self) -> Block {
        let open = self.peek();
        if !self.expect(Punct::LBrace) {
            return Block {
                items: vec![],
                span: open.span,
            };
        }
        if !self.enter() {
            return Block {
                items: vec![],
                span: open.span,
            };
        }
        let in_hardware = std::mem::replace(&mut self.in_hardware, false);
        let items = self.nested(|p| {
            p.parse_items(|p| {
                let annotations = p.parse_annotations();
                p.reject_promote(&annotations);
                let stmt = p.parse_stmt();
                Some(Item { annotations, stmt })
            })
        });
        self.in_hardware = in_hardware;
        self.leave();
        Block {
            items,
            span: open.span.to(self.prev_span()),
        }
    }

    /// `Stmt`
    pub(crate) fn parse_stmt(&mut self) -> Stmt {
        let t = self.peek();
        match t.kind {
            TokenKind::Ellipsis if self.ellipsis => {
                self.bump();
                Stmt::Elided(t.span)
            }
            TokenKind::Keyword(k @ (Keyword::Let | Keyword::Var)) => {
                self.bump();
                let name = self
                    .parse_cased_name(false, "a variable")
                    .unwrap_or_else(|| Name {
                        text: String::new(),
                        span: t.span,
                    });
                let ty = self.eat(Punct::Colon).then(|| self.parse_type());
                self.expect(Punct::Eq);
                let value = self.parse_expr();
                Stmt::Let {
                    mutable: k == Keyword::Var,
                    name,
                    ty,
                    value,
                }
            }
            TokenKind::Keyword(Keyword::Scoped) => {
                self.bump();
                let place = self.parse_expr();
                self.check_place(&place);
                let op = match self.kind() {
                    TokenKind::Punct(Punct::ColonEq) => AssignOp::Set,
                    TokenKind::Punct(Punct::BarEq) => AssignOp::Union,
                    _ => {
                        let t = self.peek();
                        let message = format!(
                            "expected `:=` or `|=` after a scoped place, found {}",
                            self.describe(t)
                        );
                        self.error(Code::UnexpectedToken, t.span, message);
                        return Stmt::Expr(place);
                    }
                };
                self.bump();
                let value = self.parse_expr();
                Stmt::Scoped { place, op, value }
            }
            TokenKind::Keyword(Keyword::Tap) => {
                self.bump();
                Stmt::Tap(self.parse_expr())
            }
            TokenKind::Keyword(Keyword::Become) => {
                self.bump();
                Stmt::Become(self.parse_expr())
            }
            TokenKind::Keyword(Keyword::Claim) => {
                self.bump();
                Stmt::Claim(self.parse_expr())
            }
            TokenKind::Keyword(Keyword::End) => {
                self.bump();
                Stmt::End(self.parse_expr())
            }
            TokenKind::Keyword(Keyword::Take) => {
                self.bump();
                Stmt::Take(t.span)
            }
            TokenKind::Keyword(Keyword::Return) => {
                self.bump();
                let value =
                    (!self.at(Punct::Semi) && !self.at(Punct::RBrace)).then(|| self.parse_expr());
                Stmt::Return(value, t.span)
            }
            _ => {
                let e = self.parse_expr();
                match self.kind() {
                    TokenKind::Punct(Punct::ColonEq) => {}
                    TokenKind::Punct(Punct::BarEq) => {
                        let t = self.peek();
                        self.error(
                            Code::UnexpectedToken,
                            t.span,
                            "`|=` is only the scoped add `scoped x |= s` (Rule 8.8); to change a variable, write `x := x | s`",
                        );
                    }
                    _ => return Stmt::Expr(e),
                }
                let op = AssignOp::Set;
                self.bump();
                self.check_place(&e);
                let value = self.parse_expr();
                Stmt::Assign {
                    place: e,
                    op,
                    value,
                }
            }
        }
    }

    /// `Place ::= LowerName ("." Label)*` (Rule 11.13).
    pub(crate) fn check_place(&mut self, e: &Expr) {
        if !is_place(e) {
            self.error(
                Code::NotAPlace,
                e.span,
                "only a variable, or a field of one, can be assigned",
            );
        }
    }
}

fn is_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(n) => !n.is_upper(),
        ExprKind::Field { expr, name } => !name.is_upper() && is_place(expr),
        _ => false,
    }
}

/// The names of `e` if it is a type path, `(Name ".")* UpperName`.
pub(crate) fn type_path(e: &Expr) -> Option<Vec<Name>> {
    fn names(e: &Expr, out: &mut Vec<Name>) -> bool {
        match &e.kind {
            ExprKind::Name(n) => {
                out.push(n.clone());
                true
            }
            ExprKind::Field { expr, name } => {
                names(expr, out) && {
                    out.push(name.clone());
                    true
                }
            }
            _ => false,
        }
    }
    let mut out = Vec::new();
    (names(e, &mut out) && out.last().is_some_and(Name::is_upper)).then_some(out)
}
