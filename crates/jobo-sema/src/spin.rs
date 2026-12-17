//! A loop not bounded at compile time cannot go round with no time
//! passing (Rule 5.17, #101): the IR finds the constructions whose
//! arguments make one spin, and this reports them.

use jobo_ir as ir;
use jobo_syntax::Span;

use crate::diag::{DiagKind, Diagnostic};
use crate::units::UnitId;

/// Reports each construction of a behavior whose loop can spin, at its
/// place, or at `fallback` for a place in a library or a value in a
/// constant, each span once. Whether there is none.
pub(crate) fn check(
    p: &ir::Program,
    sites: &[(Option<UnitId>, Span)],
    fallback: Span,
    out: &mut Vec<Diagnostic>,
) -> bool {
    let mut spans: Vec<Span> = Vec::new();
    for spin in ir::spinning(p) {
        let span = match spin {
            ir::Spin::Site(site) => match sites.get(site as usize) {
                Some((None, span)) => *span,
                // A place in a library, which is trusted (Rule 9.1).
                _ => fallback,
            },
            ir::Spin::Constant => fallback,
        };
        if !spans.contains(&span) {
            spans.push(span);
        }
    }
    for span in &spans {
        out.push(Diagnostic::new(*span, DiagKind::ZeroTimeoutLoop));
    }
    spans.is_empty()
}
