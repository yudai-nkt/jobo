//! Timelines are KDL. Rule 11.21 says that every timeline is a valid KDL
//! document, and that KDL reads it as the same nodes as Jobo does. Two
//! checks test this on every timeline in the repository:
//!
//! 1. The reference `kdl` crate parses it.
//! 2. Jobo's reader reads it without a diagnostic. Both results are then
//!    mapped to one plain form, [`T`], and the two forms must be equal.
//!    They must agree on:
//!    - each node's name;
//!    - its arguments, in order;
//!    - its properties, names and values, in order;
//!    - whether it has children, and the children themselves.
//!
//!    A value is either a word or a number of milliseconds. A KDL
//!    identifier or string, and a Jobo word or value path, are words. A
//!    KDL integer or decimal, and a Jobo time, are numbers.
//!
//! Check 2 does not constrain Jobo's own syntax tree (µs times, value
//! paths as expressions), spans, diagnostics or error recovery. It drops
//! KDL's distinctions between integer and decimal, and between identifier
//! and string. Type annotations are not compared. The check goes one way
//! only: Jobo reads a subset of KDL, so `kdl` may accept text Jobo refuses.
//! `conformance/README.md` ("KDL check") describes all of this.
//!
//! The case files `conformance/**/*.kdl` are KDL too (they hold strings,
//! which a timeline does not), so they take part in the first check only.
//! Timelines come from the spec's ```kdl blocks and from the `scenario`
//! blocks in its other code fences, and from the `.jobo` files of the
//! suite, and from the ```kdl blocks of `docs/implementation`, which are
//! read as scenario timelines. `conformance/README.md` and the design
//! documents are not read.

use std::fs;
use std::path::{Path, PathBuf};

use jobo_syntax::ast::{ExprKind, Node, NodeValue, TopItem};
use jobo_syntax::{TimelineMode, parse_module, parse_timeline};
use kdl::{KdlDocument, KdlNode, KdlValue};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// A piece of KDL text and where it came from.
struct Source {
    origin: String,
    text: String,
}

// ---- Finding the timelines ----

/// One fenced block of a chapter, whatever its tag.
struct Fence {
    /// The line of the block's first line of code, counting from 1.
    line: usize,
    tag: String,
    body: String,
}

/// Every fenced block of one chapter. A fence this scanner does not
/// understand is an error, not a skipped block.
///
/// `examples::example_blocks` and `spec::read_spec` are not used: the
/// first reads chapters 3-11 and leaves out negative examples, the second
/// reads dynamic vectors only. This check needs every block, ch. 2's
/// notation examples included.
fn fences(file: &str, text: &str) -> Result<Vec<Fence>, String> {
    let mut out = Vec::new();
    let mut open: Option<(usize, String, Vec<&str>)> = None;
    for (n, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let t = line.trim_start();
        if t.starts_with("~~~") || t.starts_with("````") {
            return Err(format!(
                "{file}:{}: a fence this check does not read",
                n + 1
            ));
        }
        if t.starts_with('>') && t.trim_start_matches('>').trim_start().starts_with("```") {
            return Err(format!("{file}:{}: a fence in a blockquote", n + 1));
        }
        match (&mut open, t.strip_prefix("```")) {
            (None, Some(tag)) => open = Some((n + 1, tag.trim().to_string(), Vec::new())),
            (Some(_), Some(rest)) => {
                if !rest.trim().is_empty() {
                    return Err(format!("{file}:{}: a closing fence with text", n + 1));
                }
                let (first, tag, lines) = open.take().unwrap();
                if tag != "kdl" && tag.starts_with("kdl") {
                    return Err(format!("{file}:{first}: tag `{tag}` looks like kdl"));
                }
                out.push(Fence {
                    line: first + 1,
                    tag,
                    body: lines.join("\n"),
                });
            }
            (Some((_, _, lines)), None) => lines.push(line),
            (None, None) => {}
        }
    }
    if let Some((first, _, _)) = open {
        return Err(format!("{file}:{first}: a fence is never closed"));
    }
    Ok(out)
}

/// The ` ```kdl ` blocks of one chapter.
fn kdl_blocks(file: &str, text: &str) -> Result<Vec<Source>, String> {
    Ok(fences(file, text)?
        .into_iter()
        .filter(|f| f.tag == "kdl")
        .map(|f| Source {
            origin: format!("{file}:{}", f.line),
            text: f.body,
        })
        .collect())
}

/// How many ` ```kdl ` fences `text` has, by a scan that shares nothing
/// with [`fences`]: the lines that start with the tag after indentation.
fn kdl_fence_lines(text: &str) -> usize {
    text.lines()
        .filter(|l| l.trim_start().starts_with("```kdl"))
        .count()
}

/// How many `scenario <name> {` lines `text` has, by a plain line scan
/// that does not use the parser.
fn scenario_lines(text: &str) -> usize {
    text.lines()
        .filter(|l| {
            let mut w = l.split_whitespace();
            w.next() == Some("scenario")
                && w.next().is_some()
                && w.next().is_some_and(|b| b.starts_with('{'))
        })
        .count()
}

fn files_under(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            files_under(&p, ext, out);
        } else if p.extension().is_some_and(|e| e == ext) {
            out.push(p);
        }
    }
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap().display().to_string()
}

/// The timeline of every `scenario` block of `src` (a module), as the
/// source text of its span. The number found must equal the plain line
/// count: a scenario the parser drops (an elided item) is an error here,
/// not a missing check.
fn scenarios_in(origin: &str, src: &str) -> Result<Vec<Source>, String> {
    let parsed = parse_module(src);
    // A module with syntax errors elsewhere (a negative case) still has
    // its timelines: the tree is complete, and a bad timeline would fail
    // the checks.
    let mut out = Vec::new();
    for item in &parsed.tree.items {
        if let TopItem::Scenario(s) = item {
            let span = s.timeline.span;
            out.push(Source {
                origin: format!("{origin} scenario {}", s.name.text),
                text: src[span.start as usize..span.end as usize].to_string(),
            });
        }
    }
    let lines = scenario_lines(src);
    if out.len() != lines {
        return Err(format!(
            "{origin}: {lines} scenario lines, {} scenarios read",
            out.len()
        ));
    }
    Ok(out)
}

/// The timelines of the scenarios of the `.jobo` files under `dir` (only
/// those directly in it when `only_top`).
fn scenario_timelines(root: &Path, dir: &Path, only_top: bool) -> Result<Vec<Source>, String> {
    let mut files = Vec::new();
    if only_top {
        for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|e| e == "jobo") {
                files.push(p);
            }
        }
        files.sort();
    } else {
        files_under(dir, "jobo", &mut files);
    }
    let mut out = Vec::new();
    for f in files {
        let src = fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        out.extend(scenarios_in(&rel(root, &f), &src)?);
    }
    Ok(out)
}

struct Found {
    /// The ` ```kdl ` blocks of the spec.
    spec: Vec<Source>,
    /// The timelines of the `scenario` blocks in the spec's code fences,
    /// whatever their tag.
    spec_scenarios: Vec<Source>,
    /// The ` ```kdl ` blocks of `docs/implementation`.
    implementation: Vec<Source>,
    cases: Vec<Source>,
    conformance: Vec<Source>,
    std: Vec<Source>,
    programs: Vec<Source>,
}

fn find(root: &Path) -> Result<Found, String> {
    let mut spec = Vec::new();
    let mut spec_scenarios = Vec::new();
    let mut chapters = Vec::new();
    files_under(&root.join("docs/spec"), "md", &mut chapters);
    for c in &chapters {
        let text = fs::read_to_string(c).map_err(|e| format!("{}: {e}", c.display()))?;
        let file = rel(root, c);
        spec.extend(kdl_blocks(&file, &text)?);
        for f in fences(&file, &text)? {
            let at = format!("{file}:{}", f.line);
            if matches!(f.tag.as_str(), "text" | "ebnf" | "mermaid") {
                // Not Jobo code (TV 11.1 skips them too); a scenario in
                // one would be hidden, so there must be none.
                if scenario_lines(&f.body) != 0 {
                    return Err(format!("{at}: a scenario in a `{}` block", f.tag));
                }
            } else if f.tag != "kdl" {
                spec_scenarios.extend(scenarios_in(&at, &f.body)?);
            }
        }
    }
    let mut implementation = Vec::new();
    let mut notes = Vec::new();
    files_under(&root.join("docs/implementation"), "md", &mut notes);
    for c in &notes {
        let text = fs::read_to_string(c).map_err(|e| format!("{}: {e}", c.display()))?;
        implementation.extend(kdl_blocks(&rel(root, c), &text)?);
    }
    let mut cases = Vec::new();
    let mut paths = Vec::new();
    files_under(&root.join("conformance"), "kdl", &mut paths);
    for p in paths {
        cases.push(Source {
            origin: rel(root, &p),
            text: fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?,
        });
    }
    Ok(Found {
        spec,
        spec_scenarios,
        implementation,
        cases,
        conformance: scenario_timelines(root, &root.join("conformance"), false)?,
        std: scenario_timelines(root, &root.join("std"), false)?,
        programs: scenario_timelines(
            root,
            &root.join("crates/tools/jobo-cli/tests/programs"),
            true,
        )?,
    })
}

/// The number of ` ```kdl ` fences under `docs/<dir>`, counted without
/// the scanner or `find`.
fn kdl_fences_in(root: &Path, dir: &str) -> usize {
    let mut chapters = Vec::new();
    files_under(&root.join("docs").join(dir), "md", &mut chapters);
    chapters
        .iter()
        .map(|c| kdl_fence_lines(&fs::read_to_string(c).unwrap()))
        .sum()
}

// ---- The two readings ----

/// A value as both readers can state it: a word or a number.
#[derive(Debug, Clone, PartialEq)]
enum V {
    Word(String),
    /// A time in milliseconds.
    Num(f64),
}

#[derive(Debug, Clone, PartialEq)]
struct T {
    name: String,
    args: Vec<V>,
    props: Vec<(String, V)>,
    children: Option<Vec<T>>,
}

fn kdl_value(v: &KdlValue) -> Result<V, String> {
    match v {
        KdlValue::String(s) => Ok(V::Word(s.clone())),
        // An integer (`120`) and a decimal (`0.5`) are both a number of
        // milliseconds; Jobo reads either as a time, so both map to f64.
        KdlValue::Integer(i) => Ok(V::Num(*i as f64)),
        KdlValue::Float(f) => Ok(V::Num(*f)),
        other => Err(format!("a value Jobo's timelines do not have: {other:?}")),
    }
}

fn kdl_tree(n: &KdlNode) -> Result<T, String> {
    let mut args = Vec::new();
    let mut props = Vec::new();
    for e in n.entries() {
        let v = kdl_value(e.value())?;
        match e.name() {
            Some(k) => props.push((k.value().to_string(), v)),
            None => args.push(v),
        }
    }
    let children = match n.children() {
        Some(d) => Some(d.nodes().iter().map(kdl_tree).collect::<Result<_, _>>()?),
        None => None,
    };
    Ok(T {
        name: n.name().value().to_string(),
        args,
        props,
        children,
    })
}

fn path_text(e: &jobo_syntax::ast::Expr) -> Result<String, String> {
    match &e.kind {
        ExprKind::Name(n) => Ok(n.text.clone()),
        ExprKind::Field { expr, name } => Ok(format!("{}.{}", path_text(expr)?, name.text)),
        k => Err(format!("not a value path: {k:?}")),
    }
}

fn jobo_value(v: &NodeValue) -> Result<V, String> {
    match v {
        NodeValue::Word(e) => Ok(V::Word(path_text(e)?)),
        NodeValue::Time { micros, .. } => Ok(V::Num(*micros as f64 / 1000.0)),
    }
}

fn jobo_tree(n: &Node) -> Result<T, String> {
    Ok(T {
        name: n.name.text.clone(),
        args: n.args.iter().map(jobo_value).collect::<Result<_, _>>()?,
        props: n
            .props
            .iter()
            .map(|(k, v)| Ok((k.text.clone(), jobo_value(v)?)))
            .collect::<Result<_, String>>()?,
        children: match &n.children {
            Some(c) => Some(c.iter().map(jobo_tree).collect::<Result<_, _>>()?),
            None => None,
        },
    })
}

fn same_value(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Num(x), V::Num(y)) => (x - y).abs() < 1e-9,
        _ => a == b,
    }
}

/// Where the two trees differ, if they do.
fn difference(a: &T, b: &T) -> Option<String> {
    let name = &a.name;
    if a.name != b.name {
        return Some(format!("node `{}` against `{}`", a.name, b.name));
    }
    if a.args.len() != b.args.len() || !a.args.iter().zip(&b.args).all(|(x, y)| same_value(x, y)) {
        return Some(format!(
            "`{name}` arguments {:?} against {:?}",
            a.args, b.args
        ));
    }
    if a.props.len() != b.props.len()
        || !a
            .props
            .iter()
            .zip(&b.props)
            .all(|(x, y)| x.0 == y.0 && same_value(&x.1, &y.1))
    {
        return Some(format!(
            "`{name}` properties {:?} against {:?}",
            a.props, b.props
        ));
    }
    match (&a.children, &b.children) {
        (None, None) => None,
        (Some(x), Some(y)) => forest_difference(x, y),
        (x, y) => Some(format!(
            "`{name}` children {:?} against {:?}",
            x.is_some(),
            y.is_some()
        )),
    }
}

fn forest_difference(a: &[T], b: &[T]) -> Option<String> {
    if a.len() != b.len() {
        return Some(format!("{} nodes against {}", a.len(), b.len()));
    }
    a.iter().zip(b).find_map(|(x, y)| difference(x, y))
}

/// Check 1: `kdl` reads the text.
fn is_kdl(s: &Source) -> Result<(), String> {
    KdlDocument::parse_v2(&s.text)
        .map(|_| ())
        .map_err(|e| format!("{}: not KDL: {e}", s.origin))
}

/// Check 2: Jobo's reader (vector mode, the superset) and `kdl` build the
/// same tree.
fn same_tree(s: &Source) -> Result<(), String> {
    same_tree_in(s, TimelineMode::Vector)
}

/// Check 2 in one mode: the one a block's own kind needs.
fn same_tree_in(s: &Source, mode: TimelineMode) -> Result<(), String> {
    let at = |m: String| format!("{}: {m}", s.origin);
    let doc = KdlDocument::parse_v2(&s.text).map_err(|e| at(format!("not KDL: {e}")))?;
    let reference = doc
        .nodes()
        .iter()
        .map(kdl_tree)
        .collect::<Result<Vec<_>, _>>()
        .map_err(at)?;
    let parsed = parse_timeline(&s.text, mode);
    if !parsed.diagnostics.is_empty() {
        let first = &parsed.diagnostics[0];
        return Err(at(format!(
            "Jobo does not read it: {} ({} diagnostics)",
            first.render(&s.text),
            parsed.diagnostics.len()
        )));
    }
    let ours = parsed
        .tree
        .nodes
        .iter()
        .map(jobo_tree)
        .collect::<Result<Vec<_>, _>>()
        .map_err(at)?;
    match forest_difference(&reference, &ours) {
        None => Ok(()),
        Some(d) => Err(at(format!("the readers differ: {d}"))),
    }
}

fn all_of(found: &Found) -> Vec<&Source> {
    found
        .spec
        .iter()
        .chain(&found.spec_scenarios)
        .chain(&found.implementation)
        .chain(&found.conformance)
        .chain(&found.std)
        .chain(&found.programs)
        .collect()
}

fn failures(sources: &[&Source], check: fn(&Source) -> Result<(), String>) -> Vec<String> {
    sources.iter().filter_map(|s| check(s).err()).collect()
}

// ---- The checks on the repository ----

/// The guards against a walk that finds nothing: the spec's kdl blocks
/// equal an independent fence count, and there are scenarios to check.
/// (No total is written down: a new vector must not break this test.)
fn assert_walks_are_not_vacuous(root: &Path, found: &Found) {
    assert!(!found.spec.is_empty(), "no kdl block in the spec");
    assert_eq!(found.spec.len(), kdl_fences_in(root, "spec"), "kdl fences");
    assert!(
        !found.implementation.is_empty(),
        "no kdl block in docs/implementation"
    );
    assert_eq!(
        found.implementation.len(),
        kdl_fences_in(root, "implementation"),
        "kdl fences in docs/implementation"
    );
    assert!(
        !found.spec_scenarios.is_empty() || !found.conformance.is_empty(),
        "no scenario in the spec or conformance/"
    );
    assert!(!found.cases.is_empty(), "no case file");
    // Each scenario count equals a line scan, per module (scenarios_in).
}

#[test]
fn every_timeline_is_kdl() {
    let root = root();
    let found = find(&root).unwrap();
    assert_walks_are_not_vacuous(&root, &found);
    let mut bad = failures(&all_of(&found), is_kdl);
    bad.extend(found.cases.iter().filter_map(|s| is_kdl(s).err()));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    eprintln!(
        "kdl: {} spec blocks, {} spec scenarios, {} case files, scenario timelines: {} conformance, {} std, {} programs",
        found.spec.len(),
        found.spec_scenarios.len(),
        found.cases.len(),
        found.conformance.len(),
        found.std.len(),
        found.programs.len()
    );
}

#[test]
fn both_parsers_read_the_same_tree() {
    let root = root();
    let found = find(&root).unwrap();
    assert_walks_are_not_vacuous(&root, &found);
    let bad = failures(&all_of(&found), same_tree);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // The implementation notes' blocks are scenario timelines.
    let bad: Vec<String> = found
        .implementation
        .iter()
        .filter_map(|s| same_tree_in(s, TimelineMode::Scenario).err())
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- The checks themselves fail on bad data ----

fn src(text: &str) -> Source {
    Source {
        origin: "x".into(),
        text: text.into(),
    }
}

#[test]
fn a_block_that_is_not_kdl_fails_both_checks() {
    // A node that is not closed, and a name KDL reads but Jobo does not.
    assert!(is_kdl(&src("at 0 { kb A ")).is_err());
    assert!(same_tree(&src("at 0 { kb A ")).is_err());
    assert!(is_kdl(&src("at 0 { kb{A} }")).is_ok());
    assert!(same_tree(&src("at 0 { kb{A} }")).is_err());
    assert!(is_kdl(&src("at 0 { kb A }")).is_ok());
    assert!(same_tree(&src("at 0 { kb A }")).is_ok());
}

#[test]
fn a_difference_between_the_trees_is_found() {
    // Jobo reads times as microseconds: both of these are one number.
    assert!(same_tree(&src("at 25.001 { press K0 }\nat 120 { }")).is_ok());
    let a = T {
        name: "at".into(),
        args: vec![V::Num(1.0)],
        props: vec![],
        children: None,
    };
    let mut b = a.clone();
    b.args = vec![V::Num(1.5)];
    assert!(difference(&a, &b).is_some());
    let mut c = a.clone();
    c.props = vec![("arrives".into(), V::Num(1.0))];
    assert!(difference(&a, &c).is_some());
    let mut d = a.clone();
    d.children = Some(vec![]);
    assert!(difference(&a, &d).is_some());
    assert!(difference(&a, &a).is_none());
}

#[test]
fn the_fence_scanner_counts_and_refuses() {
    let md = "x\n\n  ```kdl\r\n  at 0 { }\r\n  ```\r\n\n```kdl\nat 1 { }\n```\n```text\nat\n```\n";
    let b = kdl_blocks("a.md", md).unwrap();
    assert_eq!(b.len(), 2);
    assert_eq!(b[0].origin, "a.md:4");
    assert_eq!(b[1].text, "at 1 { }");
    for bad in [
        "````kdl\nat 0 { }\n````\n",
        "~~~kdl\nat 0 { }\n~~~\n",
        "> ```kdl\n> at 0 { }\n> ```\n",
        "```kdl\nat 0 { }\n",
        "```kdl extra\nat 0 { }\n```\n",
    ] {
        assert!(kdl_blocks("a.md", bad).is_err(), "{bad:?}");
    }
}

#[test]
fn scenario_timelines_are_found_by_the_parser() {
    let dir = std::env::temp_dir().join(format!("jobo-kdl-test-{}", std::process::id()));
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(
        dir.join("sub/a.jobo"),
        "scenario s {\n  at 0 { press K0 }\n}\nconst A = 1;\n",
    )
    .unwrap();
    fs::write(dir.join("b.jobo"), "const B = 2;\n").unwrap();
    let r = scenario_timelines(&dir, &dir, false);
    let top = scenario_timelines(&dir, &dir, true);
    fs::remove_dir_all(&dir).unwrap();
    let found = r.unwrap();
    assert_eq!(found.len(), 1);
    assert!(found[0].text.contains("at 0 { press K0 }"));
    assert!(same_tree(&found[0]).is_ok());
    assert!(top.unwrap().is_empty());
}

#[test]
fn a_broken_tree_fails_the_checks() {
    let dir = std::env::temp_dir().join(format!("jobo-kdl-broken-{}", std::process::id()));
    fs::create_dir_all(dir.join("docs/spec")).unwrap();
    fs::create_dir_all(dir.join("docs/implementation")).unwrap();
    fs::create_dir_all(dir.join("conformance/ch05")).unwrap();
    fs::create_dir_all(dir.join("std")).unwrap();
    fs::create_dir_all(dir.join("crates/tools/jobo-cli/tests/programs")).unwrap();
    fs::write(
        dir.join("docs/spec/05-a.md"),
        "```kdl\nat 0 { kb A }\n```\n\n```kdl\nat 0 { kb{A} }\n```\n\n```kdl\nat 0 { kb A \n```\n",
    )
    .unwrap();
    fs::write(
        dir.join("conformance/ch05/tv.jobo"),
        "scenario s {\n  at 0 { press K0 }\n  at 5 { press K0 press K1 }\n}\n",
    )
    .unwrap();
    let found = find(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let found = found.unwrap();
    assert_eq!(found.spec.len(), 3);
    assert_eq!(found.conformance.len(), 1);
    let all = all_of(&found);
    // Only the unclosed block is not KDL.
    assert_eq!(failures(&all, is_kdl).len(), 1);
    // That one, `kb{A}` (KDL, but not Jobo's) and the node with two inputs.
    assert_eq!(failures(&all, same_tree).len(), 3);
}

#[test]
fn a_scenario_the_parser_drops_is_an_error() {
    let ok = "scenario s {\n  at 0 { press K0 }\n}\n";
    assert_eq!(scenarios_in("m", ok).unwrap().len(), 1);
    // The line scan sees a scenario the parser does not (in a comment).
    let hidden = "/*\nscenario s {\n*/\n";
    assert!(scenarios_in("m", hidden).is_err());
    assert_eq!(
        scenario_lines("  scenario a {\nscenario b{\nscenario c\n"),
        1
    );
}

#[test]
fn scenarios_in_any_fence_are_found() {
    let dir = std::env::temp_dir().join(format!("jobo-kdl-fences-{}", std::process::id()));
    fs::create_dir_all(dir.join("docs/spec")).unwrap();
    fs::create_dir_all(dir.join("docs/implementation")).unwrap();
    for d in ["conformance", "std", "crates/tools/jobo-cli/tests/programs"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
    fs::write(
        dir.join("docs/spec/06-a.md"),
        "```\nscenario s {\n  at 0 { press K0 }\n}\n```\n\n```kdl\nat 0 { kb A }\n```\n",
    )
    .unwrap();
    let found = find(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let found = found.unwrap();
    assert_eq!(found.spec.len(), 1);
    assert_eq!(found.spec_scenarios.len(), 1);
    assert!(same_tree(&found.spec_scenarios[0]).is_ok());
}
