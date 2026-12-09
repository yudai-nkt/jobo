//! Semantic errors as English text, with `push_str` only.

use super::Diagnostic;

pub(super) fn render(d: &Diagnostic, _src: &str) -> String {
    match d.kind {}
}
