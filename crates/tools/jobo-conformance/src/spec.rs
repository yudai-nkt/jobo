//! Reading the test vectors of the specification (`docs/spec/NN-*.md`).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::{Error, Kind, SpecNum};

/// A test vector as the specification states it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecVector {
    pub id: SpecNum,
    pub title: String,
    pub kind: Kind,
    /// The rules of the vector's Follows-from line, ranges expanded.
    pub follows_from: Vec<SpecNum>,
    /// A dynamic vector's timelines, one per run, in order; empty for
    /// other kinds and for a dynamic vector that states its outputs in
    /// words.
    pub timelines: Vec<SpecTimeline>,
    /// The chapter file, as given to [`parse_chapter`].
    pub file: String,
    /// The line of the vector's heading, counting from 1.
    pub line: usize,
}

/// One ` ```kdl ` block of a dynamic vector: a timeline (Rule 11.21) in
/// the vector notation of ch. 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecTimeline {
    /// The block's lines, without its fences.
    pub text: String,
    /// The line of the block's first line in the chapter, counting from 1.
    pub line: usize,
}

/// Reads every chapter `NN-*.md` of `spec_dir`, in name order.
pub fn read_spec(spec_dir: &Path) -> Result<Vec<SpecVector>, Error> {
    let entries =
        fs::read_dir(spec_dir).map_err(|e| Error::new(format!("{}: {e}", spec_dir.display())))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| Error::new(format!("{}: {e}", spec_dir.display())))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_chapter_file(&name) {
            names.push(name);
        }
    }
    names.sort();

    let mut vectors = Vec::new();
    let mut seen = HashSet::new();
    for name in names {
        let path = spec_dir.join(&name);
        let text = fs::read_to_string(&path)
            .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
        for v in parse_chapter(&text, &name)? {
            if !seen.insert(v.id) {
                return Err(Error::new(format!(
                    "{}:{}: TV {} appears twice",
                    v.file, v.line, v.id
                )));
            }
            vectors.push(v);
        }
    }
    Ok(vectors)
}

fn is_chapter_file(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 6
        && b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
        && b[2] == b'-'
        && name.ends_with(".md")
}

/// Parses the test vectors of one chapter. `file` names the chapter in
/// error messages.
pub fn parse_chapter(text: &str, file: &str) -> Result<Vec<SpecVector>, Error> {
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut vectors = Vec::new();
    let mut seen = HashSet::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(rest) = lines[i].strip_prefix("### TV ") else {
            i += 1;
            continue;
        };
        let line = i + 1;
        let at = |msg: &str| Error::new(format!("{file}:{line}: {msg}"));
        let (id, title, kind) = parse_heading(rest).map_err(|m| at(&m))?;
        let start = i + 1;
        let mut end = start;
        while end < lines.len() && !lines[end].starts_with("### ") && !lines[end].starts_with("## ")
        {
            end += 1;
        }
        let body = &lines[start..end];
        let follows_from = parse_follows_from(body).map_err(|m| at(&format!("TV {id}: {m}")))?;
        if !seen.insert(id) {
            return Err(at(&format!("TV {id} appears twice")));
        }
        let timelines = if kind == Kind::Dynamic {
            kdl_blocks(body, start)
        } else {
            Vec::new()
        };
        vectors.push(SpecVector {
            id,
            title,
            kind,
            follows_from,
            timelines,
            file: file.to_string(),
            line,
        });
        i = end;
    }
    Ok(vectors)
}

/// The fenced blocks marked `kdl` in a vector's body, which starts at
/// index `start` of the chapter's lines. Each is one run.
fn kdl_blocks(body: &[&str], start: usize) -> Vec<SpecTimeline> {
    let mut timelines = Vec::new();
    let mut k = 0;
    while k < body.len() {
        let Some(tag) = body[k].trim_start().strip_prefix("```") else {
            k += 1;
            continue;
        };
        let first = k + 1;
        let mut end = first;
        while end < body.len() && !body[end].trim_start().starts_with("```") {
            end += 1;
        }
        if tag.trim() == "kdl" {
            timelines.push(SpecTimeline {
                text: body[first..end].join("\n"),
                line: start + first + 1,
            });
        }
        k = end + 1;
    }
    timelines
}

/// Parses `5.6 — Title *(dynamic)*`.
fn parse_heading(rest: &str) -> Result<(SpecNum, String, Kind), String> {
    let (id, rest) = rest.split_once(' ').ok_or("heading without a title")?;
    let id: SpecNum = id.parse().map_err(|e: Error| e.message)?;
    let rest = rest
        .strip_prefix("— ")
        .ok_or("heading without ` — ` before the title")?;
    let open = rest.rfind("*(").ok_or("heading without a kind")?;
    let kind = match rest[open..].trim_end() {
        "*(static)*" => Kind::Static,
        "*(dynamic)*" => Kind::Dynamic,
        "*(test block)*" => Kind::TestBlock,
        other => return Err(format!("unknown kind {other}")),
    };
    Ok((id, rest[..open].trim().to_string(), kind))
}

/// Finds the Follows-from sentence in a vector's body and returns its
/// rules.
fn parse_follows_from(body: &[&str]) -> Result<Vec<SpecNum>, String> {
    let joined = body
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let start = joined.find("Follows from:").ok_or("no Follows-from line")? + "Follows from:".len();
    let sentence = sentence_at(&joined[start..]);
    Ok(rules_in(sentence))
}

/// The text up to the first `.` that is followed by whitespace or ends
/// the text.
fn sentence_at(text: &str) -> &str {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (k, &(pos, c)) in chars.iter().enumerate() {
        if c == '.' {
            match chars.get(k + 1) {
                None => return &text[..pos],
                Some(&(_, next)) if next.is_whitespace() => return &text[..pos],
                _ => {}
            }
        }
    }
    text
}

/// Every rule number and range in `text`, except numbers written as `TV
/// a.b` or `Principle a.b` (a principle is not a rule).
fn rules_in(text: &str) -> Vec<SpecNum> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<SpecNum> = Vec::new();
    let mut k = 0;
    while k < chars.len() {
        let starts_number = chars[k].is_ascii_digit()
            && (k == 0 || !(chars[k - 1].is_ascii_digit() || chars[k - 1] == '.'));
        if !starts_number {
            k += 1;
            continue;
        }
        let preceded_by = |word: &str| {
            let n = word.chars().count();
            k >= n && chars[k - n..k].iter().collect::<String>() == word
        };
        let preceded_by_tv = preceded_by("TV ") || preceded_by("Principle ");
        let (first, next) = read_number(&chars, k);
        k = next;
        let Some(first) = first else { continue };
        let mut last = first;
        if k < chars.len() && chars[k] == '–' {
            let (end, after) = read_number(&chars, k + 1);
            let (plain, after_plain) = read_digits(&chars, k + 1);
            match (end, plain) {
                (Some(end), _) if end.chapter == first.chapter => {
                    last = end;
                    k = after;
                }
                (None, Some(n)) => {
                    last = SpecNum {
                        chapter: first.chapter,
                        number: n,
                    };
                    k = after_plain;
                }
                _ => {}
            }
        }
        if preceded_by_tv {
            continue;
        }
        for n in first.number..=last.number {
            let num = SpecNum {
                chapter: first.chapter,
                number: n,
            };
            if !out.contains(&num) {
                out.push(num);
            }
        }
    }
    out
}

/// Reads `a.b` at `k`; returns the number (if the text there is one) and
/// the index after what was read.
fn read_number(chars: &[char], k: usize) -> (Option<SpecNum>, usize) {
    let (a, after_a) = read_digits(chars, k);
    let Some(a) = a else { return (None, k) };
    if after_a < chars.len() && chars[after_a] == '.' {
        let (b, after_b) = read_digits(chars, after_a + 1);
        if let Some(b) = b {
            return (
                Some(SpecNum {
                    chapter: a,
                    number: b,
                }),
                after_b,
            );
        }
    }
    (None, after_a)
}

fn read_digits(chars: &[char], k: usize) -> (Option<u8>, usize) {
    let mut end = k;
    while end < chars.len() && chars[end].is_ascii_digit() {
        end += 1;
    }
    if end == k {
        return (None, k);
    }
    let s: String = chars[k..end].iter().collect();
    (s.parse().ok(), end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn spec_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/spec")
    }

    fn find(id: &str) -> SpecVector {
        let id: SpecNum = id.parse().unwrap();
        read_spec(&spec_dir())
            .unwrap()
            .into_iter()
            .find(|v| v.id == id)
            .unwrap()
    }

    fn nums(v: &[SpecNum]) -> Vec<String> {
        v.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn reads_every_vector() {
        let v = read_spec(&spec_dir()).unwrap();
        assert_eq!(v.len(), 378);
        let count = |k| v.iter().filter(|x| x.kind == k).count();
        assert_eq!(
            (
                count(Kind::Static),
                count(Kind::Dynamic),
                count(Kind::TestBlock)
            ),
            (220, 146, 12)
        );
    }

    #[test]
    fn follows_from_plain() {
        assert_eq!(
            nums(&find("5.6").follows_from),
            ["5.5", "5.6", "5.7", "5.10"]
        );
    }

    #[test]
    fn follows_from_range() {
        let v = find("11.1");
        assert_eq!(v.follows_from.len(), 21);
        assert_eq!(v.follows_from[0].to_string(), "11.1");
        assert_eq!(v.follows_from[20].to_string(), "11.21");
    }

    #[test]
    fn follows_from_stops_at_sentence_end() {
        assert_eq!(nums(&find("4.29").follows_from), ["3.15", "4.22"]);
    }

    #[test]
    fn follows_from_leaves_out_principles() {
        // TV 9.18: "Rules 9.6, 3.11, Principle 1.2". A principle is not
        // a rule, so no case can wait for it.
        assert_eq!(nums(&find("9.18").follows_from), ["9.6", "3.11"]);
    }

    #[test]
    fn crlf_and_trailing_spaces_parse_the_same() {
        let text = "### TV 3.1 — A name *(static)*  \r\n\r\nFollows from: Rule 3.1.  \r\n";
        let v = parse_chapter(text, "x.md").unwrap();
        assert_eq!(v[0].kind, Kind::Static);
        assert_eq!(nums(&v[0].follows_from), ["3.1"]);
    }

    #[test]
    fn kind_test_block() {
        assert_eq!(find("6.38").kind, Kind::TestBlock);
    }

    #[test]
    fn duplicate_ids_are_an_error() {
        let text = "### TV 3.1 — a *(static)*\nFollows from: Rule 3.1.\n\
                    ### TV 3.1 — b *(static)*\nFollows from: Rule 3.1.\n";
        assert!(parse_chapter(text, "x.md").is_err());
    }

    #[test]
    fn every_kdl_block_is_a_timeline() {
        // TV 5.3 has two timelines, the second after "Then, separately:".
        let v = find("5.3");
        assert_eq!(v.timelines.len(), 2);
        assert!(v.timelines[0].line < v.timelines[1].line);
        assert!(!v.timelines[0].text.contains("kb LCtrl"));
        assert!(
            v.timelines[1]
                .text
                .contains("at 200 { expect { kb LCtrl } }")
        );
        // `line` is the block's first line in the chapter, after its fence.
        let chapter = fs::read_to_string(spec_dir().join(&v.file)).unwrap();
        let lines: Vec<&str> = chapter.lines().collect();
        for t in &v.timelines {
            assert_eq!(lines[t.line - 2], "```kdl");
            assert_eq!(lines[t.line - 1], t.text.lines().next().unwrap());
            assert!(!t.text.contains("```"));
        }
        assert_eq!(find("5.6").timelines.len(), 1);
        // TV 8.38 states its outputs in words; TV 6.35 happens before
        // semantic time begins.
        let without: Vec<String> = read_spec(&spec_dir())
            .unwrap()
            .into_iter()
            .filter(|v| v.kind == Kind::Dynamic && v.timelines.is_empty())
            .map(|v| v.id.to_string())
            .collect();
        assert_eq!(without, ["6.35", "8.38"]);
    }

    #[test]
    fn blocks_outside_dynamic_vectors_are_ignored() {
        let text = "### Rule 3.1: A rule\n\n```kdl\nat 0 { press K9 }\n```\n\n\
                    ### TV 3.1 — a *(static)*\n\n```kdl\nat 1 { press K1 }\n```\n\n\
                    Follows from: Rule 3.1.\n\n\
                    ### TV 3.2 — b *(test block)*\n\n```kdl\nat 2 { press K2 }\n```\n\n\
                    Follows from: Rule 3.1.\n\n\
                    ### TV 3.3 — c *(dynamic)*\n\n```\nconst A = 1;\n```\n\n\
                    | t (ms) | input | expected output |\n|---:|---|---|\n| 0 | press K0 | kb{A} |\n\n\
                    ```kdl\n  at 3 { press K3 }\nat 4 { release K3 }\n```\n\n\
                    Follows from: Rule 3.1.\n\n## Next\n\n```kdl\nat 5 { press K5 }\n```\n";
        let v = parse_chapter(text, "x.md").unwrap();
        assert_eq!(v.len(), 3);
        assert!(v[0].timelines.is_empty() && v[1].timelines.is_empty());
        assert_eq!(
            v[2].timelines,
            [SpecTimeline {
                text: "  at 3 { press K3 }\nat 4 { release K3 }".into(),
                line: 34,
            }]
        );
    }

    #[test]
    fn follows_from_wrapped_across_lines() {
        // TV 5.3: "Rules 5.3, 5.4 (the release …),\n5.10."
        assert_eq!(nums(&find("5.3").follows_from), ["5.3", "5.4", "5.10"]);
    }

    #[test]
    fn tv_references_are_not_rules() {
        let text = "### TV 3.2 — a *(static)*\nFollows from: Rules 3.4, 3.5 (as in TV 3.1).\n";
        assert_eq!(
            nums(&parse_chapter(text, "x.md").unwrap()[0].follows_from),
            ["3.4", "3.5"]
        );
    }
}
