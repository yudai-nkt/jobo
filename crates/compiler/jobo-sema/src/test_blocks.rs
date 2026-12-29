//! Test blocks and scenario blocks (Rules 6.12, 6.13, 10.15, 11.21),
//! rewritten into hidden declarations before naming: each assertion
//! becomes a function without parameters that returns `Bool`, and a
//! scenario's keymap written in place a keymap declaration. The passes
//! then check them as any declaration.
//!
//! A hidden declaration's name is `test#…`, which the lexer cannot
//! produce: no name in the source refers to one, and none clashes with
//! one. They are appended after the module's own items, and the passes
//! find them through the table the rewrite returns (`Program::hidden`).

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::{
    At, Block, Decl, DeclKind, Expr, ExprKind, Item, KeymapForm, Module, Name, ScenarioPart, Stmt,
    TestItem, TopItem, Type,
};

use crate::diag::{DiagKind, Diagnostic};

/// The prefix of every hidden declaration's name.
const PREFIX: &str = "test#";
/// The suffix of a hidden keymap's name.
const KEYMAP: &str = "#keymap";

/// What a hidden declaration stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hidden {
    Assertion,
    Keymap,
}

/// A scenario's keymap.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum KeymapRef {
    /// Written in place: the hidden keymap declaration, by item index.
    Hidden(u32),
    /// By name: the keymap declaration, by item index.
    Named(u32),
}

/// One test block or scenario block that was rewritten.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Test {
    pub name: Name,
    pub span: Span,
    /// The hidden functions of its assertions, by item index, with the
    /// span of each assertion's expression.
    pub assertions: Vec<(u32, Span)>,
    /// `None` for a test block; for a scenario block, its parts and
    /// timeline.
    pub scenario: Option<Scenario>,
}

/// A scenario's parts besides its name.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Scenario {
    pub keymap: Option<KeymapRef>,
    pub deferral_capacity: Option<u32>,
    /// Its timeline's `at` nodes, as written.
    pub ats: Vec<At>,
}

/// The module's test and scenario blocks that were rewritten, in source
/// order.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct TestBlocks {
    pub blocks: Vec<Test>,
    /// The hidden declarations, by item index, with what each stands for.
    pub hidden: HashMap<u32, Hidden>,
}

/// Rewrites the test and scenario blocks of `module`, the module being
/// checked.
///
/// A test block is always rewritten. In a module with `main`, a scenario
/// block is too; in one without, it is kept as a top-level item, which the
/// gate reports as left out: outside an entry module a scenario needs a
/// keyset (Rule 10.15). A second block of one name is a syntax error
/// already (Rule 11.21). A keyset in the entry module and a keymap name
/// that is not a keymap are reported here.
pub(crate) fn rewrite(mut module: Module, out: &mut Vec<Diagnostic>) -> (Module, TestBlocks) {
    let entry = module
        .items
        .iter()
        .any(|i| matches!(i, TopItem::Decl(d) if matches!(d.kind, DeclKind::Main { .. })));
    let items = std::mem::take(&mut module.items);
    let mut tests = Vec::new();
    let mut kept = Vec::new();
    for item in items {
        match item {
            TopItem::Test(_) => tests.push(item),
            TopItem::Scenario(_) if entry => tests.push(item),
            TopItem::Scenario(_) => kept.push(item),
            other => module.items.push(other),
        }
    }
    let mut blocks = TestBlocks::default();
    let mut hidden_items = Vec::new();
    let first = module.items.len() as u32;
    for (b, item) in tests.iter().enumerate() {
        match item {
            TopItem::Test(t) => {
                let mut block = Test {
                    name: t.name.clone(),
                    span: t.span,
                    assertions: Vec::new(),
                    scenario: None,
                };
                let asserts = t.items.iter().filter_map(|i| match i {
                    TestItem::Assert(e) => Some(e),
                    TestItem::Elided => None,
                });
                for (n, e) in asserts.enumerate() {
                    let at = first + hidden_items.len() as u32;
                    hidden_items.push(assertion(b, n, e));
                    blocks.hidden.insert(at, Hidden::Assertion);
                    block.assertions.push((at, e.span));
                }
                blocks.blocks.push(block);
            }
            TopItem::Scenario(sc) => {
                let mut s = Scenario {
                    ats: sc.timeline.ats.clone(),
                    ..Scenario::default()
                };
                let mut ok = true;
                for part in &sc.parts {
                    match part {
                        ScenarioPart::Keyset(ty) => {
                            out.push(Diagnostic::new(type_span(ty), DiagKind::KeysetInEntryTest));
                            ok = false;
                        }
                        ScenarioPart::KeymapName(e) => match named_keymap(&module, e) {
                            Some(k) => s.keymap = Some(KeymapRef::Named(k)),
                            None => {
                                out.push(Diagnostic::new(e.span, DiagKind::NotAKeymap));
                                ok = false;
                            }
                        },
                        ScenarioPart::KeymapBody(body) => {
                            let at = first + hidden_items.len() as u32;
                            hidden_items.push(keymap(b, body.clone(), sc.span));
                            blocks.hidden.insert(at, Hidden::Keymap);
                            s.keymap = Some(KeymapRef::Hidden(at));
                        }
                        ScenarioPart::DeferralCapacity(c) => match u32::try_from(*c) {
                            Ok(c) if c >= 1 => s.deferral_capacity = Some(c),
                            _ => {
                                out.push(Diagnostic::new(
                                    sc.name.span,
                                    DiagKind::BadDeferralCapacity,
                                ));
                                ok = false;
                            }
                        },
                        ScenarioPart::Elided => {}
                    }
                }
                if ok {
                    blocks.blocks.push(Test {
                        name: sc.name.clone(),
                        span: sc.span,
                        assertions: Vec::new(),
                        scenario: Some(s),
                    });
                }
            }
            TopItem::Decl(_) | TopItem::Elided(_) => {}
        }
    }
    module.items.extend(hidden_items);
    module.items.extend(kept);
    (module, blocks)
}

/// The keymap declaration named by `e`, by item index: one with no
/// parameter besides its input source (Rule 10.15).
fn named_keymap(module: &Module, e: &Expr) -> Option<u32> {
    let ExprKind::Name(n) = &e.kind else {
        return None;
    };
    module.items.iter().enumerate().find_map(|(i, item)| {
        let TopItem::Decl(d) = item else { return None };
        let DeclKind::Keymap { name, form } = &d.kind else {
            return None;
        };
        let params = match form {
            KeymapForm::Match { .. } => 1,
            KeymapForm::Expr { params, .. } => params.len(),
        };
        (name.text == n.text && params <= 1).then_some(i as u32)
    })
}

fn type_span(t: &Type) -> Span {
    match t {
        Type::Path { span, .. } | Type::Fn { span, .. } => *span,
        Type::Unit(s) | Type::Error(s) => *s,
    }
}

/// The hidden name of block `b`'s part `part`.
fn hidden_name(b: usize, part: &str, span: Span) -> Name {
    let mut text = String::from(PREFIX);
    push_number(&mut text, b);
    text.push('#');
    text.push_str(part);
    Name { text, span }
}

fn push_number(out: &mut String, n: usize) {
    if n >= 10 {
        push_number(out, n / 10);
    }
    out.push(char::from(b'0' + (n % 10) as u8));
}

/// `fn test#b#n() -> Bool { e; }`, at `e`'s span.
fn assertion(b: usize, n: usize, e: &Expr) -> TopItem {
    let mut part = String::new();
    push_number(&mut part, n);
    let span = e.span;
    TopItem::Decl(Box::new(Decl {
        annotations: Vec::new(),
        export: false,
        doc: None,
        kind: DeclKind::Fn {
            name: hidden_name(b, &part, span),
            params: Vec::new(),
            ret: Some(Type::Path {
                path: vec![Name {
                    text: String::from("Bool"),
                    span,
                }],
                args: Vec::new(),
                span,
            }),
            effects: None,
            body: Block {
                items: vec![Item {
                    annotations: Vec::new(),
                    stmt: Stmt::Expr(e.clone()),
                }],
                span,
            },
        },
        span,
    }))
}

/// `keymap test#b#keymap { … }`, at the test block.
fn keymap(b: usize, body: jobo_syntax::ast::MatchBody, span: Span) -> TopItem {
    TopItem::Decl(Box::new(Decl {
        annotations: Vec::new(),
        export: false,
        doc: None,
        kind: DeclKind::Keymap {
            name: hidden_name(b, &KEYMAP[1..], span),
            form: KeymapForm::Match { param: None, body },
        },
        span,
    }))
}
