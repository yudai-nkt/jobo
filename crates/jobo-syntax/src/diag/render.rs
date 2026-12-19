//! Diagnostics as English text. Written with `push_str` only: the
//! compiler's core does not format (see `CLAUDE.md`, "Code size and the
//! browser").

use jobo_diag::text::{push_char_debug, push_decimal, quoted, slice};

use super::{DiagKind, Found, LiteralMax, NameRole, OutcomeTakes, Part, Shape, What};
use crate::{Span, TokenKind};

pub(super) fn render(kind: &DiagKind, src: &str, span: Span, out: &mut String) {
    let own = slice(src, span);
    match *kind {
        DiagKind::UnexpectedChar { c } => {
            out.push_str("unexpected character '");
            push_char_debug(out, c);
            out.push('\'');
        }
        DiagKind::UnclosedComment => {
            out.push_str("this block comment is not closed by the end of the file")
        }
        DiagKind::NonAscii => {
            // As `{:?}` of a str: every character escaped as a char is,
            // except quotes, which non-ASCII text does not contain.
            out.push('"');
            for c in own.chars() {
                out.extend(c.escape_debug());
            }
            out.push_str("\" is outside the ASCII range; only comments may contain it");
        }
        DiagKind::ByteOrderMark => out.push_str(
            "a byte order mark is not allowed; code is ASCII (save the file as UTF-8 without BOM)",
        ),
        DiagKind::BadLiteral => {
            quoted(out, own);
            out.push_str(" is not a literal; a duration ends with `us`, `ms` or `s`");
        }
        DiagKind::LiteralTooLarge { max } => {
            quoted(out, own);
            out.push_str(match max {
                LiteralMax::Int => " exceeds `Int.MAX`",
                LiteralMax::Duration => " exceeds `Duration.MAX`",
            });
        }
        DiagKind::InvalidUtf8 => out.push_str("the file is not UTF-8 text"),
        DiagKind::Expected { what, found } => {
            out.push_str("expected ");
            push_what(out, what);
            push_found(out, src, found);
        }
        DiagKind::MissingSemicolon { found, after_item } => {
            out.push_str(if after_item {
                "expected `;` after this item"
            } else {
                "expected `;`"
            });
            push_found(out, src, found);
        }
        DiagKind::ExtraSemicolon => out.push_str("unexpected `;`: no item ends here"),
        DiagKind::UnclosedBrace => out.push_str("expected `}` before the end of the file"),
        DiagKind::KeymapNeedsParameter => {
            out.push_str("a keymap of the form `keymap k(…) = …;` has a parameter")
        }
        DiagKind::BlockParameter => out.push_str(
            "the parameter of a keymap, base or layer block is written `(name: Type)`",
        ),
        DiagKind::BindTarget => out.push_str("`bind` names an indicator: `bind CapsInd = …;`"),
        DiagKind::CompoundAssignment { op } => {
            out.push_str("there is no compound assignment (Rule 11.13): write `x := x ");
            out.push_str(op.as_str());
            out.push_str(" e`");
        }
        DiagKind::ChainedComparison => {
            out.push_str("comparisons do not chain: write `a < b && b < c`")
        }
        DiagKind::RecordInHead => {
            out.push_str("a record literal here would be read as the start of the body; write it in parentheses: `(");
            out.push_str(own);
            out.push_str(")`");
        }
        DiagKind::ListOperand => out
            .push_str("a list literal is the whole argument or setting value, not an operand"),
        DiagKind::ListOutsideHardware => out.push_str(
            "a list literal is allowed only as an argument or a setting value in a hardware, keyset, board or connector declaration",
        ),
        DiagKind::UnionOutsideScoped => out.push_str(
            "`|=` is only the scoped add `scoped x |= s` (Rule 8.8); to change a variable, write `x := x | s`",
        ),
        DiagKind::NotAPlace => out.push_str("only a variable, or a field of one, can be assigned"),
        DiagKind::ImportAfterDeclaration => {
            out.push_str("imports come before every declaration of the module")
        }
        DiagKind::EmptyEffects => out.push_str(
            "`involves` needs at least one effect; a declaration without it is pure",
        ),
        DiagKind::UnknownAnnotation => {
            out.push_str("unknown annotation `@");
            out.push_str(own);
            out.push_str("`: the annotations are `@expect` and `@promote`");
        }
        DiagKind::PromoteNotOnMain => out.push_str(
            "`@promote` is allowed only on `main`: promotions are build settings of the program",
        ),
        DiagKind::ReservedWord { word, role } => {
            quoted(out, word.as_str());
            out.push_str(" is a reserved word; it cannot be ");
            out.push_str(role_phrase(role));
        }
        DiagKind::WrongCase { role, upper } => {
            quoted(out, own);
            out.push_str(": ");
            out.push_str(role_phrase(role));
            out.push_str(if upper {
                " has an upper name"
            } else {
                " has a lower name"
            });
        }
        DiagKind::PatternPathCase => {
            out.push_str("a value path in a pattern names an upper-case value")
        }
        DiagKind::NestingTooDeep { limit } => {
            out.push_str("nesting deeper than ");
            push_decimal(out, u64::from(limit));
            out.push_str(" levels");
        }
        DiagKind::RowOutsideSection => {
            quoted(out, own);
            out.push_str(" is not a setting (`name: value;`), a wiring (`name = value;`) or a section, and a row stands only inside a section");
        }
        DiagKind::LetInBranch => {
            out.push_str("a branch cannot declare a variable; write the branch as a block")
        }
        DiagKind::OutcomeArity { takes } => {
            out.push_str("this outcome takes ");
            out.push_str(match takes {
                OutcomeTakes::Subject => "one subject",
                OutcomeTakes::Duration => "one duration",
                OutcomeTakes::Pattern => "one pattern",
            });
        }
        DiagKind::EmptyGrid => out.push_str("a grid has at least one row"),
        DiagKind::GridCell { cell, row } => {
            quoted(out, slice(src, cell));
            out.push_str(" is not a grid cell: a cell is a gap, a name, a literal, a set or a parenthesized expression, with calls and fields; an expression with an operator is parenthesized (row: ");
            quoted(out, slice(src, row));
            out.push(')');
        }
        DiagKind::DuplicateTest => {
            out.push_str("a test block or scenario named ");
            quoted(out, own);
            out.push_str(" is already in this module");
        }
        DiagKind::PartAfterTimeline => {
            quoted(out, own);
            out.push_str(" is a part of the scenario; its parts come before its timeline");
        }
        DiagKind::NodeEnd => {
            out.push_str("expected `;` or a line break before ");
            quoted(out, own);
            out.push_str(": each node of a timeline ends with one");
        }
        DiagKind::PropertySpace => {
            out.push_str("`=` of a property has no space around it: `arrives=5`");
        }
        DiagKind::BadTime => {
            quoted(out, own);
            out.push_str(" is not a time: a time is milliseconds, a decimal integer without `_` up to `Int.MAX`, optionally followed by `.` and one to three digits, with nothing in between (`200`, `25.001`)");
        }
        DiagKind::UnknownNode { vector } => {
            quoted(out, own);
            out.push_str(if vector {
                " is vector notation (ch. 2), which only the specification's test vectors use; a scenario cannot use it"
            } else {
                " is not a node here: a timeline holds `at` nodes, an `at` node holds inputs then `expect`, and `expect` holds outputs"
            });
        }
        DiagKind::NodeShape { shape } => {
            quoted(out, own);
            out.push_str(shape_phrase(shape));
        }
        DiagKind::KdlKeyword => {
            quoted(out, own);
            out.push_str(" is a keyword of KDL; a timeline cannot use it as a name");
        }
        DiagKind::CommentChar { c } => {
            out.push_str("a comment in a timeline cannot contain ");
            push_code_point(out, c);
            out.push_str(if matches!(
                c,
                '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            ) {
                ", which KDL reads as a line break"
            } else {
                ", which KDL does not allow"
            });
        }
    }
}

fn shape_phrase(shape: Shape) -> &'static str {
    match shape {
        Shape::At => " takes one time and, in braces, at least one event: `at 200 { press K0 }`",
        Shape::Expect => {
            " comes last in an `at` node, once, and holds at least one output: `expect { kb A }`"
        }
        Shape::Key => " takes one input source: `press K0`",
        Shape::Step => " takes an encoder and `cw` or `ccw`: `step E0 cw`",
        Shape::Led => " takes a host LED and `on` or `off`: `led Caps on`",
        Shape::Report => " takes the names in the report, or none: `kb LShift A`, `kb`",
        Shape::Ind => " takes an indicator and `on` or `off`: `ind CapsInd on`",
        Shape::Bootloader => " takes a half, or nothing: `bootloader RightHalf`, `bootloader`",
        Shape::Bare => " takes no arguments and no children",
        Shape::Property => {
            " is a property, which only the vector notation of ch. 2 has; a scenario has none"
        }
    }
}

/// `U+` and the code point in at least four upper-case hex digits.
fn push_code_point(out: &mut String, c: char) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push_str("U+");
    let n = u32::from(c);
    let mut digits = 4;
    while digits < 8 && n >> (4 * digits) != 0 {
        digits += 1;
    }
    for i in (0..digits).rev() {
        out.push(char::from(HEX[((n >> (4 * i)) & 0xF) as usize]));
    }
}

fn push_found(out: &mut String, src: &str, found: Found) {
    out.push_str(", found ");
    match found.kind {
        TokenKind::UpperName | TokenKind::LowerName => quoted(out, slice(src, found.span)),
        k => k.describe(out),
    }
}

fn push_what(out: &mut String, what: What) {
    match what {
        What::Punct(p) => quoted(out, p.as_str()),
        What::Name(role) => out.push_str(role_phrase(role)),
        What::EndOf(part) => out.push_str(match part {
            Part::Expression => "the end of the expression",
            Part::Pattern => "the end of the pattern",
            Part::Type => "the end of the type",
        }),
        What::Choice(choice) => {
            let (yes, no) = choice.words();
            quoted(out, yes);
            out.push_str(" or ");
            quoted(out, no);
        }
        What::OverAfterChain => out.push_str("`over` after a layer chain"),
        What::NameAfterDot => out.push_str("a name after `.`"),
        What::Expression => out.push_str("an expression"),
        What::In => out.push_str("`in`"),
        What::ScopedAssign => out.push_str("`:=` or `|=` after a scoped place"),
        What::Declaration => out.push_str("a declaration"),
        What::EffectAfterComma => out.push_str("an effect after `,`"),
        What::FnTypeArrow => {
            out.push_str("`->` after the parameter types of a function type")
        }
        What::Label => out.push_str("a label"),
        What::LedState => out.push_str("`on`, `off` or `_`"),
        What::Outcome => out.push_str(
            "an outcome (`press`, `release`, `after`, `full`, `began`, `ended`, `led`, `suspend`, `resume`)",
        ),
        What::IntLiteral => out.push_str("an integer literal"),
        What::Assertion => out.push_str("`assert` (a test block holds assertions)"),
        What::AssertionOrScenario => out.push_str(
            "`assert` (a test block holds assertions; a timed scenario is a `scenario` block, Rule 11.21)",
        ),
        What::Node => out.push_str("a node"),
        What::NodeValue => out.push_str("an argument (a name or a time)"),
        What::Time => out.push_str("a time (milliseconds, such as `200` or `25.001`)"),
    }
}

fn role_phrase(role: NameRole) -> &'static str {
    match role {
        NameRole::Name => "a name",
        NameRole::Annotation => "an annotation",
        NameRole::BaseBlock => "a base block",
        NameRole::Behavior => "a behavior",
        NameRole::Board => "a board",
        NameRole::Connector => "a connector",
        NameRole::Constant => "a constant",
        NameRole::Encoder => "an encoder",
        NameRole::Function => "a function",
        NameRole::Half => "a half",
        NameRole::Hardware => "a hardware declaration",
        NameRole::HostLed => "a host LED",
        NameRole::Indicator => "an indicator",
        NameRole::Key => "a key",
        NameRole::Keymap => "a keymap",
        NameRole::Keyset => "a keyset",
        NameRole::Layer => "a layer",
        NameRole::LayerBlock => "a layer block",
        NameRole::LoopVariable => "a loop variable",
        NameRole::Mapping => "a mapping",
        NameRole::Module => "a module",
        NameRole::Parameter => "a parameter",
        NameRole::Pattern => "a pattern",
        NameRole::Resident => "a resident",
        NameRole::SharedState => "a shared state variable",
        NameRole::TestBlock => "a test block",
        NameRole::Scenario => "a scenario",
        NameRole::Type => "a type",
        NameRole::Variable => "a variable",
        NameRole::Variant => "a variant",
        NameRole::Warning => "a warning",
    }
}
