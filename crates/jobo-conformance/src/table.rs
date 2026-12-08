//! The tables of dynamic test vectors (ch. 2, "Tables").

use serde::{Deserialize, Serialize};

/// One row of a dynamic test vector: a timestamp in milliseconds, the
/// input event (none for a timer or a moment of interest), and the output
/// events, in the notation of a test-block line (Rule 11.21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub t: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<String>,
}

/// One run of a dynamic case: its rows, in time order. A vector with
/// several tables has one run per table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    #[serde(default)]
    pub rows: Vec<Row>,
}

/// A dynamic vector's table, or why it cannot be read as rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Table {
    Rows(Vec<Row>),
    Unparseable(String),
}

const NONE: &str = "—";

/// Parses a table; `lines` are its lines, header first, then the
/// alignment row, then the rows.
pub fn parse_table(lines: &[&str]) -> Table {
    let Some(header) = lines.first() else {
        return Table::Unparseable("empty table".into());
    };
    let columns: Vec<String> = cells(header).iter().map(|c| c.to_lowercase()).collect();
    let known = columns.len() == 3
        && columns[0] == "t (ms)"
        && columns[1] == "input"
        && (columns[2] == "expected output" || columns[2] == "committed output");
    if !known {
        return Table::Unparseable(format!("columns: {}", columns.join(" | ")));
    }

    let raw: Vec<Vec<String>> = lines
        .iter()
        .skip(2)
        .map(|l| cells(l).iter().map(|c| normalize_cell(c)).collect())
        .collect();
    if raw.len() == 1 && raw[0].iter().all(|c| c == NONE) {
        return Table::Rows(vec![]);
    }

    let mut rows = Vec::new();
    for r in raw {
        if r.len() != 3 {
            return Table::Unparseable(format!("a row with {} cells", r.len()));
        }
        if !is_decimal(&r[0]) {
            return Table::Unparseable(format!("time {:?}", r[0]));
        }
        let input = if r[1].is_empty() || r[1] == NONE {
            None
        } else {
            Some(r[1].clone())
        };
        let outputs = if r[2].is_empty() || r[2] == NONE {
            vec![]
        } else {
            split_outputs(&r[2])
        };
        if let Some(i) = &input
            && !is_input_event(i)
        {
            return Table::Unparseable(format!("input {i:?}"));
        }
        if let Some(o) = outputs.iter().find(|o| !is_output_event(o)) {
            return Table::Unparseable(format!("output {o:?}"));
        }
        rows.push(Row {
            t: r[0].clone(),
            input,
            outputs,
        });
    }
    Table::Rows(rows)
}

/// The cells of a table line, untrimmed of inner content but without the
/// outer pipes.
fn cells(line: &str) -> Vec<String> {
    let inner = line.trim();
    let inner = inner.strip_prefix('|').unwrap_or(inner);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

/// `press K0`, `release K0`, `step(E0, cw)`, `led(Caps, on)`, `suspend`:
/// a name with an optional argument list, and an optional second name.
fn is_input_event(s: &str) -> bool {
    if !s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return false;
    }
    let rest = skip_name(s);
    let rest = skip_group(rest, '(', ')').unwrap_or(rest);
    match rest.strip_prefix(' ') {
        None => rest.is_empty(),
        Some(second) => !second.is_empty() && skip_name(second).is_empty(),
    }
}

/// `kb{LShift, A}`, `cc{}`, `ind(CapsInd, on)`, `bootloader`, `reset`,
/// optionally followed by ` at <t>`: a name with an optional `{…}` or
/// `(…)` group.
fn is_output_event(s: &str) -> bool {
    let (event, at) = match s.split_once(" at ") {
        Some((e, t)) => (e, Some(t)),
        None => (s, None),
    };
    if !event.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return false;
    }
    let rest = skip_name(event);
    let rest = skip_group(rest, '{', '}')
        .or_else(|| skip_group(rest, '(', ')'))
        .unwrap_or(rest);
    rest.is_empty() && at.is_none_or(is_decimal)
}

/// Skips a name of letters, digits, `_` and `.`.
fn skip_name(s: &str) -> &str {
    s.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

/// Skips a balanced group opened by `open` at the start of `s`; `None` if
/// `s` does not start with one.
fn skip_group(s: &str, open: char, close: char) -> Option<&str> {
    if !s.starts_with(open) {
        return None;
    }
    let mut depth = 0;
    for (k, c) in s.char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(&s[k + c.len_utf8()..]);
            }
        }
    }
    None
}

fn is_decimal(s: &str) -> bool {
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (s, None),
    };
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    digits(whole) && frac.is_none_or(digits)
}

/// Removes backticks and explanations in parentheses (a group that starts
/// the cell or follows whitespace), and collapses whitespace. A group right
/// after a name, as in `step(E0, cw)`, is syntax and stays.
pub fn normalize_cell(cell: &str) -> String {
    let chars: Vec<char> = cell.chars().filter(|&c| c != '`').collect();
    let mut out = String::new();
    let mut k = 0;
    while k < chars.len() {
        let c = chars[k];
        let explanation = c == '(' && (k == 0 || chars[k - 1].is_whitespace());
        if explanation {
            let mut depth = 0;
            while k < chars.len() {
                match chars[k] {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                k += 1;
                if depth == 0 {
                    break;
                }
            }
            continue;
        }
        out.push(c);
        k += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits an output cell on the commas outside `{}` and `()`.
pub fn split_outputs(cell: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for c in cell.chars() {
        match c {
            '{' | '(' => depth += 1,
            '}' | ')' => depth -= 1,
            _ => {}
        }
        if c == ',' && depth == 0 {
            parts.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(c);
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SpecNum, SpecVector, read_spec};
    use std::path::PathBuf;

    fn spec_vector(id: &str) -> SpecVector {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec");
        let id: SpecNum = id.parse().unwrap();
        read_spec(&dir)
            .unwrap()
            .into_iter()
            .find(|v| v.id == id)
            .unwrap()
    }

    fn rows_of(id: &str) -> Vec<Row> {
        match spec_vector(id).tables.into_iter().next() {
            Some(Table::Rows(rows)) => rows,
            other => panic!("TV {id}: {other:?}"),
        }
    }

    fn first_table(id: &str) -> Table {
        spec_vector(id).tables.into_iter().next().unwrap()
    }

    fn one_row(input: &str, output: &str) -> Table {
        let row = format!("| 0 | {input} | {output} |");
        parse_table(&[
            "| t (ms) | input | expected output |",
            "|---:|---|---|",
            &row,
        ])
    }

    #[test]
    fn tv_5_6_rows() {
        let rows = rows_of("5.6");
        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows[0],
            Row {
                t: "0".into(),
                input: Some("press K0".into()),
                outputs: vec![]
            }
        );
        assert_eq!(
            rows[2].outputs,
            ["kb{LShift}", "kb{LShift, B}", "kb{LShift}"]
        );
    }

    #[test]
    fn syntax_parentheses_stay() {
        assert_eq!(normalize_cell(" step(E0, cw) "), "step(E0, cw)");
        assert_eq!(normalize_cell("led(Caps, on)"), "led(Caps, on)");
        assert_eq!(
            split_outputs("ind(CapsInd, on), bootloader(RightHalf)"),
            ["ind(CapsInd, on)", "bootloader(RightHalf)"]
        );
    }

    #[test]
    fn explanations_are_removed() {
        assert_eq!(normalize_cell("— (deferred by K0)"), "—");
        assert_eq!(normalize_cell("(timer)"), "");
        assert_eq!(normalize_cell("release K1 (made up)"), "release K1");
    }

    #[test]
    fn timer_row_has_no_input() {
        assert!(rows_of("5.11").iter().any(|r| r.input.is_none()));
    }

    #[test]
    fn extra_columns_are_unparseable() {
        assert!(matches!(first_table("4.28"), Table::Unparseable(_)));
    }

    #[test]
    fn time_ranges_are_unparseable() {
        assert!(matches!(first_table("9.6"), Table::Unparseable(_)));
    }

    #[test]
    fn fractional_times_parse() {
        let t = parse_table(&[
            "| t (ms) | input | expected output |",
            "|---:|---|---|",
            "| 50.5 | press K0 | — |",
        ]);
        assert!(matches!(t, Table::Rows(ref r) if r[0].t == "50.5"));
    }

    #[test]
    fn empty_run_table() {
        let t = parse_table(&[
            "| t (ms) | input | expected output |",
            "|---:|---|---|",
            "| — | — | — |",
        ]);
        assert_eq!(t, Table::Rows(vec![]));
    }

    #[test]
    fn words_in_outputs_are_unparseable() {
        // TV 4.30: "kb{A}, kb{}; again every 0.5 ms"
        assert!(matches!(first_table("4.30"), Table::Unparseable(_)));
        assert!(matches!(
            one_row("press K0", "kb{A}, then nothing"),
            Table::Unparseable(_)
        ));
        assert!(matches!(
            one_row("K0 goes down", "—"),
            Table::Unparseable(_)
        ));
    }

    #[test]
    fn event_shapes_parse() {
        assert!(matches!(
            one_row("step(E0, cw)", "cc{VolumeUp}, cc{}"),
            Table::Rows(_)
        ));
        assert!(matches!(
            one_row("led(Caps, on)", "ind(CapsInd, on)"),
            Table::Rows(_)
        ));
        assert!(matches!(
            one_row("suspend", "bootloader(RightHalf), reset"),
            Table::Rows(_)
        ));
        assert!(matches!(
            one_row("press K0", "kb{A} at 198"),
            Table::Rows(_)
        ));
    }
}
