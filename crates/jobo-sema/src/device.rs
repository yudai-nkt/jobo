//! What the device back end cannot build (milestone 4 design, §2,
//! §5.7). These are limits of one back end, not verdicts of the
//! language (Rule 7.27): `jobo check` accepts the program, and only
//! `jobo build` reports them.

use jobo_bytecode::target;

use crate::assembly::MainHardware;
use crate::diag::{DeviceLimit, DiagKind, Diagnostic};
use crate::hardware::{BoardChoice, Lowered};

/// The pairs of MCU and bootloader that have a prebuilt engine.
const ENGINES: [(u32, u32); 1] = [(target::MCU_NRF52840, target::BOOT_ADAFRUIT_NRF52)];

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
    if let (Some(b), Some(span)) = (board.and_then(|b| lowered.boards.boards.get(&b)), span) {
        let pair = (b.mcu.id, b.bootloader.unwrap_or(target::NONE));
        if !ENGINES.contains(&pair) {
            out.push(Diagnostic::new(
                span,
                DiagKind::DeviceCannot {
                    what: DeviceLimit::NoEngine,
                },
            ));
        }
    }
    out
}
