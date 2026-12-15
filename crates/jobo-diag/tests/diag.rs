//! The diagnostic envelope and its helpers: spans, lines and columns,
//! and the text helpers every phase's renderer uses.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_diag::text::{push_decimal, quoted, slice};
use jobo_diag::{Diagnostic, Kind, LineIndex, Severity, Span};

#[test]
fn lines_and_columns() {
    let index = LineIndex::new("ab\ncd\n");
    assert_eq!(index.line_col(0), (1, 1));
    assert_eq!(index.line_col(1), (1, 2));
    // The line break belongs to its line; the next line starts after it.
    assert_eq!(index.line_col(2), (1, 3));
    assert_eq!(index.line_col(3), (2, 1));
    // The end of the file, after the last break, is a line of its own.
    assert_eq!(index.line_col(6), (3, 1));
}

#[test]
fn an_offset_past_the_end_is_the_end() {
    let index = LineIndex::new("ab");
    assert_eq!(index.line_col(2), (1, 3));
    assert_eq!(index.line_col(100), (1, 3));
    assert_eq!(LineIndex::new("").line_col(0), (1, 1));
}

#[test]
fn a_column_counts_characters_not_bytes() {
    // Each of these characters is three bytes in UTF-8.
    let src = "あい\nう";
    let index = LineIndex::new(src);
    assert_eq!(index.line_col(src.find('い').unwrap() as u32), (1, 2));
    assert_eq!(index.line_col(src.find('う').unwrap() as u32), (2, 1));
}

#[test]
fn a_carriage_return_and_line_feed_is_one_break() {
    let src = "a\r\nb";
    let index = LineIndex::new(src);
    assert_eq!(index.line_col(src.find('b').unwrap() as u32), (2, 1));
}

#[test]
fn an_offset_inside_a_character_does_not_panic() {
    // Spans from the lexer fall on character boundaries; one that does
    // not still gives a position on its line.
    let (line, _) = LineIndex::new("あ").line_col(1);
    assert_eq!(line, 1);
}

#[test]
fn spans() {
    let a = Span::new(2, 5);
    let b = Span::new(4, 9);
    assert_eq!(a.to(b), Span::new(2, 9));
    assert_eq!(b.to(a), Span::new(2, 9));
    assert_eq!(a.end_point(), Span::new(5, 5));
}

#[test]
fn text_helpers() {
    assert_eq!(slice("hello", Span::new(1, 3)), "el");
    // A span outside the text quotes nothing.
    assert_eq!(slice("hello", Span::new(3, 10)), "");
    let mut out = String::new();
    quoted(&mut out, "K0");
    out.push(' ');
    push_decimal(&mut out, u64::MAX);
    assert_eq!(out, "`K0` 18446744073709551615");
}

/// A phase's diagnostic kind, as the envelope sees it.
struct Fake {
    warning: bool,
    related: Option<Span>,
}

impl Kind for Fake {
    fn code(&self) -> &'static str {
        "fake_code"
    }
    fn severity(&self) -> Severity {
        if self.warning {
            Severity::Warning
        } else {
            Severity::Error
        }
    }
    fn render(&self, src: &str, span: Span, out: &mut String) {
        quoted(out, slice(src, span));
        out.push_str(" is fake");
    }
    fn related(&self) -> Option<Span> {
        self.related
    }
}

#[test]
fn the_envelope_passes_the_kind_through() {
    let d = Diagnostic::new(
        Span::new(0, 2),
        Fake {
            warning: true,
            related: Some(Span::new(3, 4)),
        },
    );
    assert_eq!(d.code(), "fake_code");
    assert_eq!(d.severity(), Severity::Warning);
    assert_eq!(d.severity().as_str(), "warning");
    assert_eq!(d.related(), Some(Span::new(3, 4)));
    assert_eq!(d.render("K0 x"), "`K0` is fake");
    let e = Diagnostic::new(
        Span::new(0, 0),
        Fake {
            warning: false,
            related: None,
        },
    );
    assert_eq!(e.severity().as_str(), "error");
    assert_eq!(e.related(), None);
}
