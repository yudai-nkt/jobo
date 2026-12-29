//! The drift check between the standard library's source in ch. 9 and
//! the implementation's copy in `std/` (Rule 9.1, #29).
//!
//! A module's source is the blocks of ch. 9 marked with it
//! (```` ```std.tap_hold ````), joined by a blank line. The modules `us`
//! and `jis` are rendered from Rule 9.3's tables, with the constant names
//! of ch. 11's appendix. A file of `std/` is its module's source after a
//! header of `//` lines and one blank line.
//!
//! Rule 9.3 declares the constants named like host keys with
//! `@expect(shadowed_builtin)`. The rendering leaves the attribute out,
//! as `std/` does, while `@expect` is left out of the implementation
//! (Rule 7.26); it is added on both sides when `@expect` comes.

use std::fmt;
use std::fs;
use std::path::Path;

use crate::Error;

/// One disagreement between ch. 9 and `std/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StdDrift {
    /// ch. 9 has the module, `std/` has no file for it.
    MissingFile { module: String },
    /// `std/` has a file for a module ch. 9 does not have.
    ExtraFile { module: String },
    /// The first line that differs, numbered as in the file; `None` where
    /// one side has no such line.
    Differs {
        module: String,
        line: usize,
        spec: Option<String>,
        std: Option<String>,
    },
}

impl fmt::Display for StdDrift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StdDrift::MissingFile { module } => {
                write!(f, "std/{module}.jobo: missing, ch. 9 has the module")
            }
            StdDrift::ExtraFile { module } => {
                write!(f, "std/{module}.jobo: ch. 9 has no such module")
            }
            StdDrift::Differs {
                module,
                line,
                spec,
                std,
            } => write!(
                f,
                "std/{module}.jobo: line {line} is `{}`, ch. 9 has `{}`",
                std.as_deref().unwrap_or("(no line)"),
                spec.as_deref().unwrap_or("(no line)")
            ),
        }
    }
}

/// The host-layout modules and the line of ch. 9 their table follows.
const LAYOUTS: [(&str, &str); 2] = [("us", "US host layout"), ("jis", "JIS host layout")];

/// Every module's expected text, by module name (`tap_hold`, `us`, …),
/// in the order the modules first appear.
pub fn expected_modules(ch9: &str, ch11: &str) -> Result<Vec<(String, String)>, Error> {
    let mut modules: Vec<(String, Vec<String>)> = Vec::new();
    let lines: Vec<&str> = ch9.lines().collect();
    let mut k = 0;
    while k < lines.len() {
        let Some(tag) = lines[k].strip_prefix("```") else {
            k += 1;
            continue;
        };
        let start = k + 1;
        let mut end = start;
        while end < lines.len() && !lines[end].starts_with("```") {
            end += 1;
        }
        if let Some(module) = tag.trim().strip_prefix("std.") {
            let block = lines[start..end.min(lines.len())].join("\n");
            match modules.iter_mut().find(|(m, _)| m == module) {
                Some((_, blocks)) => blocks.push(block),
                None => modules.push((module.to_string(), vec![block])),
            }
        }
        k = end + 1;
    }
    let mut out: Vec<(String, String)> = modules
        .into_iter()
        .map(|(m, blocks)| (m, blocks.join("\n\n") + "\n"))
        .collect();
    let names = appendix_names(ch11)?;
    for (module, heading) in LAYOUTS {
        let rows = table_after(ch9, heading)
            .ok_or_else(|| Error::new(format!("ch. 9: no table after `{heading}`")))?;
        let mut text = String::new();
        for row in rows {
            for cell in row.chunks(4) {
                let [ch, key, shift, ..] = cell else { continue };
                if ch.is_empty() {
                    continue;
                }
                let name = names
                    .iter()
                    .find(|(c, _)| c == ch)
                    .map(|(_, n)| n)
                    .ok_or_else(|| {
                        Error::new(format!("ch. 11's appendix has no name for `{ch}`"))
                    })?;
                let value = match shift.as_str() {
                    "yes" => format!("LShift + HostKey.{key}"),
                    "no" => format!("intent(HostKey.{key}, suppress: #{{LShift, RShift}})"),
                    other => {
                        return Err(Error::new(format!(
                            "ch. 9, {heading}: Shift is `{other}` for `{ch}`"
                        )));
                    }
                };
                text.push_str(&format!(
                    "export const {name}: KeyIntent = {value};  // {ch}\n"
                ));
            }
        }
        out.push((module.to_string(), text));
    }
    Ok(out)
}

/// Pairs of (character, constant name) from ch. 11's appendix.
fn appendix_names(ch11: &str) -> Result<Vec<(String, String)>, Error> {
    let rows = table_after(ch11, "## Appendix: host-layout constant names")
        .ok_or_else(|| Error::new("ch. 11: no table of host-layout constant names"))?;
    let mut names = Vec::new();
    for row in rows {
        for pair in row.chunks(3) {
            let [ch, name, ..] = pair else { continue };
            if !ch.is_empty() {
                names.push((ch.clone(), name.clone()));
            }
        }
    }
    Ok(names)
}

/// The body rows of the first table after the line that starts with
/// `heading`, each cell read by [`cell`].
fn table_after(text: &str, heading: &str) -> Option<Vec<Vec<String>>> {
    let mut lines = text.lines().skip_while(|l| !l.starts_with(heading));
    lines.next()?;
    let table: Vec<&str> = lines
        .skip_while(|l| !l.starts_with('|'))
        .take_while(|l| l.starts_with('|'))
        .collect();
    Some(
        table
            .iter()
            .skip(2)
            .map(|l| cells(l).iter().map(|c| cell(c)).collect())
            .collect(),
    )
}

/// The cells of a table row, split at pipes that are not escaped.
fn cells(row: &str) -> Vec<String> {
    let inner = row.trim().trim_start_matches('|');
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut out = vec![String::new()];
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                out.last_mut().expect("one cell").push('|');
            }
            '|' => out.push(String::new()),
            _ => out.last_mut().expect("one cell").push(c),
        }
    }
    out
}

/// A cell's text: the first code span (`` ` `` or ``` `` ` `` ```), or
/// the trimmed text when there is none.
fn cell(raw: &str) -> String {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix("`` ")
        && let Some(end) = rest.find(" ``")
    {
        return rest[..end].to_string();
    }
    if let Some(rest) = s.strip_prefix('`')
        && let Some(end) = rest.find('`')
    {
        return rest[..end].to_string();
    }
    s.to_string()
}

/// Compares the expected modules with the files of `std/`, given as
/// (module name, file text). The result follows the expected modules'
/// order, then the extra files'.
pub fn check(expected: &[(String, String)], files: &[(String, String)]) -> Vec<StdDrift> {
    let mut drifts = Vec::new();
    for (module, text) in expected {
        let Some((_, file)) = files.iter().find(|(m, _)| m == module) else {
            drifts.push(StdDrift::MissingFile {
                module: module.clone(),
            });
            continue;
        };
        let file_lines: Vec<&str> = file.lines().collect();
        let header = file_lines
            .iter()
            .take_while(|l| l.starts_with("//"))
            .count();
        let header = header + usize::from(file_lines.get(header) == Some(&""));
        let body = &file_lines[header..];
        let spec: Vec<&str> = text.lines().collect();
        if let Some(k) = (0..spec.len().max(body.len())).find(|&k| spec.get(k) != body.get(k)) {
            drifts.push(StdDrift::Differs {
                module: module.clone(),
                line: header + k + 1,
                spec: spec.get(k).map(|s| s.to_string()),
                std: body.get(k).map(|s| s.to_string()),
            });
        }
    }
    for (module, _) in files {
        if !expected.iter().any(|(m, _)| m == module) {
            drifts.push(StdDrift::ExtraFile {
                module: module.clone(),
            });
        }
    }
    drifts
}

/// Reads ch. 9, ch. 11 and every `.jobo` file of `std_dir`, and checks
/// them.
pub fn check_tree(spec_dir: &Path, std_dir: &Path) -> Result<Vec<StdDrift>, Error> {
    let read =
        |p: &Path| fs::read_to_string(p).map_err(|e| Error::new(format!("{}: {e}", p.display())));
    let ch9 = read(&spec_dir.join("09-standard-library.md"))?;
    let ch11 = read(&spec_dir.join("11-concrete-syntax.md"))?;
    let expected = expected_modules(&ch9, &ch11)?;
    let mut files = Vec::new();
    let entries =
        fs::read_dir(std_dir).map_err(|e| Error::new(format!("{}: {e}", std_dir.display())))?;
    for entry in entries {
        let path = entry
            .map_err(|e| Error::new(format!("{}: {e}", std_dir.display())))?
            .path();
        if path.extension().is_some_and(|x| x == "jobo") {
            let module = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            files.push((module, read(&path)?));
        }
    }
    files.sort();
    Ok(check(&expected, &files))
}
