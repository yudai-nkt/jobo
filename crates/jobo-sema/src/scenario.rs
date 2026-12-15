//! Scenario lines (Rule 11.21) resolved against a program's symbols and
//! the built-in names, for `jobo run` and the conformance runner (and
//! later the lines of test blocks).

use jobo_ir::builtin_constants::{CONSUMER_CONTROLS, HOST_KEYS, HOST_LEDS, MODIFIERS, index};
use jobo_ir::{Expected, Scenario, ScenarioInput, ScenarioLine, Symbols};
use jobo_syntax::Span;
use jobo_syntax::ast::{self, BinOp, Expr, ExprKind, TestInput, TestItem};

use crate::Line;
use crate::diag::{DiagKind, Diagnostic};
use crate::features::Feature;

/// Resolves the scenario `src` against `symbols`: its lines, or its
/// errors rendered.
pub fn scenario(symbols: &Symbols, src: &str) -> Result<Scenario, Vec<Line>> {
    let parse = jobo_syntax::parse_scenario(src);
    if !parse.diagnostics.is_empty() {
        return Err(parse
            .diagnostics
            .iter()
            .map(|d| Line {
                span: d.span,
                severity: d.severity(),
                code: d.code(),
                message: d.render(src),
            })
            .collect());
    }
    let mut out = Vec::new();
    for item in &parse.tree {
        if !matches!(item, TestItem::Line { .. } | TestItem::Elided) {
            out.push(Diagnostic::new(
                Span::new(0, 0),
                DiagKind::LeftOut {
                    feature: Feature::TestBlock,
                },
            ));
        }
    }
    let lines = lines(symbols, &parse.tree, Span::new(0, 0), &mut out);
    if out.is_empty() {
        Ok(Scenario { lines })
    } else {
        Err(out
            .iter()
            .map(|d| Line {
                span: d.span,
                severity: d.severity(),
                code: d.code(),
                message: d.render(src),
            })
            .collect())
    }
}

/// The lines among `items`, resolved against `symbols`, with the static
/// errors of Rule 6.12: lines out of timestamp order, events at one
/// timestamp in an order Rule 4.14 does not give them, and presses and
/// releases of one input source that do not alternate (Rule 3.4). An
/// error on a line without a name in it is reported at `fallback`: the
/// test block's name, or the start of `jobo run`'s input.
pub(crate) fn lines(
    symbols: &Symbols,
    items: &[TestItem],
    fallback: Span,
    out: &mut Vec<Diagnostic>,
) -> Vec<ScenarioLine> {
    let mut lines: Vec<ScenarioLine> = Vec::new();
    // The place in Rule 4.14's order of the last input at the time of
    // the last line, and the keys pressed.
    let mut last: Option<(u64, (u8, u16))> = None;
    let mut pressed: Vec<u16> = Vec::new();
    for item in items {
        let TestItem::Line {
            time,
            input,
            expect,
        } = item
        else {
            continue;
        };
        let span = match input {
            Some(TestInput::Press(e) | TestInput::Release(e)) => e.span,
            Some(TestInput::Step { encoder, .. }) => encoder.span,
            Some(TestInput::Led { led, .. }) => led.span,
            _ => fallback,
        };
        // In timestamp order (Rule 6.12).
        if lines.last().is_some_and(|l| l.at > *time) {
            out.push(Diagnostic::new(span, DiagKind::TimeOrder));
        }
        let input = input.as_ref().and_then(|i| resolve_input(symbols, i, out));
        if let Some(i) = input {
            let place = place(i);
            if let Some((t, before)) = last
                && t == *time
                && before > place
            {
                out.push(Diagnostic::new(span, DiagKind::SameTimeOrder));
            }
            last = Some((*time, place));
            match i {
                ScenarioInput::Press(k) if pressed.contains(&k) => {
                    out.push(Diagnostic::new(
                        span,
                        DiagKind::InputAlternation { press: true },
                    ));
                }
                ScenarioInput::Press(k) => pressed.push(k),
                ScenarioInput::Release(k) => match pressed.iter().position(|&x| x == k) {
                    Some(at) => {
                        pressed.remove(at);
                    }
                    None => out.push(Diagnostic::new(
                        span,
                        DiagKind::InputAlternation { press: false },
                    )),
                },
                _ => {}
            }
        }
        let expect = expect
            .iter()
            .filter_map(|e| resolve_expected(symbols, e, out))
            .collect();
        lines.push(ScenarioLine {
            at: *time,
            input,
            expect,
        });
    }
    lines
}

/// The place of an input in Rule 4.14's order: host events, releases,
/// encoder steps, presses; keys and encoders in declaration order.
fn place(i: ScenarioInput) -> (u8, u16) {
    match i {
        ScenarioInput::Led(..) | ScenarioInput::Suspend | ScenarioInput::Resume => (0, 0),
        ScenarioInput::Release(k) => (1, k),
        ScenarioInput::Step(e, _) => (2, e),
        ScenarioInput::Press(k) => (3, k),
    }
}

/// The name an expression is, if it is one.
fn name(e: &Expr) -> Option<&ast::Name> {
    match &e.kind {
        ExprKind::Name(n) => Some(n),
        _ => None,
    }
}

/// The index of `e`'s name in `names`, or an `unknown_name`.
fn find(names: &[String], e: &Expr, out: &mut Vec<Diagnostic>) -> Option<usize> {
    let found = name(e).and_then(|n| names.iter().position(|x| *x == n.text));
    if found.is_none() {
        out.push(Diagnostic::new(e.span, DiagKind::UnknownName));
    }
    found
}

fn find_builtin(table: &[&str], e: &Expr, out: &mut Vec<Diagnostic>) -> Option<usize> {
    let found = name(e).and_then(|n| index(table, &n.text));
    if found.is_none() {
        out.push(Diagnostic::new(e.span, DiagKind::UnknownName));
    }
    found
}

fn resolve_input(
    symbols: &Symbols,
    i: &TestInput,
    out: &mut Vec<Diagnostic>,
) -> Option<ScenarioInput> {
    Some(match i {
        TestInput::Press(k) => ScenarioInput::Press(find(&symbols.keys, k, out)? as u16),
        TestInput::Release(k) => ScenarioInput::Release(find(&symbols.keys, k, out)? as u16),
        TestInput::Step { encoder, cw } => {
            ScenarioInput::Step(find(&symbols.encoders, encoder, out)? as u16, *cw)
        }
        TestInput::Led { led, on } => {
            ScenarioInput::Led(find_builtin(HOST_LEDS, led, out)? as u8, *on)
        }
        TestInput::Suspend => ScenarioInput::Suspend,
        TestInput::Resume => ScenarioInput::Resume,
    })
}

fn resolve_expected(
    symbols: &Symbols,
    e: &ast::Expected,
    out: &mut Vec<Diagnostic>,
) -> Option<Expected> {
    Some(match e {
        ast::Expected::Kb(items) => {
            let (mut mods, mut keys) = (0u8, Vec::new());
            for x in items {
                report_item(x, &mut mods, &mut keys, out)?;
            }
            keys.sort_unstable();
            keys.dedup();
            Expected::Kb { mods, keys }
        }
        ast::Expected::Cc(items) => {
            let mut cs = Vec::new();
            for x in items {
                cs.push(find_builtin(CONSUMER_CONTROLS, x, out)? as u16);
            }
            cs.sort_unstable();
            cs.dedup();
            Expected::Cc(cs)
        }
        ast::Expected::Ind { indicator, on } => {
            Expected::Ind(find(&symbols.indicators, indicator, out)? as u16, *on)
        }
        ast::Expected::Bootloader(None) => Expected::Bootloader,
        ast::Expected::Bootloader(Some(half)) => {
            // Split halves are left out (Rule 4.10).
            out.push(Diagnostic::new(
                half.span,
                DiagKind::LeftOut {
                    feature: Feature::SplitHalves,
                },
            ));
            return None;
        }
        ast::Expected::Reset => Expected::Reset,
    })
}

/// A host key, a modifier, or `x + y` of them, in a keyboard report.
fn report_item(
    e: &Expr,
    mods: &mut u8,
    keys: &mut Vec<u8>,
    out: &mut Vec<Diagnostic>,
) -> Option<()> {
    if let ExprKind::Binary {
        op: BinOp::Add,
        lhs,
        rhs,
    } = &e.kind
    {
        report_item(lhs, mods, keys, out)?;
        return report_item(rhs, mods, keys, out);
    }
    let n = name(e).map(|n| n.text.as_str()).unwrap_or("");
    if let Some(m) = index(MODIFIERS, n) {
        *mods |= 1 << m;
    } else if let Some(k) = index(HOST_KEYS, n) {
        keys.push(k as u8);
    } else {
        out.push(Diagnostic::new(e.span, DiagKind::UnknownName));
        return None;
    }
    Some(())
}
