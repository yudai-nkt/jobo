//! Semantic errors as English text, with `push_str` only.

use super::{DiagKind, Diagnostic};
use crate::features::Feature;

pub(super) fn render(d: &Diagnostic, _src: &str) -> String {
    let mut out = String::new();
    match d.kind {
        DiagKind::LeftOut { feature } => {
            out.push_str(feature_phrase(feature));
            out.push_str(" is not implemented yet (Rule 7.26)");
        }
    }
    out
}

fn feature_phrase(f: Feature) -> &'static str {
    match f {
        Feature::State => "shared state (`state`, Rule 3.6)",
        Feature::Resident => "a resident behavior (Rule 3.10)",
        Feature::LayerBlock => "a layer block (Rule 8.6)",
        Feature::LayerChain => "a layer chain (Rule 8.7)",
        Feature::ScopedAdd => "a scoped add (Rule 8.8)",
        Feature::Mapping => "an output mapping (Rule 5.16)",
        Feature::Defer => "deferring (Rules 5.6, 5.7, 5.13)",
        Feature::Become => "`become` (Rule 5.10)",
        Feature::Tap => "`tap` (Rule 5.11)",
        Feature::TestBlock => "a test block (Rule 6.12)",
        Feature::AnonymousFunction => "an anonymous function (Rule 7.13)",
        Feature::FunctionType => "a function type (Rule 7.13)",
        Feature::Export => "`export` (Rule 10.4)",
        Feature::UserImport => "importing a module outside the standard library (Rule 10.3)",
        Feature::StdLibrary => "this part of the standard library",
        Feature::Annotation => "an annotation (Rule 7.25)",
        Feature::KeysetExtension => "a keyset extension (Rule 10.7)",
        Feature::SplitHalves => "a split keyboard (Rule 4.10)",
        Feature::RoundRobin => "a round-robin matrix (Rule 4.7)",
    }
}
