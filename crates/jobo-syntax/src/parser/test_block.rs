//! Test blocks (Rule 11.21).

use super::Parser;
use crate::ast::*;
use crate::{Code, Keyword, Punct, TokenKind};

impl Parser<'_> {
    /// `TestBlock ::= "test" LowerName "{" (TestItem ";")* "}"`
    pub(crate) fn parse_test_block(&mut self) -> Option<TestBlock> {
        let start = self.bump().span;
        let name = self.parse_cased_name(false, "a test block")?;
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
                    let place = self.parse_value_path("a keymap")?;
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
                        let message =
                            format!("expected an integer literal, found {}", self.describe(t));
                        self.error(Code::UnexpectedToken, t.span, message);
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
                let message = format!(
                    "expected a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`), found {}",
                    self.describe(t)
                );
                self.error(Code::UnexpectedToken, t.span, message);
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
                let key = self.parse_value_path("a key")?;
                if word == "press" {
                    TestInput::Press(key)
                } else {
                    TestInput::Release(key)
                }
            }
            "step" => {
                self.bump();
                self.expect(Punct::LParen);
                let encoder = self.parse_value_path("an encoder")?;
                self.expect(Punct::Comma);
                let cw = self.parse_choice("cw", "ccw")?;
                self.expect(Punct::RParen);
                TestInput::Step { encoder, cw }
            }
            "led" => {
                self.bump();
                self.expect(Punct::LParen);
                let led = self.parse_value_path("a host LED")?;
                self.expect(Punct::Comma);
                let on = self.parse_choice("on", "off")?;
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
                let message = format!(
                    "expected an input (`press`, `release`, `step`, `led`, `suspend`, `resume`) or `expect`, found {}",
                    self.describe(t)
                );
                self.error(Code::UnexpectedToken, t.span, message);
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
                let indicator = self.parse_value_path("an indicator")?;
                self.expect(Punct::Comma);
                let on = self.parse_choice("on", "off")?;
                self.expect(Punct::RParen);
                Expected::Ind { indicator, on }
            }
            "bootloader" => {
                self.bump();
                let half = if self.eat(Punct::LParen) {
                    let h = self.parse_value_path("a half")?;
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
                let message = format!(
                    "expected an output (`kb{{…}}`, `cc{{…}}`, `ind(…)`, `bootloader`, `reset`), found {}",
                    self.describe(t)
                );
                self.error(Code::UnexpectedToken, t.span, message);
                return None;
            }
        };
        Some(expected)
    }

    /// One of two contextual keywords; true for the first.
    fn parse_choice(&mut self, yes: &str, no: &str) -> Option<bool> {
        if self.eat_word(yes) {
            Some(true)
        } else if self.eat_word(no) {
            Some(false)
        } else {
            let t = self.peek();
            let message = format!("expected `{yes}` or `{no}`, found {}", self.describe(t));
            self.error(Code::UnexpectedToken, t.span, message);
            None
        }
    }

    /// A name, or a qualified one (`ui.K2`, `Layer.Nav`), as an expression.
    pub(crate) fn parse_value_path(&mut self, what: &str) -> Option<Expr> {
        let t = self.peek();
        if !matches!(t.kind, TokenKind::UpperName | TokenKind::LowerName) {
            let message = format!("expected {what}, found {}", self.describe(t));
            self.error(Code::UnexpectedToken, t.span, message);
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
                    self.error(
                        Code::DuplicateTest,
                        t.name.span,
                        format!(
                            "a test block named `{}` is already in this module",
                            t.name.text
                        ),
                    );
                } else {
                    seen.push(&t.name.text);
                }
            }
        }
    }
}
