//! The code blocks of the specification that TV 11.1 reads.

use std::path::Path;

use crate::{Error, SpecNum};

/// One code block of chapters 3–11, or one module of a block that holds
/// several files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleBlock {
    /// The chapter file, such as `07-types-and-static-analysis.md`.
    pub file: String,
    /// The line of the block's first line of code in that file.
    pub line: usize,
    /// The test vector the block belongs to, if it is in one's section.
    pub vector: Option<SpecNum>,
    /// Marked `kdl`: a timeline (Rule 11.21) with the vector notation of
    /// ch. 2, not a module.
    pub kdl: bool,
    pub text: String,
}

/// The code blocks TV 11.1 reads: the fenced blocks of `03-*.md` to
/// `11-*.md` not marked `text`, `ebnf` or `mermaid`, outside any
/// `## Negative examples` section. A block with lines of the form
/// `// <path>.jobo` is one module per such file; a block marked `kdl` is
/// one timeline.
pub fn example_blocks(spec_dir: &Path) -> Result<Vec<ExampleBlock>, Error> {
    let io = |p: &Path, e: std::io::Error| Error::new(format!("{}: {e}", p.display()));
    let mut files: Vec<(u8, String)> = Vec::new();
    for entry in std::fs::read_dir(spec_dir).map_err(|e| io(spec_dir, e))? {
        let name = entry
            .map_err(|e| io(spec_dir, e))?
            .file_name()
            .to_string_lossy()
            .into_owned();
        let chapter = name.get(..2).and_then(|n| n.parse::<u8>().ok());
        if let Some(n) = chapter
            && (3..=11).contains(&n)
            && name.ends_with(".md")
            && name.as_bytes().get(2) == Some(&b'-')
        {
            files.push((n, name));
        }
    }
    files.sort();
    let mut out = Vec::new();
    for (_, name) in files {
        let path = spec_dir.join(&name);
        let text = std::fs::read_to_string(&path).map_err(|e| io(&path, e))?;
        blocks_of(&name, &text, &mut out);
    }
    Ok(out)
}

fn blocks_of(file: &str, text: &str, out: &mut Vec<ExampleBlock>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut negative = false;
    let mut vector: Option<SpecNum> = None;
    let mut k = 0;
    while k < lines.len() {
        let line = lines[k];
        if let Some(h) = line.strip_prefix("## ") {
            negative = h.trim() == "Negative examples";
            vector = None;
        } else if let Some(h) = line.strip_prefix("### ") {
            vector = h
                .strip_prefix("TV ")
                .and_then(|r| r.split_whitespace().next())
                .and_then(|n| n.parse().ok());
        } else if let Some(tag) = line.strip_prefix("```") {
            let start = k + 1;
            let mut end = start;
            while end < lines.len() && !lines[end].starts_with("```") {
                end += 1;
            }
            let tag = tag.trim();
            let body = &lines[start..end.min(lines.len())];
            if negative || matches!(tag, "text" | "ebnf" | "mermaid") {
                // Not read.
            } else if tag == "kdl" {
                out.push(ExampleBlock {
                    file: file.to_string(),
                    line: start + 1,
                    vector,
                    kdl: true,
                    text: body.join("\n"),
                });
            } else {
                split_modules(file, start, body, vector, out);
            }
            k = end + 1;
            continue;
        }
        k += 1;
    }
}

/// `// p/a.jobo` heads a module of a block that holds several files; a
/// remark may follow the path (`// p/b.jobo — the same, elsewhere`).
fn is_file_comment(line: &str) -> bool {
    line.strip_prefix("// ")
        .and_then(|r| r.split_whitespace().next())
        .is_some_and(|path| path.ends_with(".jobo"))
}

fn split_modules(
    file: &str,
    start: usize,
    lines: &[&str],
    vector: Option<SpecNum>,
    out: &mut Vec<ExampleBlock>,
) {
    let heads: Vec<usize> = (0..lines.len())
        .filter(|&i| is_file_comment(lines[i]))
        .collect();
    let ranges: Vec<(usize, usize)> = if heads.is_empty() {
        vec![(0, lines.len())]
    } else {
        let mut r: Vec<(usize, usize)> = heads.windows(2).map(|w| (w[0], w[1])).collect();
        r.push((*heads.last().unwrap(), lines.len()));
        r
    };
    for (a, b) in ranges {
        out.push(ExampleBlock {
            file: file.to_string(),
            line: start + a + 1,
            vector,
            kdl: false,
            text: lines[a..b].join("\n"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn blocks() -> Vec<ExampleBlock> {
        example_blocks(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/spec"))
            .unwrap()
    }

    #[test]
    fn reads_the_chapters_code_blocks() {
        let b = blocks();
        assert!(b.len() >= 280, "{}", b.len());
        assert!(
            b.iter()
                .all(|x| !x.text.lines().any(|l| l.starts_with("```")))
        );
        assert!(b.iter().all(|x| {
            let n: u8 = x.file[..2].parse().unwrap();
            (3..=11).contains(&n)
        }));
    }

    #[test]
    fn leaves_out_text_and_grammar_blocks() {
        assert!(!blocks().iter().any(|x| x.text.contains("ReservedWord ::=")));
    }

    #[test]
    fn knows_the_vector_of_a_block() {
        let b = blocks();
        let sum = b
            .iter()
            .find(|x| x.text.contains("const Sum = 1 + 2 * 3 - 4;"))
            .unwrap();
        assert_eq!(sum.vector, Some("11.2".parse().unwrap()));
        assert_eq!(sum.file, "11-concrete-syntax.md");
        let reading = b
            .iter()
            .find(|x| x.text.contains("export fn by_term(me: InputSource"))
            .unwrap();
        assert_eq!(reading.vector, None);
    }

    #[test]
    fn kdl_blocks_are_not_modules() {
        let mut out = Vec::new();
        let md = "### TV 5.3 — x\n\n```kdl\n// p/a.jobo\nat 0 { press K0 }\n```\n\n```\nconst A = 1;\n```\n";
        blocks_of("05-x.md", md, &mut out);
        assert_eq!(out.len(), 2);
        assert!(out[0].kdl && !out[1].kdl);
        // One block, even with a line that looks like a file comment.
        assert_eq!(out[0].text, "// p/a.jobo\nat 0 { press K0 }");
        assert_eq!(out[0].line, 4);
        assert_eq!(out[0].vector, Some("5.3".parse().unwrap()));
        assert!(blocks().iter().filter(|b| b.kdl).count() >= 150);
    }

    #[test]
    fn file_comments_may_carry_a_remark() {
        let mut out = Vec::new();
        let md = "```\n// p/a.jobo\nconst A = 1;\n\n// p/b.jobo — the same, elsewhere\nimport p.a;\n```\n";
        blocks_of("10-x.md", md, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].line, 5);
        assert!(out[1].text.contains("import p.a;"));
    }

    #[test]
    fn splits_blocks_with_several_files() {
        let tv: SpecNum = "10.1".parse().unwrap();
        let modules: Vec<_> = blocks()
            .into_iter()
            .filter(|x| x.vector == Some(tv))
            .collect();
        assert_eq!(modules.len(), 4);
        assert!(modules[0].text.starts_with("// p/hw2.jobo"));
        assert!(modules.windows(2).all(|w| w[0].line < w[1].line));
    }
}
