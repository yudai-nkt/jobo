//! Test blocks and scenario blocks (Rule 11.21).

use super::Parser;
use super::timeline::TimelineMode;
use crate::ast::*;
use crate::diag::{DiagKind, NameRole, What};
use crate::{Keyword, Punct, TokenKind};

impl Parser<'_> {
    /// `TestBlock ::= "test" LowerName "{" ("assert" Expr ";")* "}"`
    pub(crate) fn parse_test_block(&mut self) -> Option<TestBlock> {
        let start = self.bump().span;
        let name = self.parse_cased_name(false, NameRole::TestBlock)?;
        if !self.expect(Punct::LBrace) {
            return None;
        }
        let items = self.parse_items(|p| p.parse_test_item());
        Some(TestBlock {
            name,
            items,
            span: start.to(self.prev_span()),
        })
    }

    /// `"assert" Expr`, or `…` in the specification's examples.
    fn parse_test_item(&mut self) -> Option<TestItem> {
        let t = self.peek();
        match t.kind {
            TokenKind::Ellipsis if self.ellipsis => {
                self.bump();
                Some(TestItem::Elided)
            }
            TokenKind::LowerName if self.at_word("assert") => {
                self.bump();
                Some(TestItem::Assert(self.parse_expr()))
            }
            _ => {
                // A line of a scenario from before timelines were KDL.
                let old_line = self.at_scenario_part()
                    || matches!(t.kind, TokenKind::Int(_) | TokenKind::Duration(_));
                let what = if old_line {
                    What::AssertionOrScenario
                } else {
                    What::Assertion
                };
                self.expected(what, t);
                None
            }
        }
    }

    /// `ScenarioBlock ::= "scenario" LowerName "{" (ScenarioPart ";")* Timeline "}"`
    pub(crate) fn parse_scenario_block(&mut self) -> Option<ScenarioBlock> {
        let start = self.bump().span;
        let name = self.parse_cased_name(false, NameRole::Scenario)?;
        if !self.expect(Punct::LBrace) {
            return None;
        }
        let mut parts = Vec::new();
        while self.at_scenario_part() {
            let at = self.pos;
            let before = self.diag_count();
            if let Some(part) = self.parse_scenario_part() {
                parts.push(part);
            }
            if self.eat(Punct::Semi) {
                continue;
            }
            // An elided part `…` may stand without its `;`.
            if self.ellipsis && self.tokens[self.pos - 1].kind == TokenKind::Ellipsis {
                continue;
            }
            if self.diag_count() == before {
                let at = self.prev_span().end_point();
                let found = self.peek();
                let found = self.found(found);
                self.error(
                    at,
                    DiagKind::MissingSemicolon {
                        found,
                        after_item: true,
                    },
                );
            }
            if self.pos == at {
                self.bump();
            }
            self.recover();
        }
        let timeline = self.parse_timeline(TimelineMode::Scenario, true);
        if !self.eat(Punct::RBrace) {
            let span = self.peek().span;
            self.error(span, DiagKind::UnclosedBrace);
        }
        Some(ScenarioBlock {
            name,
            parts,
            timeline,
            span: start.to(self.prev_span()),
        })
    }

    /// Whether a scenario part starts here: `keyset`, `keymap`,
    /// `deferral_capacity`, or `…` in the specification's examples. A
    /// timeline cannot start with any of them.
    pub(crate) fn at_scenario_part(&self) -> bool {
        match self.kind() {
            TokenKind::Keyword(Keyword::Keyset | Keyword::Keymap) => true,
            TokenKind::LowerName => self.at_word("deferral_capacity"),
            TokenKind::Ellipsis => self.ellipsis,
            _ => false,
        }
    }

    /// `ScenarioPart`, without its `;`.
    fn parse_scenario_part(&mut self) -> Option<ScenarioPart> {
        let part = match self.kind() {
            TokenKind::Ellipsis => {
                self.bump();
                ScenarioPart::Elided
            }
            TokenKind::Keyword(Keyword::Keyset) => {
                self.bump();
                ScenarioPart::Keyset(self.parse_type())
            }
            TokenKind::Keyword(Keyword::Keymap) => {
                self.bump();
                if self.at(Punct::LBrace) {
                    ScenarioPart::KeymapBody(self.parse_match_body())
                } else {
                    let place = self.parse_value_path(NameRole::Keymap)?;
                    self.check_place(&place);
                    ScenarioPart::KeymapName(place)
                }
            }
            _ => {
                // `deferral_capacity`
                self.bump();
                match self.kind() {
                    TokenKind::Int(n) => {
                        self.bump();
                        ScenarioPart::DeferralCapacity(n)
                    }
                    _ => {
                        let t = self.peek();
                        self.expected(What::IntLiteral, t);
                        return None;
                    }
                }
            }
        };
        Some(part)
    }

    /// A name, or a qualified one (`ui.K2`, `Layer.Nav`), as an expression.
    pub(crate) fn parse_value_path(&mut self, role: NameRole) -> Option<Expr> {
        let t = self.peek();
        if !matches!(t.kind, TokenKind::UpperName | TokenKind::LowerName) {
            self.expected(What::Name(role), t);
            return None;
        }
        self.bump();
        let mut e = Expr {
            kind: ExprKind::Name(self.name_of(t)),
            span: t.span,
        };
        let mut levels = 0;
        while self.at(Punct::Dot)
            && matches!(
                self.peek_at(1).kind,
                TokenKind::UpperName | TokenKind::LowerName
            )
        {
            if !self.enter() {
                break;
            }
            levels += 1;
            e = self.parse_field(e);
        }
        for _ in 0..levels {
            self.leave();
        }
        Some(e)
    }

    /// The names of a module's test blocks and scenario blocks are unique
    /// among them (Rule 11.21).
    pub(crate) fn check_test_names(&mut self, module: &Module) {
        let mut seen: Vec<&str> = Vec::new();
        for item in &module.items {
            let name = match item {
                TopItem::Test(t) => &t.name,
                TopItem::Scenario(s) => &s.name,
                _ => continue,
            };
            if seen.contains(&name.text.as_str()) {
                self.error(name.span, DiagKind::DuplicateTest);
            } else {
                seen.push(&name.text);
            }
        }
    }
}
