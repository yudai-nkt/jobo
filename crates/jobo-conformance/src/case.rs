//! Case files of the conformance suite (`conformance/chNN/tv-N-MM.toml`).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::table::Run;
use crate::{Error, Kind, SpecNum};

/// The compiler's verdict on a program (ch. 2, static vectors).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Accepted,
    Warning,
    Error,
}

/// What a static case expects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticExpect {
    pub verdict: Verdict,
    /// Names of the warnings expected, such as `shadowed_builtin`.
    #[serde(default)]
    pub warnings: Vec<String>,
    /// The number of findings, where the vector states it.
    pub findings: Option<u32>,
}

/// TV 11.1's program: every code block of the specification, as the
/// vector says, except those of the vectors listed here.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecExamples {
    #[serde(default)]
    pub exclude: Vec<Excluded>,
}

/// A vector whose code blocks TV 11.1 leaves out, with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Excluded {
    pub id: SpecNum,
    pub reason: String,
}

/// What a test-block case expects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestBlockExpect {
    pub passes: bool,
}

/// One case file: a test vector stated completely.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: SpecNum,
    pub kind: Kind,
    pub follows_from: Vec<SpecNum>,
    /// Rules the program relies on beyond the vector's
    /// Follows-from line (a keymap that calls `tap_or_hold` needs Rule
    /// 9.6). The case runs when these are implemented too. The drift
    /// check does not compare them.
    #[serde(default)]
    pub needs: Vec<SpecNum>,
    /// Run only the parts stated at the layer boundary (design §6.3).
    #[serde(default)]
    pub boundary_only: bool,
    /// A component the case needs that milestone 1 leaves out (design
    /// §2, §5.3): `"input boundary"` or `"delivery"`. The case is skipped
    /// with that reason; the drift check ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<String>,
    /// The vector's program: a module, or a complete program with the
    /// chapter's defaults and the vector's setup expanded (see the
    /// suite's README). It is not in the TOML file: it is read from the
    /// `.jobo` file of the same name next to it.
    #[serde(skip)]
    pub program: Option<String>,
    /// Instead of `program`: the code blocks of the specification (TV 11.1).
    pub spec_examples: Option<SpecExamples>,
    #[serde(rename = "static")]
    pub static_expect: Option<StaticExpect>,
    /// The runs of a dynamic case, one per table of the vector.
    pub runs: Option<Vec<Run>>,
    pub test_block: Option<TestBlockExpect>,
}

impl Case {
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
        let (s, r, b) = (
            self.static_expect.is_some(),
            self.runs.is_some(),
            self.test_block.is_some(),
        );
        match self.kind {
            Kind::Static if !(s && !r && !b) => {
                fail("a static case has a [static] table and nothing else")
            }
            Kind::Dynamic if !(r && !s && !b) => fail("a dynamic case has `runs` and nothing else"),
            Kind::TestBlock if !(b && !s && !r) => {
                fail("a test-block case has a [test_block] table and nothing else")
            }
            _ => Ok(()),
        }
    }
}

/// The path, relative to the suite's directory, of the case for `id`.
pub fn expected_path(id: SpecNum) -> String {
    format!(
        "ch{:02}/tv-{}-{:02}.toml",
        id.chapter, id.chapter, id.number
    )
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
    expected_path(id).replace(".toml", ".jobo")
}

/// Loads every case under `dir/chNN/`, with its path relative to `dir`,
/// sorted by path. Each case's program is read from the `.jobo` file of
/// the same name; a `.jobo` file without its case is an error.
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
                if !entry.path().join(format!("{stem}.toml")).exists() {
                    return Err(Error::new(format!(
                        "{name}/{file_name}: a program without its case file ({stem}.toml)"
                    )));
                }
                continue;
            }
            if !file_name.ends_with(".toml") {
                continue;
            }
            let rel = format!("{name}/{file_name}");
            let text = fs::read_to_string(file.path()).map_err(|e| io(&file.path(), e))?;
            let mut case: Case =
                toml::from_str(&text).map_err(|e| Error::new(format!("{rel}: {e}")))?;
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

    const EXAMPLE: &str = r#"
id = "5.6"
kind = "dynamic"
follows_from = ["5.5", "5.6", "5.7", "5.10"]

[[runs]]
[[runs.rows]]
t = "0"
input = "press K0"

[[runs.rows]]
t = "70"
input = "release K1"
outputs = ["kb{LShift}", "kb{LShift, B}", "kb{LShift}"]
"#;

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
        let mut c: Case = toml::from_str(text).unwrap();
        c.program = Some(program.into());
        c
    }

    #[test]
    fn parses_dynamic_case() {
        let c = with_program(EXAMPLE, PROGRAM);
        c.validate().unwrap();
        assert_eq!(c.runs.unwrap()[0].rows[1].outputs.len(), 3);
    }

    #[test]
    fn static_case_needs_static_section() {
        let c = with_program("id = \"7.1\"\nkind = \"static\"\nfollows_from = []\n", "x");
        assert!(c.validate().is_err());
    }

    #[test]
    fn static_case_with_expectation_is_valid() {
        let text = "id = \"7.1\"\nkind = \"static\"\nfollows_from = [\"7.1\"]\n\
                    [static]\nverdict = \"warning\"\nwarnings = [\"shadowed_builtin\"]\n";
        let c = with_program(text, "x");
        c.validate().unwrap();
        assert_eq!(c.static_expect.unwrap().verdict, Verdict::Warning);
    }

    #[test]
    fn empty_program_is_invalid() {
        let c = with_program(EXAMPLE, "  \n");
        assert!(c.validate().is_err());
    }

    #[test]
    fn unknown_field_is_rejected() {
        assert!(toml::from_str::<Case>(&format!("expect = 1\n{EXAMPLE}")).is_err());
        // The program lives in its own file.
        assert!(toml::from_str::<Case>(&format!("program = \"x\"\n{EXAMPLE}")).is_err());
    }

    #[test]
    fn markers() {
        let program = "a\nb  //~ error\nc //~error\nd //~ warning\n";
        assert_eq!(error_markers(program), [2, 3]);
        assert_eq!(error_markers("/* x  //~ error\n"), [1]);
    }

    #[test]
    fn expected_path_pads() {
        assert_eq!(expected_path("5.6".parse().unwrap()), "ch05/tv-5-06.toml");
        assert_eq!(
            expected_path("11.27".parse().unwrap()),
            "ch11/tv-11-27.toml"
        );
    }

    #[test]
    fn loads_cases_and_ignores_top_level_files() {
        let dir = temp_dir("loads");
        write(&dir, "ch05/tv-5-06.toml", EXAMPLE);
        write(&dir, "ch05/tv-5-06.jobo", PROGRAM);
        write(&dir, "pending.toml", "vectors = []\n");
        let cases = load_cases(&dir).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].0, "ch05/tv-5-06.toml");
    }

    #[test]
    fn misnamed_file_is_an_error() {
        let dir = temp_dir("misnamed");
        write(&dir, "ch05/tv-5-07.toml", EXAMPLE);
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
        write(&dir, "ch05/tv-5-06.toml", EXAMPLE);
        write(&dir, "ch05/tv-5-06.jobo", PROGRAM);
        write(&dir, "ch05/tv-5-06b.toml", EXAMPLE);
        write(&dir, "ch05/tv-5-06b.jobo", PROGRAM);
        assert!(load_cases(&dir).is_err());
    }
}
