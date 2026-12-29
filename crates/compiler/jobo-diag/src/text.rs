//! Helpers for rendering messages with `push_str` only: the compiler's
//! crates do not format (see `CLAUDE.md`, "Code size and the browser").

use crate::Span;

/// The text of `span` in `src`; nothing for a span outside it.
pub fn slice(src: &str, span: Span) -> &str {
    src.get(span.start as usize..span.end as usize)
        .unwrap_or("")
}

/// `text` in backquotes.
pub fn quoted(out: &mut String, text: &str) {
    out.push('`');
    out.push_str(text);
    out.push('`');
}

/// `n` in decimal.
pub fn push_decimal(out: &mut String, n: u64) {
    let mut digits = [0u8; 20];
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

/// `c` escaped as `{:?}` escapes a char, without the quotes: `"` is not
/// escaped there.
pub fn push_char_debug(out: &mut String, c: char) {
    if c == '"' {
        out.push('"');
    } else {
        out.extend(c.escape_debug());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn char_debug(c: char) -> String {
        let mut out = String::new();
        push_char_debug(&mut out, c);
        out
    }

    #[test]
    fn a_double_quote_is_not_escaped() {
        assert_eq!(char_debug('"'), "\"");
    }

    #[test]
    fn a_single_quote_is_escaped() {
        assert_eq!(char_debug('\''), "\\'");
    }

    #[test]
    fn decimals() {
        let mut out = String::new();
        push_decimal(&mut out, 0);
        out.push(' ');
        push_decimal(&mut out, 4294967295);
        assert_eq!(out, "0 4294967295");
    }
}
