//! Diagnostics as English text. Written with `push_str` only: the
//! compiler's core does not format (see `CLAUDE.md`, "Code size and the
//! browser").

use super::{DiagKind, Diagnostic, Found, LiteralMax, NameRole, OutcomeTakes, Part, What};
use crate::{Span, TokenKind};

pub(super) fn render(d: &Diagnostic, src: &str) -> String {
    let mut out = String::new();
    let own = slice(src, d.span);
    match d.kind {
        DiagKind::UnexpectedChar { c } => {
            out.push_str("unexpected character '");
            // As `{:?}` of a char: `"` is not escaped there.
            if c == '"' {
                out.push('"');
            } else {
                out.extend(c.escape_debug());
            }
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
            quoted(&mut out, own);
            out.push_str(" is not a literal; a duration ends with `us`, `ms` or `s`");
        }
        DiagKind::LiteralTooLarge { max } => {
            quoted(&mut out, own);
            out.push_str(match max {
                LiteralMax::Int => " exceeds `Int.MAX`",
                LiteralMax::Duration => " exceeds `Duration.MAX`",
            });
        }
        DiagKind::InvalidUtf8 => out.push_str("the file is not UTF-8 text"),
        DiagKind::Expected { what, found } => {
            out.push_str("expected ");
            push_what(&mut out, what);
            push_found(&mut out, src, found);
        }
        DiagKind::MissingSemicolon { found, after_item } => {
            out.push_str(if after_item {
                "expected `;` after this item"
            } else {
                "expected `;`"
            });
            push_found(&mut out, src, found);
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
            quoted(&mut out, word.as_str());
            out.push_str(" is a reserved word; it cannot be ");
            out.push_str(role_phrase(role));
        }
        DiagKind::WrongCase { role, upper } => {
            quoted(&mut out, own);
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
            push_decimal(&mut out, limit);
            out.push_str(" levels");
        }
        DiagKind::RowOutsideSection => {
            quoted(&mut out, own);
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
            quoted(&mut out, slice(src, cell));
            out.push_str(" is not a grid cell: a cell is a gap, a name, a literal, a set or a parenthesized expression, with calls and fields; an expression with an operator is parenthesized (row: ");
            quoted(&mut out, slice(src, row));
            out.push(')');
        }
        DiagKind::DuplicateTest => {
            out.push_str("a test block named ");
            quoted(&mut out, own);
            out.push_str(" is already in this module");
        }
    }
    out
}

/// The text of `span` in `src`, or nothing if it is not there.
fn slice(src: &str, span: Span) -> &str {
    src.get(span.start as usize..span.end as usize)
        .unwrap_or("")
}

/// `text` in backquotes.
fn quoted(out: &mut String, text: &str) {
    out.push('`');
    out.push_str(text);
    out.push('`');
}

fn push_decimal(out: &mut String, n: u32) {
    let mut digits = [0u8; 10];
    let mut i = digits.len();
    let mut n = n;
    loop {
        i -= 1;
        digits[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    for &d in &digits[i..] {
        out.push(char::from(d));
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
        What::TestLine => out.push_str(
            "a test line (a duration, `assert`, `keyset`, `keymap` or `deferral_capacity`)",
        ),
        What::TestInput => out.push_str(
            "an input (`press`, `release`, `step`, `led`, `suspend`, `resume`) or `expect`",
        ),
        What::TestOutput => {
            out.push_str("an output (`kb{…}`, `cc{…}`, `ind(…)`, `bootloader`, `reset`)")
        }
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
        NameRole::Type => "a type",
        NameRole::Variable => "a variable",
        NameRole::Variant => "a variant",
        NameRole::Warning => "a warning",
    }
}

#[cfg(test)]
mod tests {
    use super::push_decimal;

    #[test]
    fn decimal() {
        for (n, s) in [(0, "0"), (7, "7"), (256, "256"), (u32::MAX, "4294967295")] {
            let mut out = String::new();
            push_decimal(&mut out, n);
            assert_eq!(out, s);
        }
    }
}
