//! Timelines (Rule 11.21): the node reader and scenario mode.
// Tests may format; the rule (clippy.toml) is for the library.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use jobo_syntax::ast::{At, Expected, Expr, ExprKind, NodeValue, TestInput, Timeline};
use jobo_syntax::{DiagKind, Diagnostic, Parse, TimelineMode, VECTOR_NODES, parse_timeline};

fn scenario(src: &str) -> Parse<Timeline> {
    parse_timeline(src, TimelineMode::Scenario)
}

/// The timeline of `src`, which must have no diagnostics.
fn ok(src: &str) -> Timeline {
    let p = scenario(src);
    assert!(
        p.diagnostics.is_empty(),
        "{src:?}: {:#?}",
        messages(src, &p.diagnostics)
    );
    p.tree
}

fn messages(src: &str, d: &[Diagnostic]) -> Vec<String> {
    d.iter()
        .map(|d| format!("{}: {}", d.code(), d.render(src)))
        .collect()
}

/// The single diagnostic of `src`.
fn one_error(src: &str) -> DiagKind {
    let p = scenario(src);
    assert_eq!(
        p.diagnostics.len(),
        1,
        "{src:?}: {:#?}",
        messages(src, &p.diagnostics)
    );
    p.diagnostics[0].kind
}

fn path(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Name(n) => n.text.clone(),
        ExprKind::Field { expr, name } => format!("{}.{}", path(expr), name.text),
        k => panic!("not a value path: {k:?}"),
    }
}

fn input(i: &TestInput) -> String {
    match i {
        TestInput::Press(k) => format!("press {}", path(k)),
        TestInput::Release(k) => format!("release {}", path(k)),
        TestInput::Step { encoder, cw } => {
            format!("step {} {}", path(encoder), if *cw { "cw" } else { "ccw" })
        }
        TestInput::Led { led, on } => {
            format!("led {} {}", path(led), if *on { "on" } else { "off" })
        }
        TestInput::Suspend => "suspend".into(),
        TestInput::Resume => "resume".into(),
    }
}

fn output(e: &Expected) -> String {
    let names = |v: &Vec<Expr>| {
        v.iter()
            .map(|e| format!(" {}", path(e)))
            .collect::<String>()
    };
    match e {
        Expected::Kb(v) => format!("kb{}", names(v)),
        Expected::Cc(v) => format!("cc{}", names(v)),
        Expected::Ind { indicator, on } => {
            format!("ind {} {}", path(indicator), if *on { "on" } else { "off" })
        }
        Expected::Bootloader(None) => "bootloader".into(),
        Expected::Bootloader(Some(h)) => format!("bootloader {}", path(h)),
        Expected::Reset => "reset".into(),
    }
}

/// An `at` node as one line: `<µs>: inputs | outputs`.
fn line(at: &At) -> String {
    let ins: Vec<String> = at.inputs.iter().map(input).collect();
    let outs: Vec<String> = at.expect.iter().map(output).collect();
    format!("{}: {} | {}", at.time, ins.join("; "), outs.join("; "))
}

fn lines(src: &str) -> Vec<String> {
    ok(src).ats.iter().map(line).collect()
}

#[test]
fn ats_inputs_and_expect() {
    let p = scenario("at 0 { press K0 }\nat 200 {\n  release K0\n  expect { kb A; kb }\n}");
    assert!(p.diagnostics.is_empty(), "{:#?}", p.diagnostics);
    assert_eq!(p.tree.ats.len(), 2);
    assert_eq!(p.tree.ats[1].time, 200_000);
    assert_eq!(p.tree.ats[1].inputs.len(), 1);
    assert_eq!(p.tree.ats[1].expect.len(), 2); // kb A, then the empty kb
    assert_eq!(p.tree.nodes.len(), 2);
    assert_eq!(
        lines("at 0 { press K0 }\nat 200 {\n  release K0\n  expect { kb A; kb }\n}"),
        ["0: press K0 | ", "200000: release K0 | kb A; kb"]
    );
}

#[test]
fn spans() {
    let src = "at 25.001 { press K0 }";
    let t = ok(src);
    let at = &t.ats[0];
    assert_eq!(
        &src[at.time_span.start as usize..at.time_span.end as usize],
        "25.001"
    );
    assert_eq!(&src[at.span.start as usize..at.span.end as usize], src);
    let node = &t.nodes[0];
    assert_eq!(node.name.text, "at");
    match &node.args[..] {
        [NodeValue::Time { micros, .. }] => assert_eq!(*micros, 25_001),
        a => panic!("{a:?}"),
    }
    let children = node.children.as_ref().unwrap();
    assert_eq!(children[0].name.text, "press");
    assert_eq!(t.span.start, 0);
    assert_eq!(t.span.end as usize, src.len());
}

#[test]
fn fractional_times() {
    assert_eq!(ok("at 0.5 { press K0 }").ats[0].time, 500);
    assert_eq!(ok("at 25.001 { press K0 }").ats[0].time, 25_001);
    assert_eq!(ok("at 25.05 { press K0 }").ats[0].time, 25_050);
    assert_eq!(ok("at 7.000 { press K0 }").ats[0].time, 7_000);
}

#[test]
fn bad_times() {
    for src in [
        "at 1.0001 { press K0 }",
        "at 1_000 { press K0 }",
        "at 1 .5 { press K0 }",
        "at 1. 5 { press K0 }",
        "at 1.5_0 { press K0 }",
        "at 1. { press K0 }",
        "at 200ms { press K0 }",
        "at 1.5ms { press K0 }",
    ] {
        assert_eq!(one_error(src), DiagKind::BadTime, "{src:?}");
    }
    assert!(matches!(
        one_error("at -1 { press K0 }"),
        DiagKind::Expected {
            what: jobo_syntax::What::Time,
            ..
        }
    ));
}

#[test]
fn the_latest_time_is_int_max() {
    // Int.MAX = 2147483647 (Rule 11.6).
    assert_eq!(
        ok("at 2147483647.999 { press K0 }").ats[0].time,
        2_147_483_647_999
    );
    assert_eq!(one_error("at 2147483648 { press K0 }"), DiagKind::BadTime);
    assert_eq!(
        one_error("at 99999999999999999999999 { press K0 }"),
        DiagKind::BadTime
    );
}

#[test]
fn two_nodes_on_one_line_are_an_error() {
    let p = scenario("at 0 { press K0 release K1 }");
    assert!(matches!(p.diagnostics[0].kind, DiagKind::NodeEnd));
    assert_eq!(p.diagnostics.len(), 1, "{:#?}", p.diagnostics);
    assert_eq!(
        one_error("at 0 { press K0 } at 1 { press K1 }"),
        DiagKind::NodeEnd
    );
    assert_eq!(one_error("at 0 { suspend resume }"), DiagKind::NodeEnd);
    assert_eq!(
        one_error("at 0 { expect { reset bootloader } }"),
        DiagKind::NodeEnd
    );
}

#[test]
fn a_timeline_keyword_as_an_argument_is_a_node() {
    // Rule 11.5: inside a timeline these words are keywords, never value
    // paths, so each of these is two nodes on one line.
    for (src, at) in [
        ("at 0 { expect { bootloader reset } }", "reset"),
        ("at 0 { expect { kb A kb } }", "kb"),
        ("at 0 { expect { kb A cc } }", "cc"),
        ("at 0 { expect { kb A reset } }", "reset"),
        ("at 0 { expect { cc kb } }", "kb"),
        ("at 0 { expect { ind CapsInd on kb } }", "kb"),
        ("at 0 { press release }", "release"),
        ("at 0 { press at }", "at"),
        ("at 0 { press expect }", "expect"),
        ("at 0 { step E0 led }", "led"),
        ("at 0 { led suspend on }", "suspend"),
        ("at 0 { press K0 step }", "step"),
        ("at 0 { press K0 resume }", "resume"),
        ("at 0 { expect { kb ind } }", "ind"),
        ("at expect { press K0 }", "expect"),
    ] {
        let p = scenario(src);
        assert_eq!(
            p.diagnostics.len(),
            1,
            "{src:?}: {:#?}",
            messages(src, &p.diagnostics)
        );
        let d = &p.diagnostics[0];
        assert_eq!(d.kind, DiagKind::NodeEnd, "{src:?}");
        assert_eq!(
            &src[d.span.start as usize..d.span.end as usize],
            at,
            "{src:?}"
        );
    }
    // The other keywords of a timeline are not value paths either.
    for src in [
        "at 0 { press on }",
        "at 0 { press cw }",
        "at 0 { step ccw cw }",
        "at 0 { led off on }",
        "at 0 { expect { kb on } }",
        "at 0 { expect { bootloader off } }",
        "at 0 { expect { ind deferral_capacity on } }",
    ] {
        assert!(
            matches!(one_error(src), DiagKind::NodeShape { .. }),
            "{src:?}"
        );
    }
    // Vector notation is not part of the language (ch. 2): its words are
    // ordinary names in a scenario's arguments. So are paths.
    assert_eq!(lines("at 0 { press link }"), ["0: press link | "]);
    assert_eq!(
        lines("at 0 { expect { kb std.kb ui.reset } }"),
        ["0:  | kb std.kb ui.reset"]
    );
}

#[test]
fn kdl_keywords_are_not_names() {
    // KDL v2 reads none of these as an identifier.
    for src in [
        "at 0 { press null }",
        "at 0 { press inf }",
        "at 0 { press nan }",
        "at 0 { press true }",
        "at 0 { press false }",
        "at 0 { expect { kb A inf } }",
        "at 0 { expect { kb nan } }",
        "at 0 { expect { bootloader null } }",
        "at 0 { led Caps nan }",
        "null",
        "inf { }",
        "at 0 { nan }",
        "true { }",
        "false",
    ] {
        assert!(
            matches!(one_error(src), DiagKind::KdlKeyword),
            "{src:?}: {:#?}",
            messages(src, &scenario(src).diagnostics)
        );
    }
    for src in ["at 0 { press -inf }", "-inf"] {
        assert_eq!(scenario(src).diagnostics.len(), 1, "{src:?}");
    }
    // In vector mode too.
    for src in [
        "nan { }",
        "physical 0 { closes inf }",
        "at 0 { press K0 arrives=null }",
    ] {
        let p = parse_timeline(src, TimelineMode::Vector);
        assert!(
            matches!(&p.diagnostics[..], [d] if d.kind == DiagKind::KdlKeyword),
            "{src:?}: {:#?}",
            messages(src, &p.diagnostics)
        );
    }
    // A path is an identifier to KDL.
    assert_eq!(
        lines("at 0 { press null.K0; release inf.nan }"),
        ["0: press null.K0; release inf.nan | "]
    );
}

#[test]
fn semicolons_and_newlines_end_nodes() {
    let one = lines("at 0 { press K0; release K1 }");
    assert_eq!(one, ["0: press K0; release K1 | "]);
    assert_eq!(lines("at 0 {\n  press K0\n  release K1\n}"), one);
    assert_eq!(lines("at 0 {\r\n  press K0\r\n  release K1\r\n}\r\n"), one);
    // A carriage return alone is a line break (Rule 11.21).
    assert_eq!(lines("at 0 {\r  press K0\r  release K1\r}"), one);
    assert_eq!(lines("at 0 { press K0;\n release K1; };"), one);
    // A line comment's line feed ends the node.
    assert_eq!(lines("at 0 { press K0 // first\n release K1 }"), one);
    // The last node of the text ends at its end.
    assert_eq!(lines("at 0 { press K0 }\nat 1 { press K1 }").len(), 2);
}

#[test]
fn a_line_break_inside_a_node_ends_it() {
    // `press` alone, then a node `K0`.
    let p = scenario("at 0 {\n  press\n  K0\n}");
    assert!(!p.diagnostics.is_empty());
    assert!(matches!(p.diagnostics[0].kind, DiagKind::NodeShape { .. }));
    // `at 0` alone, then `{`.
    let p = scenario("at 0\n{ press K0 }");
    assert!(!p.diagnostics.is_empty());
    // A newline inside a block comment is not a line break.
    assert_eq!(lines("at 0 { press /* a\n b */ K0 }"), ["0: press K0 | "]);
}

#[test]
fn every_input_and_output_shape() {
    let src = "at 0 {
    press K0
    release ui.K2
    step E0 cw
    step E0 ccw
    led Caps on
    led Caps off
    suspend
    resume
    expect {
        cc VolumeUp
        cc
        ind CapsInd off
        ind CapsInd on
        bootloader
        bootloader RightHalf
        reset
        kb std.A LShift
        kb
    }
}";
    assert_eq!(
        lines(src),
        [
            "0: press K0; release ui.K2; step E0 cw; step E0 ccw; led Caps on; led Caps off; suspend; resume \
          | cc VolumeUp; cc; ind CapsInd off; ind CapsInd on; bootloader; bootloader RightHalf; reset; kb std.A LShift; kb"
        ]
    );
}

#[test]
fn wrong_shapes() {
    for src in [
        "at 0 { press }",
        "at 0 { press K0 K1 }",
        "at 0 { step E0 }",
        "at 0 { step E0 left }",
        "at 0 { led Caps maybe }",
        "at 0 { press K0 { release K0 } }",
        "at 0 { expect { ind CapsInd } }",
        "at 0 { expect { reset K0 } }",
        "at 0 { expect { bootloader LeftHalf RightHalf } }",
        "at 0 { expect K0 { kb } }",
        "at 0 1 { press K0 }",
        "at K0 { press K0 }",
        "at { press K0 }",
        "at 0",
        "at 0 { press K0 arrives=5 }",
    ] {
        assert!(
            matches!(one_error(src), DiagKind::NodeShape { .. }),
            "{src:?}"
        );
    }
}

#[test]
fn expect_is_last_and_single() {
    for src in [
        "at 0 { expect { kb A }; press K0 }",
        "at 0 { press K0; expect { kb A }; expect { kb } }",
        "at 0 { press K0; expect {} }",
        "at 0 { press K0; expect }",
        "at 0 {}",
        "at 0 { }",
    ] {
        assert!(
            matches!(one_error(src), DiagKind::NodeShape { .. }),
            "{src:?}"
        );
    }
    // `expect` alone in an `at` node: a timer's moment.
    assert_eq!(
        lines("at 200 { expect { kb LCtrl } }"),
        ["200000:  | kb LCtrl"]
    );
}

#[test]
fn unknown_and_vector_nodes() {
    assert_eq!(
        one_error("at 0 { tap K0 }"),
        DiagKind::UnknownNode { vector: false }
    );
    assert_eq!(
        one_error("press K0"),
        DiagKind::UnknownNode { vector: false }
    );
    assert_eq!(
        one_error("physical 0 { closes K0 }"),
        DiagKind::UnknownNode { vector: true }
    );
    assert_eq!(
        one_error("at 0 { connect }"),
        DiagKind::UnknownNode { vector: true }
    );
    assert_eq!(
        one_error("at 0 { press K0; expect { kb A }; delivered { kb A } }"),
        DiagKind::UnknownNode { vector: true }
    );
}

#[test]
fn vector_nodes_are_ch_2s() {
    let mut names = VECTOR_NODES.to_vec();
    names.sort();
    assert_eq!(
        names,
        [
            "closed",
            "closes",
            "connect",
            "delivered",
            "detent",
            "discarded",
            "disconnected",
            "either",
            "link",
            "opens",
            "outcome",
            "physical",
            "protocol",
            "skips",
            "start",
        ]
    );
}

#[test]
fn vector_mode_reads_nodes_and_properties() {
    let src = "start { closed K0 }
physical 120.3 { closes K1 }
at 0 { press RA arrives=5 }
at 1 {
    step E0 cw
    expect { cc VolumeUp; cc }
    delivered from=0 to=1 { cc VolumeUp }
}";
    let p = parse_timeline(src, TimelineMode::Vector);
    assert!(
        p.diagnostics.is_empty(),
        "{:#?}",
        messages(src, &p.diagnostics)
    );
    let t = p.tree;
    assert!(t.ats.is_empty());
    assert_eq!(t.nodes.len(), 4);
    match &t.nodes[1].args[..] {
        [NodeValue::Time { micros, .. }] => assert_eq!(*micros, 120_300),
        a => panic!("{a:?}"),
    }
    let press = &t.nodes[2].children.as_ref().unwrap()[0];
    assert_eq!(press.props.len(), 1);
    assert_eq!(press.props[0].0.text, "arrives");
    assert!(matches!(
        press.props[0].1,
        NodeValue::Time { micros: 5000, .. }
    ));
    let delivered = &t.nodes[3].children.as_ref().unwrap()[2];
    assert_eq!(delivered.props.len(), 2);
    assert_eq!(delivered.children.as_ref().unwrap().len(), 1);
}

#[test]
fn empty_timeline() {
    for src in [
        "",
        "   \n",
        "// nothing\n",
        "/* nothing */",
        "// at the end",
    ] {
        let t = ok(src);
        assert!(t.ats.is_empty() && t.nodes.is_empty(), "{src:?}");
    }
}

#[test]
fn comments() {
    assert_eq!(
        lines(
            "// a run\nat 0 { /* first */ press K0 // pressed\n }\n/* then */ at 1 {\n  release K0 /* now */\n  expect { kb A /* a */; kb } // a tap\n}"
        ),
        ["0: press K0 | ", "1000: release K0 | kb A; kb"]
    );
    // Nested block comments (Rule 11.3) and comments in a value's spacing.
    assert_eq!(
        lines("at 0 { press /* a /* b */ c */ K0 }"),
        ["0: press K0 | "]
    );
    // A carriage return just before the line feed that ends a line comment.
    assert_eq!(lines("at 0 { press K0 } // x\r\n"), ["0: press K0 | "]);
    // Non-ASCII text in comments is fine.
    assert_eq!(lines("at 0 { press K0 } // été 日本"), ["0: press K0 | "]);
    // Rule 11.21 forbids KDL line breaks only in line comments.
    assert_eq!(
        lines("at 0 { press K0 } /* a\u{0B}b\u{0C}c\u{85}d\u{2028}e\u{2029}f\rg */"),
        ["0: press K0 | "]
    );
}

#[test]
fn forbidden_characters_in_comments() {
    for (src, c) in [
        ("at 0 { press K0 } // a\u{01}b", '\u{01}'),
        ("at 0 { press K0 } // a\u{2028}b", '\u{2028}'),
        ("at 0 { press K0 } // a\u{2029}b", '\u{2029}'),
        ("at 0 { press K0 } // a\u{0B}b", '\u{0B}'),
        ("at 0 { press K0 } // a\u{0C}b", '\u{0C}'),
        ("at 0 { press K0 } // a\u{85}b", '\u{85}'),
        ("at 0 { press K0 } // a\rb\n", '\r'),
        ("at 0 { press K0 } // a\r", '\r'),
        ("at 0 { press K0 } // a\u{7F}", '\u{7F}'),
        ("at 0 { press K0 } // a\u{FEFF}", '\u{FEFF}'),
        ("at 0 { press K0 } // a\u{200E}", '\u{200E}'),
        ("at 0 { press K0 } // a\u{202A}", '\u{202A}'),
        ("at 0 { press K0 } // a\u{2069}", '\u{2069}'),
        ("at 0 { press K0 } /* a\u{01}b */", '\u{01}'),
        ("at 0 { press K0 } /* a\u{1F}b */", '\u{1F}'),
        ("at 0 { press K0 } /* a\u{00}b */", '\u{00}'),
        ("at 0 { /* \u{08} */ press K0 }", '\u{08}'),
    ] {
        assert_eq!(one_error(src), DiagKind::CommentChar { c }, "{src:?}");
        let d = &scenario(src).diagnostics[0];
        assert_eq!(
            src[d.span.start as usize..d.span.end as usize]
                .chars()
                .collect::<Vec<_>>(),
            [c],
            "{src:?}"
        );
    }
}

#[test]
fn errors_recover_to_the_next_node() {
    let p = scenario(
        "at 0 { press K0 }\nat -1 { press K1 }\nat 2 { press = K2; release K0 }\nat 3 { expect { reset } }",
    );
    let kinds: Vec<_> = p.diagnostics.iter().map(|d| d.kind).collect();
    assert_eq!(kinds.len(), 2, "{kinds:#?}");
    assert_eq!(p.tree.ats.len(), 3);
    assert_eq!(p.tree.ats[1].inputs.len(), 1); // release K0
}

#[test]
fn stray_tokens() {
    assert_eq!(one_error("at 0 { press K0;; }"), DiagKind::ExtraSemicolon);
    assert!(matches!(
        one_error("}"),
        DiagKind::Expected {
            what: jobo_syntax::What::Node,
            ..
        }
    ));
    assert_eq!(one_error("at 0 { press K0"), DiagKind::UnclosedBrace);
    assert!(matches!(
        one_error("at 0 { press std. A }"),
        DiagKind::Expected {
            what: jobo_syntax::What::NameAfterDot,
            ..
        }
    ));
}

#[test]
fn deep_nesting_is_reported() {
    let src = "at 0 ".to_owned() + &"x { ".repeat(400) + &"}".repeat(400);
    let p = parse_timeline(&src, TimelineMode::Vector);
    assert!(
        p.diagnostics
            .iter()
            .any(|d| matches!(d.kind, DiagKind::NestingTooDeep { .. }))
    );
}

#[test]
fn messages_render() {
    for (src, want) in [
        (
            "at 0 { press K0 release K1 }",
            "node_end: expected `;` or a line break before `release`: each node of a timeline ends with one",
        ),
        (
            "at 1.0001 { press K0 }",
            "bad_time: `1.0001` is not a time: a time is milliseconds, a decimal integer without `_` up to `Int.MAX`, optionally followed by `.` and one to three digits, with nothing in between (`200`, `25.001`)",
        ),
        (
            "physical 0 { closes K0 }",
            "unknown_node: `physical` is vector notation (ch. 2), which only the specification's test vectors use; a scenario cannot use it",
        ),
        (
            "at 0 { tap K0 }",
            "unknown_node: `tap` is not a node here: a timeline holds `at` nodes, an `at` node holds inputs then `expect`, and `expect` holds outputs",
        ),
        (
            "at 0 { press K0; expect {} }",
            "node_shape: `expect` comes last in an `at` node, once, and holds at least one output: `expect { kb A }`",
        ),
        (
            "at 0 { press nan }",
            "kdl_keyword: `nan` is a keyword of KDL; a timeline cannot use it as a name",
        ),
        (
            "at 0 { press K0 } // a\u{2028}",
            "comment_char: a comment in a timeline cannot contain U+2028, which KDL reads as a line break",
        ),
    ] {
        let p = scenario(src);
        assert_eq!(messages(src, &p.diagnostics), [want], "{src:?}");
    }
}

// ---- Vector mode ----

fn vector(src: &str) -> Parse<Timeline> {
    parse_timeline(src, TimelineMode::Vector)
}

fn vector_error(src: &str) -> DiagKind {
    let p = vector(src);
    assert_eq!(
        p.diagnostics.len(),
        1,
        "{src:?}: {:#?}",
        messages(src, &p.diagnostics)
    );
    p.diagnostics[0].kind
}

/// The lines that open a ` ```kdl ` block, in any form.
fn kdl_fences(text: &str) -> usize {
    text.lines()
        .filter(|l| l.trim().starts_with("```kdl"))
        .count()
}

/// The ` ```kdl ` blocks of a file's text: fences may be indented and lines
/// may end in CRLF. An info string after `kdl` is not supported and fails.
fn kdl_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        match &mut current {
            None if t.starts_with("```kdl") => {
                assert_eq!(
                    t, "```kdl",
                    "unsupported info string on a kdl fence: {line:?}"
                );
                current = Some(String::new());
            }
            None => {}
            Some(_) if t == "```" => blocks.extend(current.take()),
            Some(b) => {
                b.push_str(line);
                b.push('\n');
            }
        }
    }
    assert!(current.is_none(), "a kdl block is not closed");
    blocks
}

fn spec_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/spec")
}

/// The kdl block of the test vector with this heading, in ch. 4.
fn vector_block(tv: &str) -> String {
    let text = std::fs::read_to_string(spec_dir().join("04-hardware-layer.md")).unwrap();
    let start = text
        .find(&format!("### {tv} "))
        .unwrap_or_else(|| panic!("no {tv}"));
    let section = &text[start..];
    let section = &section[..section[4..].find("\n### ").map_or(section.len(), |i| i + 4)];
    kdl_blocks(section)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no block in {tv}"))
}

#[test]
fn vector_nodes_parse_in_vector_mode() {
    for tv in ["TV 4.18", "TV 4.38"] {
        let src = vector_block(tv);
        let p = vector(&src);
        assert!(
            p.diagnostics.is_empty(),
            "{tv}: {:#?}",
            messages(&src, &p.diagnostics)
        );
        let names: Vec<&str> = p.tree.nodes.iter().map(|n| n.name.text.as_str()).collect();
        assert!(names.contains(&"physical"), "{tv}: {names:?}");
        if tv == "TV 4.38" {
            assert!(names.contains(&"either"), "{tv}: {names:?}");
        }
        assert!(p.tree.ats.is_empty());
    }
}

#[test]
fn vector_nodes_are_named_in_scenario_mode() {
    let src = "physical 0 { closes K0 }";
    let p = scenario(src);
    assert_eq!(p.diagnostics.len(), 1);
    assert_eq!(
        p.diagnostics[0].kind,
        DiagKind::UnknownNode { vector: true }
    );
    assert!(p.diagnostics[0].render(src).contains("vector notation"));
}

#[test]
fn unknown_names_are_errors_in_both_modes() {
    assert_eq!(
        one_error("wiggle K0"),
        DiagKind::UnknownNode { vector: false }
    );
    assert_eq!(
        vector_error("wiggle K0"),
        DiagKind::UnknownNode { vector: false }
    );
    assert_eq!(
        vector_error("physical 0 { wiggle K0 }"),
        DiagKind::UnknownNode { vector: false }
    );
    assert_eq!(
        vector_error("at 0 { press K0; expect { tap } }"),
        DiagKind::UnknownNode { vector: false }
    );
}

#[test]
fn vector_mode_keeps_the_node_end() {
    for src in [
        "at 0 { press K0; expect { kb A kb } }",
        "at 0 { press K0; expect { kb A cc } }",
        "physical 0 { closes K0 opens K1 }",
        "physical 0 { closes K0 link }",
        "physical 0 { link stalls closes K0 }",
        "start { closed K0 closed K1 }",
        "at 0 { press K0 press K1 }",
        "at 0 { protocol boot connect }",
        "at 0 { press K0; expect { kb A } delivered }",
        "physical 0 { discarded press RA press K0 }",
        "physical 0 { discarded press press }",
    ] {
        assert_eq!(vector_error(src), DiagKind::NodeEnd, "{src:?}");
    }
    // Names that vector nodes take as arguments are not node starts.
    for src in [
        "physical 0 { discarded press RA }",
        "physical 0 { discarded release RA }",
        "physical 0 { link stalls }",
        "start { protocol boot; protocol report; disconnected }",
        "physical 0 { detent E0 cw; detent E0 ccw; skips E0 }",
    ] {
        let p = vector(src);
        assert!(p.diagnostics.is_empty(), "{src:?}: {:#?}", p.diagnostics);
    }
}

#[test]
fn vector_mode_properties() {
    // Properties stand on inputs (`arrives`) and `delivered` (windows) only.
    for src in [
        "at 0 { press K0 arrives=5 }",
        "at 0 { release K0 arrives=5 }",
        "at 0 { step E0 cw arrives=1.5 }",
        "at 0 { press K0; expect { kb A }; delivered from=0 to=1 { kb A } }",
        "at 0 { press K0; expect { kb A }; delivered gap_from=10 gap_to=11 { kb } }",
    ] {
        let p = vector(src);
        assert!(p.diagnostics.is_empty(), "{src:?}: {:#?}", p.diagnostics);
    }
    for src in [
        "physical 0 arrives=5 { closes K0 }",
        "physical 0 { closes K0 arrives=5 }",
        "start { closed K0 arrives=5 }",
        "at 0 arrives=5 { press K0 }",
        "at 0 { press K0; expect { kb A arrives=5 } }",
        "at 0 { press K0; expect arrives=5 { kb A } }",
        "at 0 { press K0 from=0 }",
        "at 0 { press K0 wiggle=1 }",
        "at 0 { press K0; expect { kb A }; delivered arrives=5 { kb A } }",
        "at 0 { press K0; expect { kb A }; delivered wiggle=1 { kb A } }",
    ] {
        assert_eq!(
            vector_error(src),
            DiagKind::NodeShape {
                shape: jobo_syntax::Shape::Property
            },
            "{src:?}"
        );
    }
}

#[test]
fn no_space_around_equals() {
    for src in [
        "at 0 { press K0 arrives= 5 }",
        "at 0 { press K0 arrives =5 }",
        "at 0 { press K0 arrives = 5 }",
        "at 0 { press K0 arrives=\n5 }",
    ] {
        for p in [vector(src), scenario(src)] {
            assert!(
                p.diagnostics
                    .iter()
                    .any(|d| d.kind == DiagKind::PropertySpace),
                "{src:?}: {:#?}",
                messages(src, &p.diagnostics)
            );
        }
    }
    let src = "at 0 { press K0 arrives= 5 }";
    let p = vector(src);
    assert_eq!(
        messages(src, &p.diagnostics),
        ["property_space: `=` of a property has no space around it: `arrives=5`"]
    );
    assert_eq!(&src[p.diagnostics[0].span.start as usize..][..1], "=");
}

#[test]
fn every_spec_block_reads() {
    let mut count = 0;
    let mut fences = 0;
    let mut files: Vec<_> = std::fs::read_dir(spec_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    files.sort();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        fences += kdl_fences(&text);
        for block in kdl_blocks(&text) {
            count += 1;
            let p = vector(&block);
            assert!(
                p.diagnostics.is_empty(),
                "{}: {block}\n{:#?}",
                file.display(),
                messages(&block, &p.diagnostics)
            );
        }
    }
    assert_eq!(count, fences, "a kdl block was lost");
    assert!(count >= 150, "only {count} kdl blocks found");
}
