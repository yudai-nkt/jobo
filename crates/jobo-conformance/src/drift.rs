//! The drift check between the specification's vectors and the suite
//! (design §6.4).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;

use crate::lists::{Allowlist, Pending, load_lists};
use crate::table::{Row, Run, Table};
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
    /// The specification has `spec` tables, the case `case` runs.
    RunsMismatch {
        id: SpecNum,
        spec: usize,
        case: usize,
    },
    /// Row `row` of run `run` (both from 0) differs; `None` where one side
    /// has no such row.
    RowsMismatch {
        id: SpecNum,
        run: usize,
        row: usize,
        spec: Option<Row>,
        case: Option<Row>,
    },
    /// A table the check cannot read, for a vector not on the allowlist.
    UnparseableNotAllowed {
        id: SpecNum,
        reason: String,
    },
    /// An allowlist entry for a vector that is missing, not dynamic, or
    /// whose table can be read.
    StaleAllowEntry(SpecNum),
}

impl Drift {
    fn id(&self) -> SpecNum {
        match self {
            Drift::MissingCase(id)
            | Drift::PendingButPresent(id)
            | Drift::PendingUnknown(id)
            | Drift::StaleAllowEntry(id) => *id,
            Drift::UnknownVector { id, .. }
            | Drift::KindMismatch { id, .. }
            | Drift::FollowsFromMismatch { id, .. }
            | Drift::RunsMismatch { id, .. }
            | Drift::RowsMismatch { id, .. }
            | Drift::UnparseableNotAllowed { id, .. } => *id,
        }
    }
}

fn list(nums: &[SpecNum]) -> String {
    nums.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn show_row(row: &Option<Row>) -> String {
    match row {
        None => "(no row)".into(),
        Some(r) => format!(
            "{} | {} | {}",
            r.t,
            r.input.as_deref().unwrap_or("—"),
            if r.outputs.is_empty() {
                "—".to_string()
            } else {
                r.outputs.join(", ")
            }
        ),
    }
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
            Drift::RunsMismatch { id, spec, case } => write!(
                f,
                "TV {id}: {spec} table(s) in the specification, {case} run(s) in the case"
            ),
            Drift::RowsMismatch {
                id,
                run,
                row,
                spec,
                case,
            } => write!(
                f,
                "TV {id}: run {} row {} is `{}` in the specification, `{}` in the case",
                run + 1,
                row + 1,
                show_row(spec),
                show_row(case)
            ),
            Drift::UnparseableNotAllowed { id, reason } => {
                write!(
                    f,
                    "TV {id}: table cannot be checked ({reason}) and is not on the allowlist"
                )
            }
            Drift::StaleAllowEntry(id) => write!(f, "TV {id}: allowlist entry is no longer needed"),
        }
    }
}

/// Compares the specification's vectors with the suite's cases and lists.
/// The result is sorted by vector number.
pub fn check(
    spec: &[SpecVector],
    cases: &[(String, Case)],
    pending: &Pending,
    allow: &Allowlist,
) -> Vec<Drift> {
    let by_id: HashMap<SpecNum, &SpecVector> = spec.iter().map(|v| (v.id, v)).collect();
    let case_ids: HashSet<SpecNum> = cases.iter().map(|(_, c)| c.id).collect();
    let pending_ids: HashSet<SpecNum> = pending.vectors.iter().copied().collect();
    let allowed: HashSet<SpecNum> = allow.entry.iter().map(|e| e.id).collect();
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
        if v.kind == Kind::Dynamic {
            compare_runs(
                v,
                case.runs.as_deref().unwrap_or(&[]),
                &allowed,
                &mut drifts,
            );
        }
    }
    for e in &allow.entry {
        let needed = matches!(by_id.get(&e.id), Some(v) if v.tables.iter().any(|t| matches!(t, Table::Unparseable(_))));
        if !needed {
            drifts.push(Drift::StaleAllowEntry(e.id));
        }
    }
    drifts.sort_by_key(Drift::id);
    drifts
}

/// Compares a dynamic vector's tables with a case's runs.
fn compare_runs(v: &SpecVector, runs: &[Run], allowed: &HashSet<SpecNum>, drifts: &mut Vec<Drift>) {
    let unparseable: Vec<&String> = v
        .tables
        .iter()
        .filter_map(|t| match t {
            Table::Unparseable(reason) => Some(reason),
            Table::Rows(_) => None,
        })
        .collect();
    if !unparseable.is_empty() {
        if !allowed.contains(&v.id) {
            let reason = unparseable
                .iter()
                .map(|r| r.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            drifts.push(Drift::UnparseableNotAllowed { id: v.id, reason });
        }
        return;
    }
    if v.tables.len() != runs.len() {
        drifts.push(Drift::RunsMismatch {
            id: v.id,
            spec: v.tables.len(),
            case: runs.len(),
        });
        return;
    }
    for (r, (table, run)) in v.tables.iter().zip(runs).enumerate() {
        let Table::Rows(spec_rows) = table else {
            continue;
        };
        for k in 0..spec_rows.len().max(run.rows.len()) {
            let (s, c) = (spec_rows.get(k), run.rows.get(k));
            if s != c {
                drifts.push(Drift::RowsMismatch {
                    id: v.id,
                    run: r,
                    row: k,
                    spec: s.cloned(),
                    case: c.cloned(),
                });
            }
        }
    }
}

/// Reads the specification and the suite, and checks them.
pub fn check_tree(spec_dir: &Path, conformance_dir: &Path) -> Result<Vec<Drift>, Error> {
    let spec = read_spec(spec_dir)?;
    let cases = load_cases(conformance_dir)?;
    let (pending, allow, _implemented) = load_lists(conformance_dir)?;
    Ok(check(&spec, &cases, &pending, &allow))
}
