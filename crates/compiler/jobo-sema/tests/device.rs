//! What the device back end cannot build (milestone 4 design, §2 and
//! §5.7): found by sema, kept apart from the verdict (plan 6a, Task 5).
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;
use common::check;

/// The codes of the device back end's findings, with the text each
/// points at.
fn device(src: &str) -> Vec<(&'static str, String)> {
    let a = check(src);
    assert!(a.is_accepted(), "{:?}", a.lines(src));
    a.device_lines(src)
        .into_iter()
        .map(|l| {
            (
                l.code,
                src[l.span.start as usize..l.span.end as usize].to_string(),
            )
        })
        .collect()
}

const NAPE: &str = include_str!("../../../tools/jobo-cli/tests/programs/nape.jobo");

/// The Nape program with its six keys in a 2 × 3 matrix instead.
fn matrix() -> String {
    NAPE.replace(
        "  keys {\n    K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); K2 = direct(D2, active: Low);\n    K3 = direct(D3, active: Low); K4 = direct(D4, active: Low); K5 = direct(D5, active: Low);\n  };",
        "  matrix M = matrix(rows: [D0, D1], cols: [D2, D3, D4], diodes: RowToCol);\n  keys {\n    K0 = M(D0, D2); K1 = M(D0, D3); K2 = M(D0, D4);\n    K3 = M(D1, D2); K4 = M(D1, D3); K5 = M(D1, D4);\n  };",
    )
}

#[test]
fn the_nape_program_has_no_device_limit() {
    assert_eq!(device(NAPE), []);
}

#[test]
fn a_matrix_cannot_be_scanned() {
    let src = matrix();
    assert_ne!(src, NAPE, "the replacement applied");
    assert_eq!(device(&src), [("device_cannot", "M".to_string())]);
}

#[test]
fn a_virtual_board_has_no_engine() {
    let src = common::keyboard(2)
        + "keymap keys { K0 => A; K1 => B; }\nmain = Firmware { hardware: Pad, keymap: keys };\n";
    assert_eq!(device(&src), [("device_cannot", "Bd".to_string())]);
}

#[test]
fn check_never_shows_device_limits() {
    let src = matrix();
    let a = check(&src);
    assert!(a.lines(&src).iter().all(|l| l.code != "device_cannot"));
}
