//! Timelines (Rule 11.21): a subset of KDL v2, read with the tokens and
//! trivia of ch. 11.
//!
//! The reader is generic: it reads nodes (a name, arguments, properties
//! and children) as KDL does, deciding from the tokens' spans what the
//! lexer does not tell apart: whether a line break lies between two
//! tokens (a node's end), and whether a time has trivia inside. In
//! scenario mode the nodes are then checked into `at` nodes of events.

use super::Parser;
use crate::ast::*;
use crate::diag::{Choice, DiagKind, Shape, What};
use crate::{Keyword, Punct, Span, TokenKind};

/// The node names of the vector notation of ch. 2, which only the
/// specification's test vectors use. In a scenario, each is reported as
/// vector notation.
pub const VECTOR_NODES: &[&str] = &[
    "start",
    "closed",
    "disconnected",
    "protocol",
    "physical",
    "closes",
    "opens",
    "detent",
    "skips",
    "link",
    "discarded",
    "connect",
    "delivered",
    "either",
    "outcome",
];

/// The nodes of a scenario's timeline. Inside a timeline their names are
/// keywords (Rule 11.5), never value paths, so an argument with one of
/// these names is a node missing the end before it (`press K0 release
/// K1`, `kb A kb`). The vector notation of ch. 2 is not part of the
/// language: its names are ordinary names in a scenario.
const SCENARIO_NODES: &[&str] = &[
    "at",
    "expect",
    "press",
    "release",
    "step",
    "led",
    "suspend",
    "resume",
    "kb",
    "cc",
    "ind",
    "bootloader",
    "reset",
];

/// The other keywords of a timeline (Rule 11.5): words in a node's
/// fixed places, never value paths.
const TIMELINE_WORDS: &[&str] = &["deferral_capacity", "cw", "ccw", "on", "off"];

/// The words that KDL v2 does not read as an identifier: `true`,
/// `false`, `null`, `inf` and `nan` (`-inf` starts with `-`, which no
/// name or value of a timeline does).
const KDL_KEYWORDS: &[&str] = &["true", "false", "null", "inf", "nan"];

/// The input nodes of a scenario's `at` node.
const INPUT_NODES: &[&str] = &["press", "release", "step", "led", "suspend", "resume"];

/// Which timelines are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineMode {
    /// A scenario's timeline (Rule 11.21): `at` nodes of events only.
    Scenario,
    /// A test vector's timeline, which may also use the vector notation
    /// of ch. 2.
    Vector,
}

/// A character that KDL v2 reads as a line break and Rule 11.3 does not
/// (a carriage return is one only where it does not end a line comment).
fn kdl_only_line_break(c: char) -> bool {
    matches!(c, '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// A code point that KDL v2 disallows in a document.
fn kdl_disallowed(c: char) -> bool {
    matches!(c,
        '\u{00}'..='\u{08}'
        | '\u{0E}'..='\u{1F}'
        | '\u{7F}'
        | '\u{200E}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}'
        | '\u{FEFF}')
}

fn is_name(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::UpperName | TokenKind::LowerName | TokenKind::Keyword(_)
    )
}

/// The text of a value that is a plain name (not a path, not a time).
fn plain_word(v: &NodeValue) -> Option<&str> {
    match v {
        NodeValue::Word(Expr {
            kind: ExprKind::Name(n),
            ..
        }) => Some(&n.text),
        _ => None,
    }
}

/// A value path, which no keyword of a timeline is (Rule 11.5).
fn word(v: &NodeValue) -> Option<Expr> {
    if plain_word(v).is_some_and(|w| SCENARIO_NODES.contains(&w) || TIMELINE_WORDS.contains(&w)) {
        return None;
    }
    match v {
        NodeValue::Word(e) => Some(e.clone()),
        NodeValue::Time { .. } => None,
    }
}

/// Whether ch. 2 gives this node this property: `arrives` on an input of an
/// `at` node, a window on `delivered`.
fn vector_property(node: &str, key: &str) -> bool {
    match node {
        "press" | "release" | "step" | "led" | "suspend" | "resume" | "protocol" | "connect" => {
            key == "arrives"
        }
        "delivered" => matches!(key, "from" | "to" | "gap_from" | "gap_to"),
        _ => false,
    }
}

/// One of a choice's two words; true for the first.
fn choice(v: &NodeValue, choice: Choice) -> Option<bool> {
    let (yes, no) = choice.words();
    match plain_word(v)? {
        w if w == yes => Some(true),
        w if w == no => Some(false),
        _ => None,
    }
}

impl Parser<'_> {
    /// A timeline from the current token: to the end of the input, or,
    /// when `braced`, up to the `}` that closes the scenario block it
    /// stands in, which is left unread.
    pub(crate) fn parse_timeline(&mut self, mode: TimelineMode, braced: bool) -> Timeline {
        // The text of the timeline starts after the token before it, so
        // that comments before its first node are checked too.
        let after = self.prev_span().end;
        let nodes = self.read_nodes(braced, braced);
        let end = self.peek().span.start;
        self.check_timeline_comments(Span::new(after as usize, end as usize));
        let start = nodes.first().map_or(end, |n| n.span.start);
        let span = Span::new(start as usize, end as usize);
        let ats = match mode {
            TimelineMode::Scenario => self.check_scenario(&nodes),
            TimelineMode::Vector => {
                self.check_vector(&nodes);
                Vec::new()
            }
        };
        Timeline { nodes, ats, span }
    }

    // ---- The generic reader ----

    /// Nodes up to the end of the input, or, when `braced`, up to a `}`,
    /// which is left unread. In a scenario block's timeline (`block`), a
    /// scenario part is reported as one that comes too late, and skipped as
    /// the item it is.
    fn read_nodes(&mut self, braced: bool, block: bool) -> Vec<Node> {
        let mut nodes = Vec::new();
        loop {
            match self.kind() {
                TokenKind::Eof => break,
                TokenKind::Punct(Punct::RBrace) if braced => break,
                TokenKind::Punct(Punct::RBrace) => {
                    let t = self.bump();
                    self.expected(What::Node, t);
                    continue;
                }
                TokenKind::Punct(Punct::Semi) => {
                    let t = self.bump();
                    self.error(t.span, DiagKind::ExtraSemicolon);
                    continue;
                }
                TokenKind::Keyword(_) | TokenKind::LowerName
                    if block && self.at_scenario_part() =>
                {
                    let t = self.bump();
                    self.error(t.span, DiagKind::PartAfterTimeline);
                    self.recover();
                    continue;
                }
                _ => {}
            }
            let start = self.pos;
            match self.read_node() {
                Some(node) => nodes.push(node),
                None => self.recover_node(self.pos == start),
            }
        }
        nodes
    }

    /// `name (value | key=value)* ({ nodes })? end`. None, with the error
    /// reported, when the node cannot be read up to its end.
    fn read_node(&mut self) -> Option<Node> {
        let t = self.peek();
        if !is_name(t.kind) {
            self.expected(What::Node, t);
            return None;
        }
        self.bump();
        let name = self.name_of(t);
        if KDL_KEYWORDS.contains(&name.text.as_str()) {
            self.error(name.span, DiagKind::KdlKeyword);
            return None;
        }
        let mut args = Vec::new();
        let mut props = Vec::new();
        while !self.at_node_part_end() {
            let t = self.peek();
            let eq = self.peek_at(1);
            if is_name(t.kind) && eq.kind == TokenKind::Punct(Punct::Eq) {
                self.bump();
                self.bump();
                let key = self.name_of(t);
                // No space around `=` (Rule 11.21).
                if eq.trivia_before || self.peek().trivia_before {
                    self.error(eq.span, DiagKind::PropertySpace);
                    return None;
                }
                if self.at_node_part_end() {
                    let found = self.peek();
                    self.expected(What::NodeValue, found);
                    return None;
                }
                let value = self.read_value()?;
                props.push((key, value));
            } else {
                args.push(self.read_value()?);
            }
        }
        let children = if self.at(Punct::LBrace) && !self.line_break_before() {
            self.bump();
            if !self.enter() {
                return None;
            }
            let children = self.read_nodes(true, false);
            self.leave();
            if !self.eat(Punct::RBrace) {
                let span = self.peek().span;
                self.error(span, DiagKind::UnclosedBrace);
            }
            Some(children)
        } else {
            None
        };
        let span = name.span.to(self.prev_span());
        if !self.eat(Punct::Semi)
            && !self.at(Punct::RBrace)
            && !self.at_eof()
            && !self.line_break_before()
        {
            let span = self.peek().span;
            self.error(span, DiagKind::NodeEnd);
        }
        Some(Node {
            name,
            args,
            props,
            children,
            span,
        })
    }

    /// Where a node's arguments and properties stop: its children, its
    /// end, or a line break.
    fn at_node_part_end(&self) -> bool {
        matches!(
            self.kind(),
            TokenKind::Eof | TokenKind::Punct(Punct::LBrace | Punct::RBrace | Punct::Semi)
        ) || self.line_break_before()
    }

    /// An argument or a property's value: a value path or a time.
    fn read_value(&mut self) -> Option<NodeValue> {
        let t = self.peek();
        match t.kind {
            TokenKind::Int(_) | TokenKind::Duration(_) => Some(self.read_time()),
            TokenKind::UpperName | TokenKind::LowerName => self.read_path().map(NodeValue::Word),
            TokenKind::Keyword(Keyword::True | Keyword::False) => {
                self.error(t.span, DiagKind::KdlKeyword);
                None
            }
            // A time is never negative.
            TokenKind::Punct(Punct::Minus) => {
                self.expected(What::Time, t);
                None
            }
            _ => {
                self.expected(What::NodeValue, t);
                None
            }
        }
    }

    /// `Time ::= IntLit ("." Digit Digit? Digit?)?`, with no trivia inside
    /// and no `_`, the integer part at most `Int.MAX`. A malformed time is
    /// read as far as it goes on its line, reported once, and is 0.
    fn read_time(&mut self) -> NodeValue {
        let t = self.bump();
        let mut bad = self.drop_literal_error(t.span) || self.text(t).contains('_');
        let int = match t.kind {
            TokenKind::Int(v) => v,
            _ => {
                bad = true;
                0
            }
        };
        let mut frac = 0;
        if self.at(Punct::Dot) && !self.line_break_before() {
            let dot = self.bump();
            bad |= dot.trivia_before;
            let f = self.peek();
            if matches!(f.kind, TokenKind::Int(_) | TokenKind::Duration(_))
                && !self.line_break_before()
            {
                self.bump();
                bad |= self.drop_literal_error(f.span) || f.trivia_before;
                let text = self.text(f);
                if (1..=3).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()) {
                    frac = text.bytes().fold(0u64, |v, d| v * 10 + u64::from(d - b'0'));
                    for _ in text.len()..3 {
                        frac *= 10;
                    }
                } else {
                    bad = true;
                }
            } else {
                bad = true;
            }
        }
        let span = t.span.to(self.prev_span());
        if bad {
            self.error(span, DiagKind::BadTime);
            return NodeValue::Time { micros: 0, span };
        }
        NodeValue::Time {
            micros: int * 1000 + frac,
            span,
        }
    }

    /// Removes the lexer's error on a literal that is part of a time, which
    /// is then reported as a bad time instead; true if there was one.
    fn drop_literal_error(&mut self, span: Span) -> bool {
        let before = self.diags.len();
        self.diags.retain(|d| {
            !(d.span == span
                && matches!(
                    d.kind,
                    DiagKind::LiteralTooLarge { .. } | DiagKind::BadLiteral
                ))
        });
        self.diags.len() < before
    }

    /// A value path with no trivia inside (`std.A`), as an expression.
    fn read_path(&mut self) -> Option<Expr> {
        let t = self.bump();
        let mut e = Expr {
            kind: ExprKind::Name(self.name_of(t)),
            span: t.span,
        };
        let mut levels = 0;
        let mut ok = true;
        while self.at(Punct::Dot) && !self.peek().trivia_before {
            let next = self.peek_at(1);
            if !is_name(next.kind) || next.trivia_before {
                self.bump();
                self.expected(What::NameAfterDot, next);
                ok = false;
                break;
            }
            if !self.enter() {
                ok = false;
                break;
            }
            levels += 1;
            e = self.parse_field(e);
        }
        for _ in 0..levels {
            self.leave();
        }
        // KDL reads `null.A` as an identifier, but not `null` alone.
        if let ExprKind::Name(n) = &e.kind
            && KDL_KEYWORDS.contains(&n.text.as_str())
        {
            self.error(n.span, DiagKind::KdlKeyword);
            return None;
        }
        ok.then_some(e)
    }

    /// Whether a line break (Rule 11.21) lies between the token before
    /// the current one and the current one: a line feed or a carriage
    /// return outside a block comment. A line comment's text holds
    /// neither; the line feed that ends it lies after it.
    fn line_break_before(&self) -> bool {
        let from = self.prev_span().end;
        let to = self.peek().span.start;
        let breaks = |s: &str| s.contains(['\n', '\r']);
        let mut at = from as usize;
        let first = self.comments.partition_point(|c| c.span.start < from);
        for c in &self.comments[first..] {
            if c.span.start >= to {
                break;
            }
            if breaks(&self.src[at..c.span.start as usize]) {
                return true;
            }
            at = c.span.end as usize;
        }
        breaks(&self.src[at.min(to as usize)..to as usize])
    }

    /// Skips the rest of a node that could not be read up to its end,
    /// keeping braces balanced; first one token when `skip_one` (nothing
    /// of the node was read). A `;` ending it is consumed; a `}` closing
    /// the braces around it is not.
    fn recover_node(&mut self, skip_one: bool) {
        let mut depth = 0u32;
        let mut first = skip_one;
        loop {
            if self.at_eof() {
                return;
            }
            if !first && depth == 0 {
                if self.eat(Punct::Semi) {
                    return;
                }
                if self.at(Punct::RBrace) || self.line_break_before() {
                    return;
                }
            }
            first = false;
            match self.kind() {
                TokenKind::Punct(Punct::LBrace | Punct::HashBrace) => depth += 1,
                TokenKind::Punct(Punct::RBrace) => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
    }

    /// Characters that a timeline's comments cannot contain (Rule 11.21).
    fn check_timeline_comments(&mut self, span: Span) {
        let src = self.src;
        let first = self.comments.partition_point(|c| c.span.start < span.start);
        let mut i = first;
        while i < self.comments.len() && self.comments[i].span.end <= span.end {
            let c = self.comments[i].span;
            i += 1;
            let text = &src[c.start as usize..c.end as usize];
            let line = text.starts_with("//");
            for (at, ch) in text.char_indices() {
                let bad = kdl_disallowed(ch)
                    || (line
                        && (kdl_only_line_break(ch)
                            || (ch == '\r'
                                && !(at + 1 == text.len()
                                    && src[c.end as usize..].starts_with('\n')))));
                if bad {
                    let start = c.start as usize + at;
                    self.error(
                        Span::new(start, start + ch.len_utf8()),
                        DiagKind::CommentChar { c: ch },
                    );
                }
            }
        }
    }

    // ---- Vector mode ----

    /// The nodes of a test vector's timeline: every name is one of a
    /// scenario's or of the vector notation (ch. 2), no argument is a node
    /// missing its end, and a property stands only where ch. 2 has it. The
    /// notation is not run, so nothing else is checked (#127).
    fn check_vector(&mut self, nodes: &[Node]) {
        for node in nodes {
            self.check_vector_node(node);
        }
    }

    fn check_vector_node(&mut self, node: &Node) {
        let name = node.name.text.as_str();
        if !SCENARIO_NODES.contains(&name) && !VECTOR_NODES.contains(&name) {
            self.error(node.name.span, DiagKind::UnknownNode { vector: false });
            return;
        }
        // `discarded press RA`: the one place that a node's name is an
        // argument.
        let skip = usize::from(
            name == "discarded"
                && node
                    .args
                    .first()
                    .is_some_and(|a| plain_word(a).is_some_and(|w| w == "press" || w == "release")),
        );
        if let Some(next) = node.args.iter().skip(skip).find(|a| {
            plain_word(a).is_some_and(|w| SCENARIO_NODES.contains(&w) || VECTOR_NODES.contains(&w))
        }) {
            self.error(next.span(), DiagKind::NodeEnd);
            return;
        }
        for (key, _) in &node.props {
            if !vector_property(name, &key.text) {
                self.shape(key.span, Shape::Property);
                return;
            }
        }
        for child in node.children.iter().flatten() {
            self.check_vector_node(child);
        }
    }

    // ---- Scenario mode ----

    /// The `at` nodes of a scenario's timeline, as events.
    fn check_scenario(&mut self, nodes: &[Node]) -> Vec<At> {
        let mut ats = Vec::new();
        for node in nodes {
            if node.name.text == "at" {
                if let Some(at) = self.check_at(node) {
                    ats.push(at);
                }
            } else {
                self.unknown_node(node);
            }
        }
        ats
    }

    fn unknown_node(&mut self, node: &Node) {
        let vector = VECTOR_NODES.contains(&node.name.text.as_str());
        self.error(node.name.span, DiagKind::UnknownNode { vector });
    }

    fn shape(&mut self, span: Span, shape: Shape) {
        self.error(span, DiagKind::NodeShape { shape });
    }

    /// Reports a property, an argument that names a node, or a number of
    /// arguments outside `min..=max`; true if the node has none of them.
    /// An argument that names a node, in any place, is that node, missing
    /// the end before it (Rule 11.5).
    fn check_arity(&mut self, node: &Node, shape: Shape, min: usize, max: usize) -> bool {
        if let Some((key, _)) = node.props.first() {
            self.shape(key.span, Shape::Property);
            return false;
        }
        if let Some(next) = node
            .args
            .iter()
            .find(|a| plain_word(a).is_some_and(|w| SCENARIO_NODES.contains(&w)))
        {
            self.error(next.span(), DiagKind::NodeEnd);
            return false;
        }
        if node.args.len() > max {
            self.shape(node.name.span, shape);
            return false;
        }
        if node.args.len() < min {
            self.shape(node.name.span, shape);
            return false;
        }
        true
    }

    /// Whether an error was reported inside `span`, so that what the
    /// reader dropped is not reported again as missing.
    fn has_error_in(&self, span: Span) -> bool {
        self.diags
            .iter()
            .any(|d| d.span.start >= span.start && d.span.end <= span.end)
    }

    /// `at <time> { inputs… expect { outputs… } }`
    fn check_at(&mut self, node: &Node) -> Option<At> {
        if !self.check_arity(node, Shape::At, 1, 1) {
            return None;
        }
        let NodeValue::Time {
            micros,
            span: time_span,
        } = node.args[0]
        else {
            self.shape(node.name.span, Shape::At);
            return None;
        };
        let children = match &node.children {
            Some(c) if !c.is_empty() => c,
            Some(_) if self.has_error_in(node.span) => return None,
            _ => {
                self.shape(node.name.span, Shape::At);
                return None;
            }
        };
        let mut at = At {
            time: micros,
            time_span,
            inputs: Vec::new(),
            expect: Vec::new(),
            span: node.span,
        };
        // The `expect` read, and whether it was reported as not last.
        let mut expect: Option<(Span, bool)> = None;
        for child in children {
            if child.name.text == "expect" {
                if expect.is_some() {
                    self.shape(child.name.span, Shape::Expect);
                    continue;
                }
                expect = Some((child.name.span, false));
                at.expect = self.check_expect(child);
                continue;
            }
            // An input after `expect`; anything else is reported as itself.
            if let Some((span, reported @ false)) = &mut expect
                && INPUT_NODES.contains(&child.name.text.as_str())
            {
                *reported = true;
                let span = *span;
                self.shape(span, Shape::Expect);
            }
            if let Some(input) = self.check_input(child) {
                at.inputs.push(input);
            }
        }
        Some(at)
    }

    /// `expect { outputs… }`, with at least one output.
    fn check_expect(&mut self, node: &Node) -> Vec<Expected> {
        if !self.check_arity(node, Shape::Expect, 0, 0) {
            return Vec::new();
        }
        let children = match &node.children {
            Some(c) if !c.is_empty() => c,
            Some(_) if self.has_error_in(node.span) => return Vec::new(),
            _ => {
                self.shape(node.name.span, Shape::Expect);
                return Vec::new();
            }
        };
        children
            .iter()
            .filter_map(|child| self.check_output(child))
            .collect()
    }

    /// Reports children on a node that takes none; true if it has none.
    fn check_leaf(&mut self, node: &Node, shape: Shape) -> bool {
        if node.children.is_some() {
            self.shape(node.name.span, shape);
            return false;
        }
        true
    }

    /// `Input`
    fn check_input(&mut self, node: &Node) -> Option<TestInput> {
        let name = node.name.text.as_str();
        let (shape, min, max) = match name {
            "press" | "release" => (Shape::Key, 1, 1),
            "step" => (Shape::Step, 2, 2),
            "led" => (Shape::Led, 2, 2),
            "suspend" | "resume" => (Shape::Bare, 0, 0),
            _ => {
                self.unknown_node(node);
                return None;
            }
        };
        if !self.check_arity(node, shape, min, max) || !self.check_leaf(node, shape) {
            return None;
        }
        let a = &node.args;
        let input = match name {
            "press" => word(&a[0]).map(TestInput::Press),
            "release" => word(&a[0]).map(TestInput::Release),
            "step" => word(&a[0])
                .zip(choice(&a[1], Choice::CwCcw))
                .map(|(encoder, cw)| TestInput::Step { encoder, cw }),
            "led" => word(&a[0])
                .zip(choice(&a[1], Choice::OnOff))
                .map(|(led, on)| TestInput::Led { led, on }),
            "suspend" => Some(TestInput::Suspend),
            _ => Some(TestInput::Resume),
        };
        if input.is_none() {
            self.shape(node.name.span, shape);
        }
        input
    }

    /// `Output`
    fn check_output(&mut self, node: &Node) -> Option<Expected> {
        let name = node.name.text.as_str();
        let (shape, min, max) = match name {
            "kb" | "cc" => (Shape::Report, 0, usize::MAX),
            "ind" => (Shape::Ind, 2, 2),
            "bootloader" => (Shape::Bootloader, 0, 1),
            "reset" => (Shape::Bare, 0, 0),
            _ => {
                self.unknown_node(node);
                return None;
            }
        };
        if !self.check_arity(node, shape, min, max) || !self.check_leaf(node, shape) {
            return None;
        }
        let a = &node.args;
        let output = match name {
            "kb" | "cc" => a.iter().map(word).collect::<Option<Vec<_>>>().map(|v| {
                if name == "kb" {
                    Expected::Kb(v)
                } else {
                    Expected::Cc(v)
                }
            }),
            "ind" => word(&a[0])
                .zip(choice(&a[1], Choice::OnOff))
                .map(|(indicator, on)| Expected::Ind { indicator, on }),
            "bootloader" => match a.first() {
                None => Some(Expected::Bootloader(None)),
                Some(v) => word(v).map(|h| Expected::Bootloader(Some(h))),
            },
            _ => Some(Expected::Reset),
        };
        if output.is_none() {
            self.shape(node.name.span, shape);
        }
        output
    }
}
