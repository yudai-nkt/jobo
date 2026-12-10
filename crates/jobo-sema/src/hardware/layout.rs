//! Layouts (Rule 4.8): rows of key names and gaps, checked against the
//! keys the declaration's keyset has.

use jobo_syntax::Span;
use jobo_syntax::ast::{Cell, ExprKind, Name, Part, PartKind};

use crate::diag::{CellProblem, DiagKind, Diagnostic, PartName};
use crate::names::DeclId;
use crate::program::Program;

#[derive(Debug, Clone)]
pub(crate) struct Layout {
    pub name: Option<Name>,
    /// Each row's cells: a key, by index into the keyset's keys, or a gap.
    pub rows: Vec<Vec<Option<u32>>>,
    pub span: Span,
}

/// The layouts of the hardware or keyset declaration `decl`.
pub(crate) fn layouts(
    p: &Program,
    decl: DeclId,
    parts: &[Part],
    out: &mut Vec<Diagnostic>,
) -> Vec<Layout> {
    let keys: &[Name] = p
        .table
        .keysets
        .iter()
        .find(|k| k.decl == decl)
        .map(|k| k.keys.as_slice())
        .unwrap_or(&[]);
    let mut layouts: Vec<Layout> = Vec::new();
    for part in parts {
        let PartKind::Section {
            name,
            second,
            parts: rows,
        } = &part.kind
        else {
            continue;
        };
        if name.text != "layout" {
            continue;
        }
        let mut layout = Layout {
            name: second.clone(),
            rows: Vec::new(),
            span: part.span,
        };
        let mut seen: Vec<u32> = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let PartKind::Row(cells) = &row.kind else {
                out.push(Diagnostic::new(row.span, DiagKind::UnknownSetting));
                continue;
            };
            let row_no = r as u32 + 1;
            let mut out_row = Vec::new();
            for cell in cells {
                let (span, key) = match cell {
                    Cell::Gap(_) => {
                        out_row.push(None);
                        continue;
                    }
                    Cell::Expr(e) => match &e.kind {
                        ExprKind::Name(n) => (
                            e.span,
                            keys.iter().position(|k| k.text == n.text).map(|i| i as u32),
                        ),
                        _ => (e.span, None),
                    },
                };
                let problem = match key {
                    None => Some(CellProblem::NotAKey),
                    Some(k) if seen.contains(&k) => Some(CellProblem::Repeated),
                    Some(k) => {
                        seen.push(k);
                        None
                    }
                };
                if let Some(problem) = problem {
                    out.push(Diagnostic::new(
                        span,
                        DiagKind::LayoutCell {
                            row: row_no,
                            problem,
                        },
                    ));
                }
                out_row.push(key);
            }
            layout.rows.push(out_row);
        }
        layouts.push(layout);
    }
    // Names: one layout may go without; two may not share one.
    for (i, l) in layouts.iter().enumerate() {
        match &l.name {
            None if layouts.len() > 1 => out.push(Diagnostic::new(l.span, DiagKind::UnnamedLayout)),
            Some(n) => {
                if let Some(first) = layouts[..i]
                    .iter()
                    .filter_map(|e| e.name.as_ref())
                    .find(|e| e.text == n.text)
                {
                    out.push(Diagnostic::new(
                        n.span,
                        DiagKind::DuplicatePart {
                            first: first.span,
                            part: PartName::Layout,
                        },
                    ));
                }
            }
            None => {}
        }
    }
    // Every key appears in some layout, if there is one.
    if !layouts.is_empty() {
        for (k, key) in keys.iter().enumerate() {
            let present = layouts
                .iter()
                .any(|l| l.rows.iter().flatten().any(|c| *c == Some(k as u32)));
            if !present {
                out.push(Diagnostic::new(
                    key.span,
                    DiagKind::MissingFromLayouts {
                        key: key.text.clone(),
                    },
                ));
            }
        }
    }
    layouts
}

/// Physical keys, encoders and indicators share one set of names (Rule
/// 4.4): a name declared again is reported at the later declaration.
pub(crate) fn duplicate_names(p: &Program, decl: DeclId, out: &mut Vec<Diagnostic>) {
    let Some(keyset) = p.table.keysets.iter().find(|k| k.decl == decl) else {
        return;
    };
    let mut names: Vec<&Name> = keyset.members().collect();
    names.sort_by_key(|n| n.span.start);
    for (i, n) in names.iter().enumerate() {
        if let Some(first) = names[..i].iter().find(|e| e.text == n.text) {
            out.push(Diagnostic::new(
                n.span,
                DiagKind::DuplicatePart {
                    first: first.span,
                    part: PartName::Member,
                },
            ));
        }
    }
}
