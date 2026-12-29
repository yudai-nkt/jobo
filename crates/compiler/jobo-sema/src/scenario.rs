//! Timelines (Rule 11.21) resolved against a module's names (Rules
//! 10.5, 10.15), for scenario blocks, `jobo run` and the conformance
//! runner.

use jobo_ir::{Expected, Scenario, ScenarioInput, ScenarioLine};
use jobo_syntax::ast::{self, At, Expr, TestInput};
use jobo_syntax::{Span, TimelineMode};

use crate::Line;
use crate::builtins::Constant;
use crate::diag::{DiagKind, Diagnostic};
use crate::features::Feature;
use crate::names::{Entity, KeysetId, Lookup, ModuleTable};

/// Resolves the timeline `src` (Rule 11.21) against `table`, the names
/// of a module: its lines, or its errors rendered.
pub(crate) fn scenario(table: &ModuleTable, src: &str) -> Result<Scenario, Vec<Line>> {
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
    let lines = lines(table, &parse.tree.ats, &mut out);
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

/// The lines of the `at` nodes `ats`, their names resolved in `table`
/// (Rule 10.15), keys, encoders and indicators to the program's keyset
/// and the rest to built-in constants: an `at`
/// with *n* inputs gives *n* lines at its time, the last holding its
/// `expect`, and one without inputs one line. With the static errors of
/// Rule 6.13: an `at` time not greater than the one before it (at its
/// time), inputs at one time in an order Rule 4.14 does not give them, and
/// presses and releases of one input source that do not alternate (Rule
/// 3.4); an input without a name is reported at its `at`'s time.
pub(crate) fn lines(
    table: &ModuleTable,
    ats: &[At],
    out: &mut Vec<Diagnostic>,
) -> Vec<ScenarioLine> {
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
            let input = resolve_input(table, i, out);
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
            .filter_map(|e| resolve_expected(table, e, out))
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

/// What the name or qualified name `e` names in `table`, as any name
/// of the module is resolved (Rules 10.5, 10.15).
fn entity(table: &ModuleTable, e: &Expr) -> Option<Entity> {
    match table.value_path(e)? {
        Lookup::Found(Entity::Error) | Lookup::Ambiguous => None,
        Lookup::Found(x) => Some(x),
    }
}

/// The index in the program's keyset of the key, encoder or indicator
/// `e` names, as `kind` picks it out of an entity; or an `unknown_name`.
fn member(
    table: &ModuleTable,
    e: &Expr,
    kind: fn(Entity) -> Option<(KeysetId, u32)>,
    out: &mut Vec<Diagnostic>,
) -> Option<u16> {
    let found = entity(table, e)
        .and_then(kind)
        .filter(|&(k, _)| Some(k) == table.program_keyset)
        .and_then(|(_, i)| u16::try_from(i).ok());
    if found.is_none() {
        out.push(Diagnostic::new(e.span, DiagKind::UnknownName));
    }
    found
}

fn key(e: Entity) -> Option<(KeysetId, u32)> {
    match e {
        Entity::Key(k, i) => Some((k, i)),
        _ => None,
    }
}

fn encoder(e: Entity) -> Option<(KeysetId, u32)> {
    match e {
        Entity::Encoder(k, i) => Some((k, i)),
        _ => None,
    }
}

fn indicator(e: Entity) -> Option<(KeysetId, u32)> {
    match e {
        Entity::Indicator(k, i) => Some((k, i)),
        _ => None,
    }
}

/// The built-in constant `e` names (Rule 7.3), if `kind` accepts it; or
/// an `unknown_name`.
fn constant(
    table: &ModuleTable,
    e: &Expr,
    kind: fn(Constant) -> bool,
    out: &mut Vec<Diagnostic>,
) -> Option<Constant> {
    let found = match entity(table, e) {
        Some(Entity::Constant(c)) if kind(c) => Some(c),
        _ => None,
    };
    if found.is_none() {
        out.push(Diagnostic::new(e.span, DiagKind::UnknownName));
    }
    found
}

fn resolve_input(
    table: &ModuleTable,
    i: &TestInput,
    out: &mut Vec<Diagnostic>,
) -> Option<ScenarioInput> {
    Some(match i {
        TestInput::Press(k) => ScenarioInput::Press(member(table, k, key, out)?),
        TestInput::Release(k) => ScenarioInput::Release(member(table, k, key, out)?),
        TestInput::Step { encoder: e, cw } => {
            ScenarioInput::Step(member(table, e, encoder, out)?, *cw)
        }
        TestInput::Led { led, on } => {
            match constant(table, led, |c| matches!(c, Constant::HostLed(_)), out)? {
                Constant::HostLed(l) => ScenarioInput::Led(l, *on),
                _ => return None,
            }
        }
        TestInput::Suspend => ScenarioInput::Suspend,
        TestInput::Resume => ScenarioInput::Resume,
    })
}

fn resolve_expected(
    table: &ModuleTable,
    e: &ast::Expected,
    out: &mut Vec<Diagnostic>,
) -> Option<Expected> {
    Some(match e {
        ast::Expected::Kb(items) => {
            let (mut mods, mut keys) = (0u8, Vec::new());
            for x in items {
                let report = |c| matches!(c, Constant::Modifier(_) | Constant::HostKey(_));
                match constant(table, x, report, out)? {
                    Constant::Modifier(m) => mods |= 1 << m,
                    Constant::HostKey(k) => keys.push(u8::try_from(k).ok()?),
                    _ => return None,
                }
            }
            keys.sort_unstable();
            keys.dedup();
            Expected::Kb { mods, keys }
        }
        ast::Expected::Cc(items) => {
            let mut cs = Vec::new();
            for x in items {
                match constant(table, x, |c| matches!(c, Constant::Consumer(_)), out)? {
                    Constant::Consumer(c) => cs.push(u16::from(c)),
                    _ => return None,
                }
            }
            cs.sort_unstable();
            cs.dedup();
            Expected::Cc(cs)
        }
        ast::Expected::Ind { indicator: i, on } => {
            Expected::Ind(member(table, i, indicator, out)?, *on)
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
