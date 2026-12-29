//! Encoder steps from the phases (Rule 4.15).

use jobo_boundary::EncoderState;
use jobo_bytecode::EncoderSetting;
use jobo_runtime::Dir;

fn encoder(resolution: u8, reversed: bool) -> EncoderState {
    let mut e = EncoderState::new(EncoderSetting {
        resolution,
        reversed,
    });
    // The first reading only takes the position: 00.
    assert_eq!(e.read(false, false), None);
    e
}

/// The steps of reading `phases` in turn.
fn steps(e: &mut EncoderState, phases: &[(u8, u8)]) -> Vec<Dir> {
    phases
        .iter()
        .filter_map(|&(a, b)| e.read(a == 1, b == 1))
        .collect()
}

const CW: [(u8, u8); 4] = [(1, 0), (1, 1), (0, 1), (0, 0)];
const CCW: [(u8, u8); 4] = [(0, 1), (1, 1), (1, 0), (0, 0)];

#[test]
fn a_detent_clockwise_is_one_step() {
    let mut e = encoder(4, false);
    assert_eq!(steps(&mut e, &CW[..3]), []);
    assert_eq!(steps(&mut e, &CW[3..]), [Dir::Cw]);
}

#[test]
fn a_detent_counter_clockwise_is_one_step() {
    assert_eq!(steps(&mut encoder(4, false), &CCW), [Dir::Ccw]);
}

#[test]
fn reversed_swaps_the_directions() {
    assert_eq!(steps(&mut encoder(4, true), &CW), [Dir::Ccw]);
    assert_eq!(steps(&mut encoder(4, true), &CCW), [Dir::Cw]);
}

#[test]
fn there_and_back_within_a_detent_is_no_step() {
    let mut e = encoder(4, false);
    assert_eq!(
        steps(&mut e, &[(1, 0), (0, 0), (1, 0), (1, 1), (1, 0), (0, 0)]),
        []
    );
}

#[test]
fn a_jump_is_ignored() {
    // TV 4.23: two positions at once cannot tell the direction.
    let mut e = encoder(1, false);
    assert_eq!(steps(&mut e, &[(1, 1)]), []);
    // The next valid change counts from 11.
    assert_eq!(steps(&mut e, &[(0, 1)]), [Dir::Cw]);
}

#[test]
fn resolution_one_steps_on_every_change() {
    assert_eq!(steps(&mut encoder(1, false), &CW), [Dir::Cw; 4]);
}

#[test]
fn resolution_two_steps_every_second_change() {
    assert_eq!(steps(&mut encoder(2, false), &CW), [Dir::Cw; 2]);
}
