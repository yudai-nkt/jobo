//! Semantic errors as English text, with `push_str` only.

use super::{DiagKind, Diagnostic, Immutable};
use crate::features::Feature;

pub(super) fn render(d: &Diagnostic, src: &str) -> String {
    let mut out = String::new();
    let own = src
        .get(d.span.start as usize..d.span.end as usize)
        .unwrap_or("");
    match d.kind {
        DiagKind::LeftOut { feature } => {
            out.push_str(feature_phrase(feature));
            out.push_str(" is not implemented yet (Rule 7.26)");
        }
        DiagKind::UnknownName => {
            quoted(&mut out, own);
            out.push_str(" is not declared or imported here");
        }
        DiagKind::UnknownModule => out.push_str("the standard library has no such module"),
        DiagKind::DuplicateName { .. } => {
            quoted(&mut out, own);
            out.push_str(" is already declared or imported in this module (Rule 10.5)");
        }
        DiagKind::ShadowsBuiltin => {
            quoted(&mut out, own);
            out.push_str(
                " is a built-in name of the language, which cannot be redeclared (Rule 10.14)",
            );
        }
        DiagKind::AmbiguousVariant => {
            quoted(&mut out, own);
            out.push_str(" is a variant of several types; qualify it with its type (Rule 7.17)");
        }
        DiagKind::Shadowing { .. } => {
            quoted(&mut out, own);
            out.push_str(" is already a parameter or local variable in scope (Rule 7.17)");
        }
        DiagKind::AssignToImmutable { what } => out.push_str(match what {
            Immutable::Let => "only a variable declared with `var` can be assigned (Rule 7.5)",
            Immutable::Parameter => "a parameter cannot be assigned (Rule 7.5)",
            Immutable::Declaration => {
                "only a local variable declared with `var` can be assigned (Rule 7.5)"
            }
        }),
        DiagKind::DuplicateEntry { .. } => {
            quoted(&mut out, own);
            out.push_str(" already has an entry in this keymap (Rule 7.17)");
        }
        DiagKind::RecursiveType => {
            quoted(&mut out, own);
            out.push_str(" contains itself; a value of it would have no bounded size (Rule 7.2)");
        }
        DiagKind::NotEnumerable => {
            quoted(&mut out, own);
            out.push_str(
                " is not an enumerable type, so it cannot be the element type of a set (Rule 7.11)",
            );
        }
        DiagKind::TypeArguments => {
            out.push_str("only `Set` and `Option` take a type argument, exactly one (Rule 7.1)")
        }
    }
    out
}

fn quoted(out: &mut String, text: &str) {
    out.push('`');
    out.push_str(text);
    out.push('`');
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
