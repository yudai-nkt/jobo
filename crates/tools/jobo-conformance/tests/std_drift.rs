//! The drift check between ch. 9's library source and `std/`.

use std::path::PathBuf;

use jobo_conformance::stdlib::{StdDrift, check, check_tree, expected_modules};

const CH9: &str = "\
### Rule 9.2: Doing nothing

```std.behaviors
export behavior noop() { }
```

An example, not library source:

```
K0 => noop();
```

```std.tap_hold
export type Verdict = Tapped | Held;
```

```std.behaviors
export behavior two() {
  noop();
}
```

US host layout:

| character | host key | Shift | | character | host key | Shift |
|:-:|---|:-:|-|:-:|---|:-:|
| `!` | `N1` | yes | | `-` | `Minus` | no |
| `\\|` | `Backslash` | yes | | `` ` `` | `Grave` | no |

JIS host layout (a note):

| character | host key | Shift | | character | host key | Shift |
|:-:|---|:-:|-|:-:|---|:-:|
| `?` | `Slash` | yes | | | | |
";

const CH11: &str = "\
## Appendix: host-layout constant names

| char | name | | char | name | | char | name |
|:---:|---|-|:---:|---|-|:---:|---|
| `!` | `Exclamation` | | `-` | `Minus` | | `\\|` | `Bar` |
| `` ` `` | `Grave` | | `?` | `Question` | | `¥` | `Yen` (`jis` only) |
";

fn module<'a>(m: &'a [(String, String)], name: &str) -> &'a str {
    &m.iter().find(|(n, _)| n == name).expect(name).1
}

#[test]
fn a_module_is_its_marked_blocks_in_order() {
    let m = expected_modules(CH9, CH11).unwrap();
    assert_eq!(
        module(&m, "behaviors"),
        "export behavior noop() { }\n\nexport behavior two() {\n  noop();\n}\n"
    );
    assert_eq!(
        module(&m, "tap_hold"),
        "export type Verdict = Tapped | Held;\n"
    );
}

#[test]
fn host_layout_modules_are_rendered_from_the_tables() {
    let m = expected_modules(CH9, CH11).unwrap();
    assert_eq!(
        module(&m, "us"),
        "export const Exclamation: KeyIntent = LShift + HostKey.N1;  // !\n\
         export const Minus: KeyIntent = intent(HostKey.Minus, suppress: #{LShift, RShift});  // -\n\
         export const Bar: KeyIntent = LShift + HostKey.Backslash;  // |\n\
         export const Grave: KeyIntent = intent(HostKey.Grave, suppress: #{LShift, RShift});  // `\n"
    );
    assert_eq!(
        module(&m, "jis"),
        "export const Question: KeyIntent = LShift + HostKey.Slash;  // ?\n"
    );
}

fn file(name: &str, body: &str) -> (String, String) {
    (
        name.into(),
        format!("// The module `std.{name}`.\n// Generated; keep in step.\n\n{body}"),
    )
}

#[test]
fn a_file_equal_to_its_module_has_no_drift() {
    let expected = vec![("a".to_string(), "const A = 1;\n".to_string())];
    assert_eq!(check(&expected, &[file("a", "const A = 1;\n")]), []);
}

#[test]
fn the_first_differing_line_is_reported_with_its_file_line() {
    let expected = vec![("a".to_string(), "const A = 1;\nconst B = 2;\n".to_string())];
    assert_eq!(
        check(&expected, &[file("a", "const A = 1;\nconst B = 3;\n")]),
        [StdDrift::Differs {
            module: "a".into(),
            line: 5,
            spec: Some("const B = 2;".into()),
            std: Some("const B = 3;".into()),
        }]
    );
    assert_eq!(
        check(&expected, &[file("a", "const A = 1;\n")]),
        [StdDrift::Differs {
            module: "a".into(),
            line: 5,
            spec: Some("const B = 2;".into()),
            std: None,
        }]
    );
}

#[test]
fn missing_and_extra_files_are_reported() {
    let expected = vec![("a".to_string(), "const A = 1;\n".to_string())];
    assert_eq!(
        check(&expected, &[file("b", "const B = 1;\n")]),
        [
            StdDrift::MissingFile { module: "a".into() },
            StdDrift::ExtraFile { module: "b".into() },
        ]
    );
}

#[test]
fn drift_messages_name_the_file() {
    let d = StdDrift::Differs {
        module: "tap_hold".into(),
        line: 7,
        spec: Some("x".into()),
        std: None,
    };
    assert_eq!(
        d.to_string(),
        "std/tap_hold.jobo: line 7 is `(no line)`, ch. 9 has `x`"
    );
}

#[test]
fn the_repository_std_matches_chapter_9() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let drifts = check_tree(&root.join("docs/spec"), &root.join("std")).unwrap();
    let shown: Vec<String> = drifts.iter().map(|d| d.to_string()).collect();
    assert!(drifts.is_empty(), "{shown:#?}");
}
