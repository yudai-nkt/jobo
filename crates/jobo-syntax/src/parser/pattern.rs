//! Patterns, `match`, waits and grids (Rules 11.16, 11.17).

use super::Parser;
use crate::ast::*;
use crate::{Code, Keyword, Punct, Span, TokenKind};

impl Parser<'_> {
    // ---- Patterns (Rule 11.16) ----

    /// `Pattern ::= OnePattern ("|" OnePattern)*`
    pub(crate) fn parse_pattern(&mut self) -> Pattern {
        let start = self.peek().span;
        if !self.enter() {
            return Pattern {
                kind: PatternKind::Error,
                span: start,
            };
        }
        let first = self.parse_one_pattern();
        let p = if self.at(Punct::Bar) {
            let mut alts = vec![first];
            while self.eat(Punct::Bar) {
                alts.push(self.parse_one_pattern());
            }
            Pattern {
                kind: PatternKind::Or(alts),
                span: start.to(self.prev_span()),
            }
        } else {
            first
        };
        self.leave();
        p
    }

    fn parse_one_pattern(&mut self) -> Pattern {
        let t = self.peek();
        let simple = |p: &mut Self, kind| {
            p.bump();
            Pattern { kind, span: t.span }
        };
        match t.kind {
            TokenKind::Underscore => simple(self, PatternKind::Wildcard),
            TokenKind::Ellipsis if self.ellipsis => simple(self, PatternKind::Elided),
            TokenKind::Int(v) => simple(self, PatternKind::Int(v as i64)),
            TokenKind::Duration(v) => simple(self, PatternKind::Duration(v)),
            TokenKind::Keyword(Keyword::True) => simple(self, PatternKind::Bool(true)),
            TokenKind::Keyword(Keyword::False) => simple(self, PatternKind::Bool(false)),
            TokenKind::Punct(Punct::Minus) => {
                self.bump();
                match self.kind() {
                    TokenKind::Int(v) => {
                        self.bump();
                        Pattern {
                            kind: PatternKind::Int(-(v as i64)),
                            span: t.span.to(self.prev_span()),
                        }
                    }
                    _ => self.bad_pattern(),
                }
            }
            TokenKind::Punct(Punct::LParen) => {
                self.bump();
                if self.eat(Punct::RParen) {
                    return Pattern {
                        kind: PatternKind::Unit,
                        span: t.span.to(self.prev_span()),
                    };
                }
                let mut inner = self.parse_pattern();
                self.expect(Punct::RParen);
                inner.span = t.span.to(self.prev_span());
                inner
            }
            TokenKind::LowerName if self.peek_at(1).kind != TokenKind::Punct(Punct::Dot) => {
                let name = self.name_of(t);
                simple(self, PatternKind::Bind(name))
            }
            TokenKind::UpperName | TokenKind::LowerName => self.parse_path_pattern(),
            TokenKind::Keyword(k) => {
                self.bump();
                self.error(
                    Code::ReservedWord,
                    t.span,
                    format!(
                        "`{}` is a reserved word; it cannot be a pattern",
                        k.as_str()
                    ),
                );
                Pattern {
                    kind: PatternKind::Error,
                    span: t.span,
                }
            }
            _ => self.bad_pattern(),
        }
    }

    fn bad_pattern(&mut self) -> Pattern {
        let t = self.peek();
        let message = format!("expected a pattern, found {}", self.describe(t));
        self.error(Code::UnexpectedToken, t.span, message);
        Pattern {
            kind: PatternKind::Error,
            span: t.span,
        }
    }

    /// `ValuePath ::= (LowerName ".")* UpperName ("." Name)*`, then
    /// arguments or field patterns.
    fn parse_path_pattern(&mut self) -> Pattern {
        let start = self.peek().span;
        let mut path = Vec::new();
        let mut seen_upper = false;
        loop {
            let t = self.peek();
            match t.kind {
                TokenKind::UpperName | TokenKind::LowerName => {
                    self.bump();
                    let n = self.name_of(t);
                    seen_upper |= n.is_upper();
                    path.push(n);
                }
                _ => {
                    let message = format!("expected a name, found {}", self.describe(t));
                    self.error(Code::UnexpectedToken, t.span, message);
                    break;
                }
            }
            if !(self.at(Punct::Dot)
                && matches!(
                    self.peek_at(1).kind,
                    TokenKind::UpperName | TokenKind::LowerName
                ))
            {
                break;
            }
            self.bump();
        }
        if !seen_upper {
            let span = start.to(self.prev_span());
            self.error(
                Code::WrongCase,
                span,
                "a value path in a pattern names an upper-case value",
            );
        }
        let kind = if self.eat(Punct::LParen) {
            let args = self.parse_list1(Punct::RParen, "a pattern", |p| Some(p.parse_pattern()));
            PatternKind::Path {
                path,
                args: Some(args),
            }
        } else if self.at(Punct::LBrace) {
            self.bump();
            let fields = self.parse_list(Punct::RBrace, |p| {
                let label = p.parse_label()?;
                let pat = p.eat(Punct::Colon).then(|| p.parse_pattern());
                Some((label, pat))
            });
            PatternKind::Record { path, fields }
        } else {
            PatternKind::Path { path, args: None }
        };
        Pattern {
            kind,
            span: start.to(self.prev_span()),
        }
    }

    // ---- match (Rule 11.17) ----

    /// `MatchExpr ::= "match" HeadExpr MatchBody`, or a `WaitExpr`.
    pub(crate) fn parse_match(&mut self) -> Expr {
        let start = self.bump().span;
        if self.at_kw(Keyword::Await) {
            return self.parse_wait(start);
        }
        if !self.enter() {
            return self.error_expr();
        }
        let head = self.parse_head();
        let body = self.parse_match_body();
        self.leave();
        let span = start.to(body.span);
        Expr {
            kind: ExprKind::Match {
                head: Box::new(head),
                body,
            },
            span,
        }
    }

    /// `MatchBody ::= "{" (Annotation* (Branch | Grid) ";")* "}"`
    pub(crate) fn parse_match_body(&mut self) -> MatchBody {
        let open = self.peek().span;
        if !self.expect(Punct::LBrace) {
            return MatchBody {
                items: vec![],
                span: open,
            };
        }
        let items = self.nested(|p| p.parse_items(|p| p.parse_match_item()));
        MatchBody {
            items,
            span: open.to(self.prev_span()),
        }
    }

    pub(crate) fn parse_match_item(&mut self) -> Option<MatchItem> {
        let annotations = self.parse_annotations();
        self.reject_promote(&annotations);
        let t = self.peek();
        let kind = if t.kind == TokenKind::Ellipsis && self.ellipsis {
            self.bump();
            MatchItemKind::Elided(t.span)
        } else if self.at_kw(Keyword::Grid) {
            MatchItemKind::Grid(self.parse_grid()?)
        } else {
            let pattern = self.parse_pattern();
            let guard = self.eat_kw(Keyword::If).then(|| self.parse_expr());
            self.expect(Punct::FatArrow);
            let body = self.parse_body();
            MatchItemKind::Branch(Box::new(Branch {
                pattern,
                guard,
                body,
            }))
        };
        Some(MatchItem { annotations, kind })
    }

    /// `Body ::= Stmt /* not a LetStmt */`
    fn parse_body(&mut self) -> Stmt {
        let t = self.peek();
        let stmt = self.parse_stmt();
        if matches!(stmt, Stmt::Let { .. }) {
            self.error(
                Code::LetInBranch,
                t.span,
                "a branch cannot declare a variable; write the branch as a block",
            );
        }
        stmt
    }

    // ---- Waits (Rule 11.17) ----

    /// `WaitExpr ::= "match" "await" "deferring"? "{" (Annotation* WaitBranch ";")* "}"`
    fn parse_wait(&mut self, start: Span) -> Expr {
        self.bump();
        let deferring = self.eat_kw(Keyword::Deferring);
        if !self.expect(Punct::LBrace) {
            return self.error_expr();
        }
        if !self.enter() {
            return self.error_expr();
        }
        let branches = self.nested(|p| {
            p.parse_items(|p| {
                let annotations = p.parse_annotations();
                p.reject_promote(&annotations);
                let mut outcomes = vec![p.parse_outcome()?];
                while p.eat(Punct::Bar) {
                    outcomes.push(p.parse_outcome()?);
                }
                if matches!(outcomes[..], [Outcome::Elided])
                    && !p.at_kw(Keyword::If)
                    && !p.at(Punct::FatArrow)
                {
                    return Some(WaitBranch {
                        annotations,
                        outcomes,
                        guard: None,
                        body: Stmt::Elided(p.prev_span()),
                    });
                }
                let guard = p.eat_kw(Keyword::If).then(|| p.parse_expr());
                p.expect(Punct::FatArrow);
                let body = p.parse_body();
                Some(WaitBranch {
                    annotations,
                    outcomes,
                    guard,
                    body,
                })
            })
        });
        self.leave();
        Expr {
            kind: ExprKind::Wait {
                deferring,
                branches,
            },
            span: start.to(self.prev_span()),
        }
    }

    /// `Outcome`
    fn parse_outcome(&mut self) -> Option<Outcome> {
        let t = self.peek();
        if t.kind == TokenKind::Ellipsis && self.ellipsis {
            self.bump();
            return Some(Outcome::Elided);
        }
        let word = if t.kind == TokenKind::LowerName {
            self.text(t)
        } else {
            ""
        };
        let outcome = match word {
            "press" | "release" => {
                self.bump();
                self.expect(Punct::LParen);
                let subject = self.parse_subject();
                self.close_outcome("one subject");
                if word == "press" {
                    Outcome::Press(subject)
                } else {
                    Outcome::Release(subject)
                }
            }
            "after" => {
                self.bump();
                self.expect(Punct::LParen);
                let d = self.nested(|p| p.parse_expr());
                self.close_outcome("one duration");
                Outcome::After(d)
            }
            "began" | "ended" => {
                self.bump();
                self.expect(Punct::LParen);
                let p = self.parse_pattern();
                self.close_outcome("one pattern");
                if word == "began" {
                    Outcome::Began(p)
                } else {
                    Outcome::Ended(p)
                }
            }
            "led" => {
                self.bump();
                self.expect(Punct::LParen);
                let p = self.parse_pattern();
                self.expect(Punct::Comma);
                let state = if self.eat_word("on") {
                    LedState::On
                } else if self.eat_word("off") {
                    LedState::Off
                } else if self.kind() == TokenKind::Underscore {
                    self.bump();
                    LedState::Any
                } else {
                    let t = self.peek();
                    let message =
                        format!("expected `on`, `off` or `_`, found {}", self.describe(t));
                    self.error(Code::UnexpectedToken, t.span, message);
                    LedState::Any
                };
                self.expect(Punct::RParen);
                Outcome::Led(p, state)
            }
            "full" => {
                self.bump();
                Outcome::Full
            }
            "suspend" => {
                self.bump();
                Outcome::Suspend
            }
            "resume" => {
                self.bump();
                Outcome::Resume
            }
            _ => {
                let message = format!(
                    "expected an outcome (`press`, `release`, `after`, `full`, `began`, `ended`, `led`, `suspend`, `resume`), found {}",
                    self.describe(t)
                );
                self.error(Code::UnexpectedToken, t.span, message);
                return None;
            }
        };
        Some(outcome)
    }

    /// The `)` of an outcome; a `,` instead means a second argument.
    fn close_outcome(&mut self, what: &str) {
        if self.at(Punct::Comma) {
            let t = self.peek();
            self.error(
                Code::OutcomeSubject,
                t.span,
                format!("this outcome takes {what}"),
            );
            while !self.at(Punct::RParen) && !self.at_eof() && !self.at(Punct::Semi) {
                self.bump();
            }
        }
        self.expect(Punct::RParen);
    }

    /// `Subject ::= "self" | ("other" | "deferred") Pattern? | Pattern`.
    /// Directly after `press(` or `release(`, `other` and `deferred` are
    /// always the keywords.
    fn parse_subject(&mut self) -> Subject {
        if self.eat_kw(Keyword::SelfValue) {
            return Subject::SelfValue;
        }
        for word in ["other", "deferred"] {
            if self.eat_word(word) {
                let p = (!self.at(Punct::RParen) && !self.at(Punct::Comma))
                    .then(|| self.parse_pattern());
                return if word == "other" {
                    Subject::Other(p)
                } else {
                    Subject::Deferred(p)
                };
            }
        }
        Subject::Pattern(self.parse_pattern())
    }

    // ---- Grids (Rule 11.17) ----

    /// `Grid ::= "grid" Name? "{" Row+ "}"`
    pub(crate) fn parse_grid(&mut self) -> Option<Grid> {
        let start = self.bump().span;
        let name = match self.kind() {
            TokenKind::UpperName | TokenKind::LowerName => {
                let t = self.bump();
                Some(self.name_of(t))
            }
            _ => None,
        };
        if !self.expect(Punct::LBrace) {
            return None;
        }
        let empty = self.at(Punct::RBrace);
        let rows = self.nested(|p| p.parse_items(|p| p.parse_row()));
        let span = start.to(self.prev_span());
        if empty {
            self.error(Code::UnexpectedToken, span, "a grid has at least one row");
        }
        Some(Grid { name, rows, span })
    }

    /// `Row ::= Cell+` (the `;` is the item's). Cells are separated by
    /// trivia at the top level of the row.
    pub(crate) fn parse_row(&mut self) -> Option<Vec<Cell>> {
        let row_start = self.peek().span;
        let mut cells = Vec::new();
        loop {
            if self.at(Punct::Semi) || self.at(Punct::RBrace) || self.at_eof() {
                break;
            }
            if !cells.is_empty() && !self.peek().trivia_before {
                let t = self.peek();
                self.grid_cell_error(row_start, t.span);
                return None;
            }
            cells.push(self.parse_cell(row_start)?);
        }
        Some(cells)
    }

    /// `Cell ::= "_" | CellExpr`
    fn parse_cell(&mut self, row_start: Span) -> Option<Cell> {
        let t = self.peek();
        match t.kind {
            TokenKind::Underscore => {
                self.bump();
                return Some(Cell::Gap(t.span));
            }
            TokenKind::Int(_)
            | TokenKind::Duration(_)
            | TokenKind::UpperName
            | TokenKind::LowerName
            | TokenKind::Keyword(Keyword::True | Keyword::False | Keyword::SelfValue)
            | TokenKind::Punct(Punct::LParen | Punct::HashBrace) => {}
            TokenKind::Ellipsis if self.ellipsis => {}
            _ => {
                self.grid_cell_error(row_start, t.span);
                return None;
            }
        }
        let mut e = self.parse_primary();
        // `CellExpr ::= CellPrimary (Args | "." (Name | Label))*`, with no
        // trivia before the `(` or `.`, nor between the `.` and its name:
        // trivia anywhere at the top level of a row separates cells.
        let mut levels = 0;
        let mut ok = true;
        loop {
            let next = self.peek();
            if next.trivia_before {
                break;
            }
            let call = next.kind == TokenKind::Punct(Punct::LParen);
            let field = next.kind == TokenKind::Punct(Punct::Dot);
            if !call && !field {
                break;
            }
            if field && self.peek_at(1).trivia_before {
                let at = self.peek_at(1).span;
                self.grid_cell_error(row_start, at);
                ok = false;
                break;
            }
            if !self.enter() {
                break;
            }
            levels += 1;
            e = if call {
                self.parse_call(e)
            } else {
                self.parse_field(e)
            };
        }
        for _ in 0..levels {
            self.leave();
        }
        ok.then_some(Cell::Expr(e))
    }

    fn grid_cell_error(&mut self, row_start: Span, at: Span) {
        let mut end = self.pos;
        while !matches!(
            self.tokens[end].kind,
            TokenKind::Punct(Punct::Semi | Punct::RBrace) | TokenKind::Eof
        ) {
            end += 1;
        }
        let last = self.tokens[end.saturating_sub(1)].span.end as usize;
        let text = self.src[at.start as usize..last.max(at.start as usize)].trim();
        let row = self.src[row_start.start as usize..last.max(row_start.start as usize)].trim();
        self.error(
            Code::GridCell,
            at,
            format!(
                "`{text}` is not a grid cell: a cell is a gap, a name, a literal, a set or a parenthesized expression, with calls and fields; an expression with an operator is parenthesized (row: `{row}`)"
            ),
        );
    }
}
