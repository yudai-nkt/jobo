//! Case files of the conformance suite (`conformance/chNN/tv-N-MM.kdl`).
//!
//! A case file holds what a vector leaves to its chapter, one KDL node
//! each: its id, kind and Follows-from line, the rules its program needs,
//! and a static or test-block case's expectation. A dynamic case has no
//! runs: they are the vector's timelines, read from the specification.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use kdl::{KdlDocument, KdlNode, KdlValue};

use crate::{Error, Kind, SpecNum};

/// The compiler's verdict on a program (ch. 2, static vectors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accepted,
    Warning,
    Error,
}

/// What a static case expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticExpect {
    pub verdict: Verdict,
    /// Names of the warnings expected, such as `shadowed_builtin`.
    pub warnings: Vec<String>,
    /// The number of findings, where the vector states it.
    pub findings: Option<u32>,
}

/// TV 11.1's program: every code block of the specification, as the
/// vector says, except those of the vectors listed here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpecExamples {
    pub exclude: Vec<Excluded>,
}

/// A vector whose code blocks TV 11.1 leaves out, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excluded {
    pub id: SpecNum,
    pub reason: String,
}

/// What a test-block case expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestBlockExpect {
    pub passes: bool,
}

/// One case file: a test vector stated completely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub id: SpecNum,
    pub kind: Kind,
    pub follows_from: Vec<SpecNum>,
    /// Rules the program relies on beyond the vector's
    /// Follows-from line (a keymap that calls `tap_or_hold` needs Rule
    /// 9.6). The case runs when these are implemented too. The drift
    /// check does not compare them.
    pub needs: Vec<SpecNum>,
    /// Run only the parts stated at the layer boundary (design §6.3).
    pub boundary_only: bool,
    /// A component the case needs that milestone 1 leaves out (design
    /// §2, §5.3): `"input boundary"` or `"delivery"`. The case is skipped
    /// with that reason; the drift check ignores it.
    pub waits_for: Option<String>,
    /// A dynamic vector that states its outputs in words and has no
    /// timeline (TV 8.38). Its case runs nothing; the drift check
    /// requires that the vector has no timeline.
    pub outputs_in_words: bool,
    /// The vector's program: a module, or a complete program with the
    /// chapter's defaults and the vector's setup expanded (see the
    /// suite's README). It is not in the case file: it is read from the
    /// `.jobo` file of the same name next to it.
    pub program: Option<String>,
    /// Instead of `program`: the code blocks of the specification (TV 11.1).
    pub spec_examples: Option<SpecExamples>,
    pub static_expect: Option<StaticExpect>,
    pub test_block: Option<TestBlockExpect>,
}

impl Case {
    /// Reads a case file. Every node is one the format has, given at
    /// most once, with the arguments and properties it takes; anything
    /// else is an error naming its line.
    pub fn parse(text: &str) -> Result<Case, Error> {
        let doc = KdlDocument::parse(text).map_err(|e| {
            let first = e.diagnostics.first();
            let line = first.map_or(1, |d| line_of(text, d.span.offset()));
            let what = first
                .and_then(|d| d.message.clone())
                .unwrap_or_else(|| "not KDL".into());
            Error::new(format!("line {line}: {what}"))
        })?;
        let r = Reader { text };
        let mut seen: Vec<&str> = Vec::new();
        let (mut id, mut kind, mut follows_from) = (None, None, None);
        let mut case = Case {
            id: SpecNum {
                chapter: 0,
                number: 0,
            },
            kind: Kind::Static,
            follows_from: Vec::new(),
            needs: Vec::new(),
            boundary_only: false,
            waits_for: None,
            outputs_in_words: false,
            program: None,
            spec_examples: None,
            static_expect: None,
            test_block: None,
        };
        for node in doc.nodes() {
            let name = node.name().value();
            if seen.contains(&name) {
                return Err(r.at(node, &format!("`{name}` is given twice")));
            }
            match name {
                "id" => id = Some(r.num(r.only_arg(node)?, node)?),
                "kind" => kind = Some(r.kind(node)?),
                "follows_from" => follows_from = Some(r.nums(node)?),
                "needs" => case.needs = r.nums(node)?,
                "waits_for" => case.waits_for = Some(r.string(r.only_arg(node)?, node)?),
                "boundary_only" => case.boundary_only = r.flag(node)?,
                "outputs_in_words" => case.outputs_in_words = r.flag(node)?,
                "static" => case.static_expect = Some(r.static_expect(node)?),
                "test_block" => case.test_block = Some(r.test_block(node)?),
                "spec_examples" => case.spec_examples = Some(r.spec_examples(node)?),
                "run" | "runs" | "rows" => {
                    return Err(r.at(
                        node,
                        "a case has no runs: a dynamic case runs the vector's timelines, \
                         read from the specification",
                    ));
                }
                "program" => {
                    return Err(r.at(
                        node,
                        "the program is not in the case file: it is the `.jobo` file of the \
                         same name",
                    ));
                }
                _ => return Err(r.at(node, &format!("unknown node `{name}`"))),
            }
            seen.push(name);
        }
        let missing = |n: &str| Error::new(format!("no `{n}` node"));
        case.id = id.ok_or_else(|| missing("id"))?;
        case.kind = kind.ok_or_else(|| missing("kind"))?;
        case.follows_from = follows_from.ok_or_else(|| missing("follows_from"))?;
        Ok(case)
    }

    /// Checks that the case has exactly the expectation its kind needs.
    pub fn validate(&self) -> Result<(), Error> {
        let fail = |m: &str| Err(Error::new(format!("case {}: {m}", self.id)));
        match (&self.program, &self.spec_examples) {
            (Some(p), None) if p.trim().is_empty() => return fail("empty program"),
            (Some(_), None) => {}
            (None, Some(_)) if self.kind == Kind::Static => {}
            (None, Some(_)) => return fail("`spec_examples` is only for a static case"),
            (None, None) => {
                return fail(&format!("its program goes in {}", program_path(self.id)));
            }
            (Some(_), Some(_)) => {
                return fail("a case with `spec_examples` has no program file");
            }
        }
        let marked = self
            .program
            .as_deref()
            .map(error_markers)
            .unwrap_or_default();
        let error_verdict = matches!(&self.static_expect, Some(e) if e.verdict == Verdict::Error);
        if error_verdict && self.program.is_some() && marked.is_empty() {
            return fail("an error case marks each line with an expected error `//~ error`");
        }
        if !error_verdict && !marked.is_empty() {
            return fail("`//~ error` marks an expected error; this case expects none");
        }
        if self.outputs_in_words && self.kind != Kind::Dynamic {
            return fail("`outputs_in_words` is only for a dynamic case");
        }
        let (s, b) = (self.static_expect.is_some(), self.test_block.is_some());
        match self.kind {
            Kind::Static if !(s && !b) => {
                fail("a static case has a `static` node and no `test_block`")
            }
            Kind::Dynamic if s || b => fail(
                "a dynamic case has neither `static` nor `test_block`: its timelines are the vector's",
            ),
            Kind::TestBlock if !(b && !s) => {
                fail("a test-block case has a `test_block` node and no `static`")
            }
            _ => Ok(()),
        }
    }
}

/// Reads the nodes of one case file; errors name the node's line.
struct Reader<'a> {
    text: &'a str,
}

impl Reader<'_> {
    fn at(&self, node: &KdlNode, message: &str) -> Error {
        Error::new(format!(
            "line {}: {message}",
            line_of(self.text, node.span().offset())
        ))
    }

    /// The node's arguments; a property or a children block is an error.
    fn args<'n>(&self, node: &'n KdlNode) -> Result<Vec<&'n KdlValue>, Error> {
        self.no_children(node)?;
        let mut out = Vec::new();
        for e in node.entries() {
            if let Some(key) = e.name() {
                return Err(self.at(
                    node,
                    &format!(
                        "`{}` takes no property `{}`",
                        node.name().value(),
                        key.value()
                    ),
                ));
            }
            out.push(e.value());
        }
        Ok(out)
    }

    fn only_arg<'n>(&self, node: &'n KdlNode) -> Result<&'n KdlValue, Error> {
        match self.args(node)?.as_slice() {
            [v] => Ok(v),
            _ => Err(self.at(
                node,
                &format!("`{}` takes one argument", node.name().value()),
            )),
        }
    }

    fn no_children(&self, node: &KdlNode) -> Result<(), Error> {
        match node.children() {
            Some(_) => Err(self.at(node, &format!("`{}` has no children", node.name().value()))),
            None => Ok(()),
        }
    }

    fn string(&self, v: &KdlValue, node: &KdlNode) -> Result<String, Error> {
        v.as_string().map(str::to_string).ok_or_else(|| {
            self.at(
                node,
                &format!("`{}`: `{v}` is not a string", node.name().value()),
            )
        })
    }

    /// A rule or vector number, written as a string (`"5.10"`): as a KDL
    /// number, `5.10` would read as `5.1`.
    fn num(&self, v: &KdlValue, node: &KdlNode) -> Result<SpecNum, Error> {
        let s = v.as_string().ok_or_else(|| {
            self.at(
                node,
                &format!(
                    "`{}`: write the number `{v}` as a string, such as \"5.10\"",
                    node.name().value()
                ),
            )
        })?;
        s.parse().map_err(|e: Error| self.at(node, &e.message))
    }

    fn nums(&self, node: &KdlNode) -> Result<Vec<SpecNum>, Error> {
        self.args(node)?
            .into_iter()
            .map(|v| self.num(v, node))
            .collect()
    }

    fn kind(&self, node: &KdlNode) -> Result<Kind, Error> {
        match self.only_arg(node)?.as_string() {
            Some("static") => Ok(Kind::Static),
            Some("dynamic") => Ok(Kind::Dynamic),
            Some("test-block") => Ok(Kind::TestBlock),
            _ => Err(self.at(node, "`kind` is `static`, `dynamic` or `test-block`")),
        }
    }

    /// A flag: the node alone means true.
    fn flag(&self, node: &KdlNode) -> Result<bool, Error> {
        if self.args(node)?.is_empty() {
            Ok(true)
        } else {
            Err(self.at(
                node,
                &format!("`{}` takes no arguments", node.name().value()),
            ))
        }
    }

    /// The node's properties, each one of `known`; arguments are an error.
    fn props<'n>(
        &self,
        node: &'n KdlNode,
        known: &[&str],
    ) -> Result<Vec<(&'n str, &'n KdlValue)>, Error> {
        let mut out: Vec<(&str, &KdlValue)> = Vec::new();
        for e in node.entries() {
            let Some(key) = e.name().map(|k| k.value()) else {
                return Err(self.at(
                    node,
                    &format!(
                        "`{}` takes properties, such as `{}=…`, not arguments",
                        node.name().value(),
                        known[0]
                    ),
                ));
            };
            if !known.contains(&key) || out.iter().any(|(k, _)| *k == key) {
                return Err(self.at(
                    node,
                    &format!(
                        "`{}`: unknown or repeated property `{key}`",
                        node.name().value()
                    ),
                ));
            }
            out.push((key, e.value()));
        }
        Ok(out)
    }

    /// `static verdict=warning findings=2 { warnings shadowed_builtin }`.
    fn static_expect(&self, node: &KdlNode) -> Result<StaticExpect, Error> {
        let mut verdict = None;
        let mut findings = None;
        for (key, v) in self.props(node, &["verdict", "findings"])? {
            match key {
                "verdict" => {
                    verdict = Some(match v.as_string() {
                        Some("accepted") => Verdict::Accepted,
                        Some("warning") => Verdict::Warning,
                        Some("error") => Verdict::Error,
                        _ => {
                            return Err(
                                self.at(node, "`verdict` is `accepted`, `warning` or `error`")
                            );
                        }
                    });
                }
                _ => {
                    let n = v.as_integer().and_then(|n| u32::try_from(n).ok());
                    findings =
                        Some(n.ok_or_else(|| self.at(node, "`findings` is a number of findings"))?);
                }
            }
        }
        let verdict = verdict.ok_or_else(|| self.at(node, "`static` needs `verdict=…`"))?;
        let mut warnings = None;
        for child in node.iter_children() {
            match child.name().value() {
                "warnings" if warnings.is_none() => {
                    let names: Result<Vec<String>, Error> = self
                        .args(child)?
                        .into_iter()
                        .map(|v| self.string(v, child))
                        .collect();
                    warnings = Some(names?);
                }
                other => {
                    return Err(self.at(
                        child,
                        &format!("`static` holds one `warnings` node, not `{other}`"),
                    ));
                }
            }
        }
        Ok(StaticExpect {
            verdict,
            warnings: warnings.unwrap_or_default(),
            findings,
        })
    }

    /// `test_block passes=#true`.
    fn test_block(&self, node: &KdlNode) -> Result<TestBlockExpect, Error> {
        self.no_children(node)?;
        let props = self.props(node, &["passes"])?;
        match props.as_slice() {
            [(_, v)] => v
                .as_bool()
                .map(|passes| TestBlockExpect { passes })
                .ok_or_else(|| self.at(node, "`passes` is `#true` or `#false`")),
            _ => Err(self.at(node, "`test_block` needs `passes=#true` or `passes=#false`")),
        }
    }

    /// `spec_examples { exclude "11.3" "the reason" }`.
    fn spec_examples(&self, node: &KdlNode) -> Result<SpecExamples, Error> {
        if !node.entries().is_empty() {
            return Err(self.at(node, "`spec_examples` takes no arguments"));
        }
        let mut exclude = Vec::new();
        for child in node.iter_children() {
            if child.name().value() != "exclude" {
                return Err(self.at(
                    child,
                    &format!(
                        "`spec_examples` holds `exclude` nodes, not `{}`",
                        child.name().value()
                    ),
                ));
            }
            match self.args(child)?.as_slice() {
                [id, reason] => exclude.push(Excluded {
                    id: self.num(id, child)?,
                    reason: self.string(reason, child)?,
                }),
                _ => {
                    return Err(self.at(child, "`exclude` takes a vector id and a reason"));
                }
            }
        }
        Ok(SpecExamples { exclude })
    }
}

/// The line (from 1) of byte `offset` in `text`.
fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes()
        .iter()
        .take(offset)
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

/// The path, relative to the suite's directory, of the case for `id`.
pub fn expected_path(id: SpecNum) -> String {
    format!("ch{:02}/tv-{}-{:02}.kdl", id.chapter, id.chapter, id.number)
}

/// The lines (1-based) of `program` marked `//~ error`: the lines on which
/// the case expects an error.
pub fn error_markers(program: &str) -> Vec<u32> {
    program
        .lines()
        .enumerate()
        .filter(|(_, l)| {
            l.split("//~")
                .skip(1)
                .any(|rest| rest.split_whitespace().next() == Some("error"))
        })
        .map(|(i, _)| i as u32 + 1)
        .collect()
}

/// The path of the program of the case for `id`.
pub fn program_path(id: SpecNum) -> String {
    expected_path(id).replace(".kdl", ".jobo")
}

/// Loads every case under `dir/chNN/`, with its path relative to `dir`,
/// sorted by path. Each case's program is read from the `.jobo` file of
/// the same name; a `.jobo` file without its case is an error, and so is
/// a case file in TOML, the format before KDL.
pub fn load_cases(dir: &Path) -> Result<Vec<(String, Case)>, Error> {
    let io = |p: &Path, e: std::io::Error| Error::new(format!("{}: {e}", p.display()));
    let mut cases = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| io(dir, e))? {
        let entry = entry.map_err(|e| io(dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(entry.path().is_dir() && is_chapter_dir(&name)) {
            continue;
        }
        for file in fs::read_dir(entry.path()).map_err(|e| io(&entry.path(), e))? {
            let file = file.map_err(|e| io(&entry.path(), e))?;
            let file_name = file.file_name().to_string_lossy().into_owned();
            if let Some(stem) = file_name.strip_suffix(".jobo") {
                if !entry.path().join(format!("{stem}.kdl")).exists() {
                    return Err(Error::new(format!(
                        "{name}/{file_name}: a program without its case file ({stem}.kdl)"
                    )));
                }
                continue;
            }
            if file_name.ends_with(".toml") {
                return Err(Error::new(format!(
                    "{name}/{file_name}: case files are KDL (`.kdl`)"
                )));
            }
            if !file_name.ends_with(".kdl") {
                continue;
            }
            let rel = format!("{name}/{file_name}");
            let text = fs::read_to_string(file.path()).map_err(|e| io(&file.path(), e))?;
            let mut case =
                Case::parse(&text).map_err(|e| Error::new(format!("{rel}: {}", e.message)))?;
            let program = file.path().with_extension("jobo");
            if program.exists() {
                case.program = Some(fs::read_to_string(&program).map_err(|e| io(&program, e))?);
            }
            case.validate()
                .map_err(|e| Error::new(format!("{rel}: {}", e.message)))?;
            let expected = expected_path(case.id);
            if rel != expected {
                return Err(Error::new(format!(
                    "{rel}: case {} belongs in {expected}",
                    case.id
                )));
            }
            cases.push((rel, case));
        }
    }
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    let mut seen: HashMap<SpecNum, &str> = HashMap::new();
    for (rel, case) in &cases {
        if let Some(other) = seen.insert(case.id, rel) {
            return Err(Error::new(format!(
                "case {} is in both {other} and {rel}",
                case.id
            )));
        }
    }
    Ok(cases)
}

fn is_chapter_dir(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 4 && name.starts_with("ch") && b[2].is_ascii_digit() && b[3].is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    const EXAMPLE: &str =
        "id \"5.6\"\nkind dynamic\nfollows_from \"5.5\" \"5.6\" \"5.7\" \"5.10\"\n";

    /// A fresh, empty directory for one test.
    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("jobo-conformance-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, rel: &str, text: &str) {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    const PROGRAM: &str = "main = Firmware { hardware: Pad, keymap: keys };\n";

    fn with_program(text: &str, program: &str) -> Case {
        let mut c = Case::parse(text).unwrap();
        c.program = Some(program.into());
        c
    }

    fn nums(v: &[SpecNum]) -> Vec<String> {
        v.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn parses_dynamic_case_kdl() {
        let text = format!(
            "// A comment.\n{EXAMPLE}needs \"9.6\" \"3.6\"\nwaits_for \"input boundary\"\nboundary_only\n"
        );
        let c = with_program(&text, PROGRAM);
        c.validate().unwrap();
        assert_eq!(c.id.to_string(), "5.6");
        assert_eq!(c.kind, Kind::Dynamic);
        // "5.10" stays 5.10: numbers are strings.
        assert_eq!(nums(&c.follows_from), ["5.5", "5.6", "5.7", "5.10"]);
        assert_eq!(nums(&c.needs), ["9.6", "3.6"]);
        assert_eq!(c.waits_for.as_deref(), Some("input boundary"));
        assert!(c.boundary_only && !c.outputs_in_words);
        let words = with_program(&format!("{EXAMPLE}outputs_in_words\n"), PROGRAM);
        words.validate().unwrap();
        assert!(words.outputs_in_words && !words.boundary_only && words.needs.is_empty());
    }

    #[test]
    fn static_case_kdl() {
        let text = "id \"7.1\"\nkind static\nfollows_from \"7.1\"\n\
                    static verdict=warning findings=2 {\n    warnings shadowed_builtin unused_layer\n}\n";
        let c = with_program(text, "x");
        c.validate().unwrap();
        let s = c.static_expect.unwrap();
        assert_eq!(s.verdict, Verdict::Warning);
        assert_eq!(s.warnings, ["shadowed_builtin", "unused_layer"]);
        assert_eq!(s.findings, Some(2));
        let plain = with_program(
            "id \"7.2\"\nkind static\nfollows_from\nstatic verdict=accepted\n",
            "x",
        );
        plain.validate().unwrap();
        assert!(plain.follows_from.is_empty());
        assert_eq!(
            plain.static_expect,
            Some(StaticExpect {
                verdict: Verdict::Accepted,
                warnings: vec![],
                findings: None
            })
        );
    }

    #[test]
    fn test_block_and_spec_examples_kdl() {
        let c = with_program(
            "id \"6.39\"\nkind test-block\nfollows_from \"6.12\"\ntest_block passes=#false\n",
            "x",
        );
        c.validate().unwrap();
        assert_eq!(c.test_block, Some(TestBlockExpect { passes: false }));
        let c = Case::parse(
            "id \"11.1\"\nkind static\nfollows_from \"11.1\"\nspec_examples {\n    \
             exclude \"11.3\" \"non-ASCII character in code (Rule 11.2)\"\n    exclude \"11.5\" \"r\"\n}\n\
             static verdict=accepted\n",
        )
        .unwrap();
        c.validate().unwrap();
        let e = c.spec_examples.unwrap().exclude;
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].id.to_string(), "11.3");
        assert_eq!(e[0].reason, "non-ASCII character in code (Rule 11.2)");
    }

    #[test]
    fn unknown_node_is_rejected() {
        let err = Case::parse(&format!("{EXAMPLE}expect 1\n")).unwrap_err();
        assert!(
            err.message.contains("line 4") && err.message.contains("`expect`"),
            "{err}"
        );
        // The program lives in its own file.
        assert!(Case::parse(&format!("program \"x\"\n{EXAMPLE}")).is_err());
        // Unknown properties and children, numbers that are not strings,
        // repeated nodes, and missing ones.
        for bad in [
            "static verdict=error foo=1\n",
            "static verdict=error { findings 2 }\n",
            "test_block passes=yes\n",
            "needs 9.6\n",
            "id \"5.6\"\n",
            "waits_for \"delivery\" \"input boundary\"\n",
            "boundary_only #true\n",
            "needs \"9.6\" { x }\n",
        ] {
            assert!(Case::parse(&format!("{EXAMPLE}{bad}")).is_err(), "{bad}");
        }
        assert!(Case::parse("kind dynamic\nfollows_from\n").is_err());
        let not_kdl = Case::parse(&format!("{EXAMPLE}t = 200ms\n")).unwrap_err();
        assert!(not_kdl.message.contains("line 4"), "{not_kdl}");
    }

    #[test]
    fn runs_are_rejected() {
        // Runs live in the specification: a case cannot restate them.
        let text = format!("{EXAMPLE}run {{\n    at 0 {{ press K0 }}\n}}\n");
        let err = Case::parse(&text).unwrap_err();
        assert!(
            err.message.contains("line 4") && err.message.contains("specification"),
            "{err}"
        );
    }

    #[test]
    fn kinds_have_their_expectations() {
        let static_without = with_program("id \"7.1\"\nkind static\nfollows_from\n", "x");
        assert!(static_without.validate().is_err());
        let dynamic_with_static =
            with_program(&format!("{EXAMPLE}static verdict=accepted\n"), PROGRAM);
        assert!(dynamic_with_static.validate().is_err());
        let words_on_static = with_program(
            "id \"7.1\"\nkind static\nfollows_from\nstatic verdict=accepted\noutputs_in_words\n",
            "x",
        );
        assert!(words_on_static.validate().is_err());
    }

    #[test]
    fn empty_program_is_invalid() {
        let c = with_program(EXAMPLE, "  \n");
        assert!(c.validate().is_err());
    }

    #[test]
    fn markers() {
        let program = "a\nb  //~ error\nc //~error\nd //~ warning\n";
        assert_eq!(error_markers(program), [2, 3]);
        assert_eq!(error_markers("/* x  //~ error\n"), [1]);
    }

    #[test]
    fn expected_path_pads() {
        assert_eq!(expected_path("5.6".parse().unwrap()), "ch05/tv-5-06.kdl");
        assert_eq!(expected_path("11.27".parse().unwrap()), "ch11/tv-11-27.kdl");
        assert_eq!(program_path("5.6".parse().unwrap()), "ch05/tv-5-06.jobo");
    }

    #[test]
    fn loads_cases_and_ignores_top_level_files() {
        let dir = temp_dir("loads");
        write(&dir, "ch05/tv-5-06.kdl", EXAMPLE);
        write(&dir, "ch05/tv-5-06.jobo", PROGRAM);
        write(&dir, "pending.toml", "vectors = []\n");
        let cases = load_cases(&dir).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].0, "ch05/tv-5-06.kdl");
        assert_eq!(cases[0].1.program.as_deref(), Some(PROGRAM));
    }

    #[test]
    fn a_toml_case_file_is_an_error() {
        let dir = temp_dir("toml");
        write(&dir, "ch05/tv-5-06.toml", "id = \"5.6\"\n");
        let err = load_cases(&dir).unwrap_err();
        assert!(err.message.contains("tv-5-06.toml"), "{err}");
    }

    #[test]
    fn misnamed_file_is_an_error() {
        let dir = temp_dir("misnamed");
        write(&dir, "ch05/tv-5-07.kdl", EXAMPLE);
        write(&dir, "ch05/tv-5-07.jobo", PROGRAM);
        let err = load_cases(&dir).unwrap_err();
        assert!(
            err.message.contains("tv-5-07") && err.message.contains("tv-5-06"),
            "{err}"
        );
    }

    #[test]
    fn duplicate_id_is_an_error() {
        let dir = temp_dir("duplicate");
        write(&dir, "ch05/tv-5-06.kdl", EXAMPLE);
        write(&dir, "ch05/tv-5-06.jobo", PROGRAM);
        write(&dir, "ch05/tv-5-06b.kdl", EXAMPLE);
        write(&dir, "ch05/tv-5-06b.jobo", PROGRAM);
        assert!(load_cases(&dir).is_err());
    }
}
