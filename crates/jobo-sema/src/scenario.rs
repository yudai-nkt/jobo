//! Timelines (Rule 11.21) resolved against a program's symbols and the
//! built-in names, for scenario blocks, `jobo run` and the conformance
//! runner.

use jobo_ir::builtin_constants::{CONSUMER_CONTROLS, HOST_KEYS, HOST_LEDS, MODIFIERS, index};
use jobo_ir::{Expected, Scenario, ScenarioInput, ScenarioLine, Symbols};
use jobo_syntax::ast::{self, At, BinOp, Expr, ExprKind, TestInput};
use jobo_syntax::{Span, TimelineMode};

use crate::Line;
use crate::diag::{DiagKind, Diagnostic};
use crate::features::Feature;

/// Resolves the timeline `src` (Rule 11.21) against `symbols`: its lines,
/// or its errors rendered.
pub fn scenario(symbols: &Symbols, src: &str) -> Result<Scenario, Vec<Line>> {
    let parse = jobo_syntax::parse_timeline(src, TimelineMode::Scenario);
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
    let lines = lines(symbols, &parse.tree.ats, &mut out);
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

/// The lines of the `at` nodes `ats`, resolved against `symbols`: an `at`
/// with *n* inputs gives *n* lines at its time, the last holding its
/// `expect`, and one without inputs one line. With the static errors of
/// Rule 6.13: an `at` time not greater than the one before it (at its
/// time), inputs at one time in an order Rule 4.14 does not give them, and
/// presses and releases of one input source that do not alternate (Rule
/// 3.4); an input without a name is reported at its `at`'s time.
pub(crate) fn lines(symbols: &Symbols, ats: &[At], out: &mut Vec<Diagnostic>) -> Vec<ScenarioLine> {
    let mut lines: Vec<ScenarioLine> = Vec::new();
    // The time of the `at` before, and the keys pressed.
    let mut before: Option<u64> = None;
    let mut pressed: Vec<u16> = Vec::new();
    for at in ats {
        let time = at.time;
        // Strictly increasing (Rule 6.13).
        if before.is_some_and(|b| b >= time) {
            out.push(Diagnostic::new(at.time_span, DiagKind::TimeOrder));
        }
        before = Some(time);
        // The place in Rule 4.14's order of the input before, in this `at`:
        // everything at one time is in one `at` (Rule 11.21).
        let mut last: Option<(u8, u16)> = None;
        let first = lines.len();
        for i in &at.inputs {
            let span = match i {
                TestInput::Press(e) | TestInput::Release(e) => e.span,
                TestInput::Step { encoder, .. } => encoder.span,
                TestInput::Led { led, .. } => led.span,
                TestInput::Suspend | TestInput::Resume => at.time_span,
            };
            let input = resolve_input(symbols, i, out);
            if let Some(i) = input {
                check_input(i, span, &mut last, &mut pressed, out);
            }
            lines.push(ScenarioLine {
                at: time,
                input,
                expect: Vec::new(),
            });
        }
        let expect = at
            .expect
            .iter()
            .filter_map(|e| resolve_expected(symbols, e, out))
            .collect();
        if lines.len() > first {
            if let Some(l) = lines.last_mut() {
                l.expect = expect;
            }
        } else {
            lines.push(ScenarioLine {
                at: time,
                input: None,
                expect,
            });
        }
    }
    lines
}

/// Rule 4.14's order at one time, after the input at `last`, and Rule
/// 3.4's alternation, for the input `i`, written at `span`.
fn check_input(
    i: ScenarioInput,
    span: Span,
    last: &mut Option<(u8, u16)>,
    pressed: &mut Vec<u16>,
    out: &mut Vec<Diagnostic>,
) {
    let place = place(i);
    if last.is_some_and(|before| before > place) {
        out.push(Diagnostic::new(span, DiagKind::SameTimeOrder));
    }
    *last = Some(place);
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
