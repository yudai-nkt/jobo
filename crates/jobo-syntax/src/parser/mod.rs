//! The recursive-descent parser. Each production of ch. 11 is one
//! function, named after it (`parse_wait_branch` for `WaitBranch`).

mod decl;
mod expr;
pub(crate) mod fragment;
mod item;
mod parts;
mod pattern;
mod test_block;

use crate::ast::Name;
use crate::{Code, Diagnostic, Keyword, LexOptions, Punct, Span, Token, TokenKind, lex};

/// A syntax tree deeper than this is reported instead of built, so that
/// no input can overflow the stack, in the parser or in any recursive walk
/// of the tree. Counted per level of the tree: a nested block, an operand
/// of a chain (`a + b + c` is two levels deep), a call or field of a chain.
pub(crate) const MAX_DEPTH: u32 = 256;

/// The stack the parser runs on. Measured in a debug build, every shape of
/// nesting at `MAX_DEPTH` uses less than a quarter of it
/// (`deep_nesting_of_every_kind`).
#[cfg(not(target_family = "wasm"))]
pub(crate) const PARSER_STACK: usize = 64 << 20;

/// Runs `f` on a thread with `PARSER_STACK` bytes of stack, so that the
/// depth the parser accepts does not depend on the caller's stack.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn on_parser_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("jobo-parser".into())
            .stack_size(PARSER_STACK)
            .spawn_scoped(scope, f)
            .expect("spawning the parser thread")
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}

/// On wasm there are no threads: the parser runs on the caller's stack,
/// whose size the build of the wasm module sets: it must hold
/// `MAX_DEPTH` levels of nesting.
#[cfg(target_family = "wasm")]
pub(crate) fn on_parser_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    f()
}

pub(crate) struct Parser<'a> {
    src: &'a str,
    tokens: Vec<Token>,
    comments: Vec<crate::Comment>,
    pos: usize,
    diags: Vec<Diagnostic>,
    depth: u32,
    /// Set once nesting went too deep: the rest of the input is skipped.
    aborted: bool,
    /// Inside a head expression: a record literal is not read (Rule 11.14).
    pub(crate) no_record: bool,
    /// Inside a hardware, keyset, board or connector declaration: list
    /// literals are allowed (Rule 11.14).
    pub(crate) in_hardware: bool,
    /// `…` is accepted where the examples of the specification use it.
    pub(crate) ellipsis: bool,
    /// The token at which a list literal may begin: an argument or a
    /// setting value in a hardware declaration (Rule 11.14).
    pub(crate) list_at: Option<usize>,
    /// Set when a list was read at `list_at`.
    pub(crate) list_used: bool,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(src: &'a str, opts: LexOptions) -> Self {
        let lexed = lex(src, opts);
        Parser {
            src,
            tokens: lexed.tokens,
            comments: lexed.comments,
            pos: 0,
            diags: lexed.diagnostics,
            depth: 0,
            aborted: false,
            no_record: false,
            in_hardware: false,
            ellipsis: opts.ellipsis,
            list_at: None,
            list_used: false,
        }
    }

    /// The diagnostics, in source order.
    pub(crate) fn finish(mut self) -> Vec<Diagnostic> {
        self.diags.sort_by_key(|d| d.span.start);
        self.diags
    }

    pub(crate) fn diag_count(&self) -> usize {
        self.diags.len()
    }

    // ---- The cursor ----

    pub(crate) fn peek(&self) -> Token {
        self.peek_at(0)
    }

    pub(crate) fn peek_at(&self, n: usize) -> Token {
        let i = (self.pos + n).min(self.tokens.len() - 1);
        self.tokens[i]
    }

    pub(crate) fn kind(&self) -> TokenKind {
        self.peek().kind
    }

    pub(crate) fn at_eof(&self) -> bool {
        self.kind() == TokenKind::Eof
    }

    pub(crate) fn at(&self, p: Punct) -> bool {
        self.kind() == TokenKind::Punct(p)
    }

    pub(crate) fn at_kw(&self, k: Keyword) -> bool {
        self.kind() == TokenKind::Keyword(k)
    }

    /// A lower name with this text: a contextual keyword (Rule 11.5).
    pub(crate) fn at_word(&self, word: &str) -> bool {
        self.word_at(0, word)
    }

    pub(crate) fn word_at(&self, n: usize, word: &str) -> bool {
        let t = self.peek_at(n);
        t.kind == TokenKind::LowerName && self.text(t) == word
    }

    pub(crate) fn text(&self, t: Token) -> &'a str {
        &self.src[t.span.start as usize..t.span.end as usize]
    }

    pub(crate) fn bump(&mut self) -> Token {
        let t = self.peek();
        if t.kind != TokenKind::Eof {
            self.pos += 1;
        }
        t
    }

    /// The span of the token before the current one.
    pub(crate) fn prev_span(&self) -> Span {
        if self.pos == 0 {
            Span::default()
        } else {
            self.tokens[self.pos - 1].span
        }
    }

    pub(crate) fn eat(&mut self, p: Punct) -> bool {
        if self.at(p) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn eat_kw(&mut self, k: Keyword) -> bool {
        if self.at_kw(k) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn eat_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Consumes `p`, or reports that it was expected.
    pub(crate) fn expect(&mut self, p: Punct) -> bool {
        if self.eat(p) {
            return true;
        }
        let found = self.peek();
        self.error(
            Code::UnexpectedToken,
            found.span,
            format!("expected `{}`, found {}", p.as_str(), self.describe(found)),
        );
        false
    }

    pub(crate) fn expect_eof(&mut self, what: &str) {
        if !self.at_eof() {
            let t = self.peek();
            let message = format!("expected {what}, found {}", self.describe(t));
            self.error(Code::UnexpectedToken, t.span, message);
        }
    }

    pub(crate) fn describe(&self, t: Token) -> String {
        match t.kind {
            TokenKind::UpperName | TokenKind::LowerName => format!("`{}`", self.text(t)),
            k => k.to_string(),
        }
    }

    // ---- Names ----

    pub(crate) fn name_of(&self, t: Token) -> Name {
        Name {
            text: self.text(t).to_string(),
            span: t.span,
        }
    }

    /// A name of either case, or a reserved word reported as such.
    pub(crate) fn parse_name(&mut self, what: &str) -> Option<Name> {
        let t = self.peek();
        match t.kind {
            TokenKind::UpperName | TokenKind::LowerName => {
                self.bump();
                Some(self.name_of(t))
            }
            TokenKind::Keyword(k) => {
                self.bump();
                self.error(
                    Code::ReservedWord,
                    t.span,
                    format!("`{}` is a reserved word; it cannot be {what}", k.as_str()),
                );
                Some(self.name_of(t))
            }
            _ => {
                let message = format!("expected {what}, found {}", self.describe(t));
                self.error(Code::UnexpectedToken, t.span, message);
                None
            }
        }
    }

    /// A name that must have one case (Rule 11.4): the wrong case is
    /// reported, and the name is kept.
    pub(crate) fn parse_cased_name(&mut self, upper: bool, what: &str) -> Option<Name> {
        let name = self.parse_name(what)?;
        if !matches!(self.tokens[self.pos - 1].kind, TokenKind::Keyword(_))
            && name.is_upper() != upper
        {
            let case = if upper { "an upper" } else { "a lower" };
            self.error(
                Code::WrongCase,
                name.span,
                format!("`{}`: {what} has {case} name", name.text),
            );
        }
        Some(name)
    }

    /// A label: a lower name or a reserved word (Rule 11.5).
    pub(crate) fn at_label(&self) -> bool {
        matches!(self.kind(), TokenKind::LowerName | TokenKind::Keyword(_))
    }

    pub(crate) fn label_at(&self, n: usize) -> bool {
        matches!(
            self.peek_at(n).kind,
            TokenKind::LowerName | TokenKind::Keyword(_)
        )
    }

    pub(crate) fn parse_label(&mut self) -> Option<Name> {
        if self.at_label() {
            let t = self.bump();
            Some(self.name_of(t))
        } else {
            let t = self.peek();
            let message = format!("expected a label, found {}", self.describe(t));
            self.error(Code::UnexpectedToken, t.span, message);
            None
        }
    }

    /// The doc comments directly before the current token, ignoring other
    /// trivia, as one span (Rule 11.3).
    pub(crate) fn doc_before(&self) -> Option<Span> {
        let start = self.peek().span.start;
        let after = self.prev_span().end;
        let docs: Vec<Span> = self
            .comments
            .iter()
            .filter(|c| c.doc && c.span.start >= after && c.span.end <= start)
            .map(|c| c.span)
            .collect();
        Some(docs.first()?.to(*docs.last()?))
    }

    // ---- Errors and recovery ----

    pub(crate) fn error(&mut self, code: Code, span: Span, message: impl Into<String>) {
        if self.aborted {
            return;
        }
        self.diags.push(Diagnostic::new(code, span, message));
    }

    /// Enters one level of nesting; false (and the rest of the input
    /// skipped) when it is too deep.
    pub(crate) fn enter(&mut self) -> bool {
        if self.aborted {
            return false;
        }
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            let span = self.peek().span;
            self.error(
                Code::NestingTooDeep,
                span,
                format!("nesting deeper than {MAX_DEPTH} levels"),
            );
            self.aborted = true;
            self.pos = self.tokens.len() - 1;
            self.depth -= 1;
            return false;
        }
        true
    }

    pub(crate) fn leave(&mut self) {
        self.depth -= 1;
    }

    /// Skips to the end of the current item: past the next `;`, or up to
    /// the `}` that closes the current braces (Rule 11.22).
    pub(crate) fn recover(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.kind() {
                TokenKind::Eof => return,
                TokenKind::Punct(
                    Punct::LBrace | Punct::HashBrace | Punct::LParen | Punct::LBracket,
                ) => {
                    depth += 1;
                }
                TokenKind::Punct(Punct::RBrace | Punct::RParen | Punct::RBracket) => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                }
                TokenKind::Punct(Punct::Semi) if depth == 0 => {
                    self.bump();
                    return;
                }
                _ => {}
            }
            self.bump();
        }
    }

    /// Parses the items of braces already opened, up to and including the
    /// closing `}`: each item ends with `;` (Rule 11.7). `item` parses one
    /// item without its `;`.
    pub(crate) fn parse_items<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Option<T>,
    ) -> Vec<T> {
        self.parse_items_in(true, &mut item)
    }

    /// Like `parse_items`, but for items that run to the end of the input
    /// (`braced` false), as in a fragment of the specification's examples.
    pub(crate) fn parse_items_in<T>(
        &mut self,
        braced: bool,
        // `dyn`, so that the loop is compiled once per item type rather
        // than once per call site (build size, e.g. for a browser build).
        item: &mut dyn FnMut(&mut Self) -> Option<T>,
    ) -> Vec<T> {
        let mut items = Vec::new();
        loop {
            if braced && self.at(Punct::RBrace) {
                self.bump();
                break;
            }
            if !braced && self.at_eof() {
                break;
            }
            if self.at_eof() {
                let span = self.peek().span;
                self.error(
                    Code::UnclosedDelimiter,
                    span,
                    "expected `}` before the end of the file",
                );
                break;
            }
            if self.at(Punct::Semi) {
                let t = self.bump();
                self.error(
                    Code::ExtraSemicolon,
                    t.span,
                    "unexpected `;`: no item ends here",
                );
                continue;
            }
            let start = self.pos;
            let before = self.diag_count();
            let parsed = item(self);
            let failed = self.diag_count() > before;
            if let Some(x) = parsed {
                items.push(x);
            }
            if self.eat(Punct::Semi) {
                continue;
            }
            // An elided item `…` may stand without its `;`.
            if self.ellipsis
                && self.pos > start
                && self.tokens[self.pos - 1].kind == TokenKind::Ellipsis
            {
                continue;
            }
            if !failed {
                let at = self.prev_span().end_point();
                let found = self.peek();
                let message = format!(
                    "expected `;` after this item, found {}",
                    self.describe(found)
                );
                self.error(Code::MissingSemicolon, at, message);
            }
            if self.pos == start {
                self.bump();
            }
            self.recover();
        }
        items
    }

    /// Like `parse_list`, for a list the grammar requires to have at least
    /// one element (`A ("," A)*`).
    pub(crate) fn parse_list1<T>(
        &mut self,
        close: Punct,
        what: &str,
        mut elem: impl FnMut(&mut Self) -> Option<T>,
    ) -> Vec<T> {
        if self.at(close) {
            let t = self.peek();
            let message = format!("expected {what}, found {}", self.describe(t));
            self.error(Code::UnexpectedToken, t.span, message);
        }
        self.parse_list_dyn(close, &mut elem)
    }

    /// Parses `open elem (, elem)* ,? close`, allowing a trailing comma
    /// (Rule 11.7). The opening token is already consumed.
    pub(crate) fn parse_list<T>(
        &mut self,
        close: Punct,
        mut elem: impl FnMut(&mut Self) -> Option<T>,
    ) -> Vec<T> {
        self.parse_list_dyn(close, &mut elem)
    }

    /// The loop of `parse_list`, compiled once per element type.
    fn parse_list_dyn<T>(
        &mut self,
        close: Punct,
        elem: &mut dyn FnMut(&mut Self) -> Option<T>,
    ) -> Vec<T> {
        let mut out = Vec::new();
        while !self.at(close) && !self.at_eof() {
            if self.ellipsis && self.kind() == TokenKind::Ellipsis {
                // `…` for omitted elements, in the specification's examples.
                self.bump();
                if !self.eat(Punct::Comma) {
                    break;
                }
                continue;
            }
            let start = self.pos;
            if let Some(x) = elem(self) {
                out.push(x);
            }
            if self.pos == start {
                break;
            }
            if !self.eat(Punct::Comma) {
                break;
            }
        }
        self.expect(close);
        out
    }
}
