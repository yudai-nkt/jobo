//! The drift check between the specification's vectors and the suite
//! (design §6.4).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;

use crate::lists::{Pending, load_lists};
use crate::{Case, Error, Kind, SpecNum, SpecVector, load_cases, read_spec};

/// One disagreement between the specification and the suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drift {
    /// A vector with neither a case nor a pending entry.
    MissingCase(SpecNum),
    /// A case for a vector the specification does not have.
    UnknownVector {
        path: String,
        id: SpecNum,
    },
    /// A vector both pending and with a case.
    PendingButPresent(SpecNum),
    /// A pending entry for a vector the specification does not have.
    PendingUnknown(SpecNum),
    KindMismatch {
        id: SpecNum,
        spec: Kind,
        case: Kind,
    },
    FollowsFromMismatch {
        id: SpecNum,
        spec: Vec<SpecNum>,
        case: Vec<SpecNum>,
    },
    /// A dynamic vector with a case and no timeline, whose case does not
    /// say that the vector states its outputs in words.
    NoTimeline(SpecNum),
    /// A case that says its vector states its outputs in words, for a
    /// vector with a timeline.
    TimelineInSpec(SpecNum),
}

impl Drift {
    fn id(&self) -> SpecNum {
        match self {
            Drift::MissingCase(id)
            | Drift::PendingButPresent(id)
            | Drift::PendingUnknown(id)
            | Drift::NoTimeline(id)
            | Drift::TimelineInSpec(id) => *id,
            Drift::UnknownVector { id, .. }
            | Drift::KindMismatch { id, .. }
            | Drift::FollowsFromMismatch { id, .. } => *id,
        }
    }
}

fn list(nums: &[SpecNum]) -> String {
    nums.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

impl fmt::Display for Drift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Drift::MissingCase(id) => write!(f, "TV {id}: no case file and not pending"),
            Drift::UnknownVector { path, id } => write!(
                f,
                "TV {id}: {path} names a vector the specification does not have"
            ),
            Drift::PendingButPresent(id) => write!(f, "TV {id}: pending, but its case file exists"),
            Drift::PendingUnknown(id) => write!(
                f,
                "TV {id}: pending, but the specification does not have it"
            ),
            Drift::KindMismatch { id, spec, case } => write!(
                f,
                "TV {id}: kind is {spec:?} in the specification, {case:?} in the case"
            ),
            Drift::FollowsFromMismatch { id, spec, case } => {
                write!(
                    f,
                    "TV {id}: follows from [{}] in the specification, [{}] in the case",
                    list(spec),
                    list(case)
                )
            }
            Drift::NoTimeline(id) => write!(
                f,
                "TV {id}: no timeline in the specification, and the case does not say \
                 `outputs_in_words`"
            ),
            Drift::TimelineInSpec(id) => write!(
                f,
                "TV {id}: the case says `outputs_in_words`, but the specification gives a timeline"
            ),
        }
    }
}

/// Compares the specification's vectors with the suite's cases and lists.
/// The result is sorted by vector number.
pub fn check(spec: &[SpecVector], cases: &[(String, Case)], pending: &Pending) -> Vec<Drift> {
    let by_id: HashMap<SpecNum, &SpecVector> = spec.iter().map(|v| (v.id, v)).collect();
    let case_ids: HashSet<SpecNum> = cases.iter().map(|(_, c)| c.id).collect();
    let pending_ids: HashSet<SpecNum> = pending.vectors.iter().copied().collect();
    let mut drifts = Vec::new();

    for v in spec {
        if !case_ids.contains(&v.id) && !pending_ids.contains(&v.id) {
            drifts.push(Drift::MissingCase(v.id));
        }
    }
    for &id in &pending.vectors {
        if !by_id.contains_key(&id) {
            drifts.push(Drift::PendingUnknown(id));
        } else if case_ids.contains(&id) {
            drifts.push(Drift::PendingButPresent(id));
        }
    }
    for (path, case) in cases {
        let Some(v) = by_id.get(&case.id) else {
            drifts.push(Drift::UnknownVector {
                path: path.clone(),
                id: case.id,
            });
            continue;
        };
        if v.kind != case.kind {
            drifts.push(Drift::KindMismatch {
                id: v.id,
                spec: v.kind,
                case: case.kind,
            });
        }
        if v.follows_from != case.follows_from {
            drifts.push(Drift::FollowsFromMismatch {
                id: v.id,
                spec: v.follows_from.clone(),
                case: case.follows_from.clone(),
            });
        }
        if v.kind == Kind::Dynamic && case.kind == Kind::Dynamic {
            match (v.timelines.is_empty(), case.outputs_in_words) {
                (true, false) => drifts.push(Drift::NoTimeline(v.id)),
                (false, true) => drifts.push(Drift::TimelineInSpec(v.id)),
                _ => {}
            }
        }
    }
    drifts.sort_by_key(Drift::id);
    drifts
}

/// Reads the specification and the suite, and checks them.
pub fn check_tree(spec_dir: &Path, conformance_dir: &Path) -> Result<Vec<Drift>, Error> {
    let spec = read_spec(spec_dir)?;
    let cases = load_cases(conformance_dir)?;
    let (pending, _implemented) = load_lists(conformance_dir)?;
    Ok(check(&spec, &cases, &pending))
}
