//! One encoder's steps from its phases (Rule 4.15).
//!
//! The phases (*A*, *B*) go round 00 → 10 → 11 → 01 → 00 when turning
//! clockwise (*A* leads); `reversed` swaps the directions (Rule 4.9).
//! Each valid change moves a counter by one; a step is made when it
//! reaches the resolution, so turning back and forth within a detent
//! makes none. A jump of two positions cannot tell its direction: the
//! new position is taken and the counter left as it was, so a step may
//! be lost but is never reversed.

use jobo_bytecode::EncoderSetting;
use jobo_runtime::Dir;

/// One encoder's decoding state.
#[derive(Debug, Clone, Copy)]
pub struct EncoderState {
    setting: EncoderSetting,
    /// The position on the cycle; `None` before the first reading.
    at: Option<u8>,
    /// Valid changes since the last step, clockwise positive.
    count: i8,
}

impl EncoderState {
    /// The state of an encoder of resolution 1, for `const` and
    /// `static` arrays.
    pub const EMPTY: EncoderState = EncoderState {
        setting: EncoderSetting {
            resolution: 1,
            reversed: false,
        },
        at: None,
        count: 0,
    };
}

impl EncoderState {
    pub fn new(setting: EncoderSetting) -> EncoderState {
        EncoderState {
            setting,
            at: None,
            count: 0,
        }
    }

    /// Reads the phases; gives the step they complete, if any.
    pub fn read(&mut self, a: bool, b: bool) -> Option<Dir> {
        let to = match (a, b) {
            (false, false) => 0,
            (true, false) => 1,
            (true, true) => 2,
            (false, true) => 3,
        };
        let from = self.at.replace(to)?;
        match (to + 4 - from) % 4 {
            1 => self.count += 1,
            3 => self.count -= 1,
            _ => return None, // no change, or a jump
        }
        let r = self.setting.resolution.clamp(1, 4) as i8;
        let cw = if self.count >= r {
            true
        } else if self.count <= -r {
            false
        } else {
            return None;
        };
        self.count = 0;
        Some(if cw != self.setting.reversed {
            Dir::Cw
        } else {
            Dir::Ccw
        })
    }
}
