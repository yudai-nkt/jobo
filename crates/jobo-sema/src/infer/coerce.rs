//! Coercion sites (Rule 7.7). Types are decided first: a site checks an
//! expression whose type is determined with the coercion table. A type
//! that only sites constrain is decided last, and independently of the
//! order of the sites: it is the one wanted type that coerces to every
//! type wanted of it (the table is acyclic, so there is at most one
//! lowest).

use super::{Body, Ctx, Site};
use crate::types::{Ty, TyId};

/// Whether a value of type `from` may stand where `to` is required: the
/// table of Rule 7.7 applied one or more times, never inside a type.
/// `bootloader(…)` and `reset()` stand for a behavior.
pub(crate) fn coerces(cx: &mut Ctx, from: TyId, to: TyId) -> bool {
    let (from, to) = (cx.shallow(from), cx.shallow(to));
    if from == to {
        return true;
    }
    if let Ty::Option(inner) = *cx.types.get(to)
        && coerces(cx, from, inner)
    {
        return true;
    }
    let next = match cx.types.get(from) {
        Ty::HostKey | Ty::Modifier => Ty::KeyIntent,
        Ty::KeyIntent | Ty::ConsumerControl => Ty::Output,
        Ty::Output | Ty::Action => Ty::Behavior,
        _ => return false,
    };
    let next = cx.intern(next);
    coerces(cx, next, to)
}

pub(super) fn check_sites(cx: &mut Ctx, _body: &mut Body, mut sites: Vec<Site>) {
    loop {
        let mut progress = false;
        let mut waiting = Vec::new();
        for s in sites {
            if cx.has_var(s.ty) || cx.has_var(s.want) {
                waiting.push(s);
            } else {
                check(cx, s);
                progress = true;
            }
        }
        // Undetermined types that only sites constrain.
        if !progress {
            progress = decide_one(cx, &waiting);
        }
        sites = waiting;
        if sites.is_empty() {
            return;
        }
        if !progress {
            break;
        }
    }
    // What is left relates undetermined types to each other: they are
    // one type (no coercion is known to apply).
    for s in sites {
        if !cx.unify(s.want, s.ty) {
            cx.mismatch(s.span, s.want, s.ty);
        }
    }
}

fn check(cx: &mut Ctx, s: Site) {
    if cx.is_error(s.ty) || cx.is_error(s.want) || coerces(cx, s.ty, s.want) {
        return;
    }
    // `Set<Var>`-like types are settled by unification first.
    if cx.unify(s.want, s.ty) {
        return;
    }
    cx.mismatch(s.span, s.want, s.ty);
}

/// Decides one undetermined type that sites constrain; true if it did.
fn decide_one(cx: &mut Ctx, sites: &[Site]) -> bool {
    for s in sites {
        let v = cx.shallow(s.ty);
        if !matches!(cx.types.get(v), Ty::Var(_)) || cx.has_var(s.want) {
            continue;
        }
        let mine: Vec<Site> = sites
            .iter()
            .filter(|t| cx.shallow(t.ty) == v && !cx.has_var(t.want))
            .copied()
            .collect();
        let wants: Vec<(TyId, jobo_syntax::Span)> =
            mine.iter().map(|t| (cx.zonk(t.want), t.span)).collect();
        let mut lowest = None;
        for &(w, _) in &wants {
            if wants.iter().all(|&(other, _)| coerces(cx, w, other)) {
                lowest = Some(w);
                break;
            }
        }
        match lowest {
            Some(w) => {
                cx.unify(v, w);
            }
            None => {
                // No single type fits every site: say so at the first
                // that the first wanted type does not fit.
                let (first, _) = wants[0];
                cx.unify(v, first);
            }
        }
        return true;
    }
    // A site whose wanted type is undetermined and whose expression's is
    // known gives the wanted type (a `return` in a function without a
    // written result).
    for s in sites {
        if !cx.has_var(s.ty) && matches!(cx.types.get(cx.shallow(s.want)), Ty::Var(_)) {
            cx.unify(s.want, s.ty);
            return true;
        }
    }
    false
}
