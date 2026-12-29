//! What the device back end cannot build (milestone 4 design, §2,
//! §5.7). These are limits of one back end, not verdicts of the
//! language (Rule 7.27): `jobo check` accepts the program, and only
//! `jobo build` reports them.

use jobo_bytecode::target::{Bootloader, Mcu, Target};

use crate::assembly::MainHardware;
use crate::diag::{DeviceLimit, DiagKind, Diagnostic};
use crate::hardware::{BoardChoice, Lowered};

/// The pairs of MCU and bootloader that have a prebuilt engine.
const ENGINES: [Target; 1] = [Target {
    mcu: Mcu::Nrf52840,
    bootloader: Some(Bootloader::AdafruitNrf52),
}];

/// The device back end's findings for `main`'s hardware.
pub(crate) fn check(lowered: &Lowered, main: MainHardware) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(h) = lowered.hardware.iter().find(|h| h.decl == main.decl) else {
        return out;
    };
    for m in &h.matrices {
        out.push(Diagnostic::new(
            m.name.span,
            DiagKind::DeviceCannot {
                what: DeviceLimit::Matrix,
            },
        ));
    }
    // The board the program runs on, and where the program names it.
    let fixed = match h.board {
        Some(BoardChoice::Fixed(b)) => Some(b),
        _ => None,
    };
    let (board, span) = match (main.board, fixed) {
        (Some(b), _) => (Some(b), main.board_span),
        (None, Some(b)) => (Some(b), h.board_span),
        (None, None) => (None, None),
    };
    if let (Some(b), Some(span)) = (board.and_then(|b| lowered.boards.boards.get(&b)), span)
        && !ENGINES.contains(&b.target())
    {
        out.push(Diagnostic::new(
            span,
            DiagKind::DeviceCannot {
                what: DeviceLimit::NoEngine,
            },
        ));
    }
    out
}
