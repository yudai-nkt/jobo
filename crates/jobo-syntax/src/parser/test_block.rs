//! Test blocks (Rule 11.21).

use super::Parser;
use crate::ast::*;
use crate::diag::{Choice, DiagKind, NameRole, What};
use crate::{Keyword, Punct, TokenKind};

impl Parser<'_> {
    /// `TestBlock ::= "test" LowerName "{" (TestItem ";")* "}"`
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

    /// Scenario lines to the end of the input: the items of a test block
    /// without its braces (for `jobo run` and the conformance runner).
    pub(crate) fn parse_scenario(&mut self) -> Vec<TestItem> {
        self.parse_items_in(false, &mut |p| p.parse_test_item())
    }

    /// `TestItem`
    fn parse_test_item(&mut self) -> Option<TestItem> {
        let t = self.peek();
        let item = match t.kind {
            TokenKind::Ellipsis if self.ellipsis => {
                self.bump();
                TestItem::Elided
            }
            TokenKind::Keyword(Keyword::Keyset) => {
                self.bump();
                TestItem::Keyset(self.parse_type())
            }
            TokenKind::Keyword(Keyword::Keymap) => {
                self.bump();
                if self.at(Punct::LBrace) {
                    TestItem::KeymapBody(self.parse_match_body())
                } else {
                    let place = self.parse_value_path(NameRole::Keymap)?;
                    self.check_place(&place);
                    TestItem::KeymapName(place)
                }
            }
            TokenKind::LowerName if self.at_word("assert") => {
                self.bump();
                TestItem::Assert(self.parse_expr())
            }
            TokenKind::LowerName if self.at_word("deferral_capacity") => {
                self.bump();
                match self.kind() {
                    TokenKind::Int(n) => {
                        self.bump();
                        TestItem::DeferralCapacity(n)
                    }
                    _ => {
                        let t = self.peek();
                        self.expected(What::IntLiteral, t);
                        return None;
                    }
                }
            }
            TokenKind::Duration(time) => {
                self.bump();
                let input = if self.at_word("expect") || self.at(Punct::Semi) {
                    None
                } else {
                    Some(self.parse_test_input()?)
                };
                let mut expect = Vec::new();
                if self.eat_word("expect") {
                    loop {
                        expect.push(self.parse_expected()?);
                        if !self.eat(Punct::Comma) || self.at(Punct::Semi) {
                            break;
                        }
                    }
                }
                TestItem::Line {
                    time,
                    input,
                    expect,
                }
            }
            _ => {
                self.expected(What::TestLine, t);
                return None;
            }
        };
        Some(item)
    }

    /// `Input`
    fn parse_test_input(&mut self) -> Option<TestInput> {
        let t = self.peek();
        let word = if t.kind == TokenKind::LowerName {
            self.text(t)
        } else {
            ""
        };
        let input = match word {
            "press" | "release" => {
                self.bump();
                let key = self.parse_value_path(NameRole::Key)?;
                if word == "press" {
                    TestInput::Press(key)
                } else {
                    TestInput::Release(key)
                }
            }
            "step" => {
                self.bump();
                self.expect(Punct::LParen);
                let encoder = self.parse_value_path(NameRole::Encoder)?;
                self.expect(Punct::Comma);
                let cw = self.parse_choice(Choice::CwCcw)?;
                self.expect(Punct::RParen);
                TestInput::Step { encoder, cw }
            }
            "led" => {
                self.bump();
                self.expect(Punct::LParen);
                let led = self.parse_value_path(NameRole::HostLed)?;
                self.expect(Punct::Comma);
                let on = self.parse_choice(Choice::OnOff)?;
                self.expect(Punct::RParen);
                TestInput::Led { led, on }
            }
            "suspend" => {
                self.bump();
                TestInput::Suspend
            }
            "resume" => {
                self.bump();
                TestInput::Resume
            }
            _ => {
                self.expected(What::TestInput, t);
                return None;
            }
        };
        Some(input)
    }

    /// `Expected`
    fn parse_expected(&mut self) -> Option<Expected> {
        let t = self.peek();
        let word = if t.kind == TokenKind::LowerName {
            self.text(t)
        } else {
            ""
        };
        let expected = match word {
            "kb" | "cc" => {
                self.bump();
                self.expect(Punct::LBrace);
                let items = self.nested(|p| p.parse_list(Punct::RBrace, |p| Some(p.parse_expr())));
                if word == "kb" {
                    Expected::Kb(items)
                } else {
                    Expected::Cc(items)
                }
            }
            "ind" => {
                self.bump();
                self.expect(Punct::LParen);
                let indicator = self.parse_value_path(NameRole::Indicator)?;
                self.expect(Punct::Comma);
                let on = self.parse_choice(Choice::OnOff)?;
                self.expect(Punct::RParen);
                Expected::Ind { indicator, on }
            }
            "bootloader" => {
                self.bump();
                let half = if self.eat(Punct::LParen) {
                    let h = self.parse_value_path(NameRole::Half)?;
                    self.expect(Punct::RParen);
                    Some(h)
                } else {
                    None
                };
                Expected::Bootloader(half)
            }
            "reset" => {
                self.bump();
                Expected::Reset
            }
            _ => {
                self.expected(What::TestOutput, t);
                return None;
            }
        };
        Some(expected)
    }

    /// One of two contextual keywords; true for the first.
    fn parse_choice(&mut self, choice: Choice) -> Option<bool> {
        let (yes, no) = choice.words();
        if self.eat_word(yes) {
            Some(true)
        } else if self.eat_word(no) {
            Some(false)
        } else {
            let t = self.peek();
            self.expected(What::Choice(choice), t);
            None
        }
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

    /// Test names are unique in their module (Rule 11.21).
    pub(crate) fn check_test_names(&mut self, module: &Module) {
        let mut seen: Vec<&str> = Vec::new();
        for item in &module.items {
            if let TopItem::Test(t) = item {
                if seen.contains(&t.name.text.as_str()) {
                    self.error(t.name.span, DiagKind::DuplicateTest);
                } else {
                    seen.push(&t.name.text);
                }
            }
        }
    }
}
