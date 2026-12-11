//! A scenario: timed inputs and the outputs expected (Rule 11.21's
//! lines), resolved to the IR's numbers.

/// A scenario's lines, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scenario {
    pub lines: Vec<ScenarioLine>,
}

/// One line: a timestamp in µs, an input if any, and the outputs
/// expected at that timestamp, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioLine {
    pub at: u64,
    pub input: Option<ScenarioInput>,
    pub expect: Vec<Expected>,
}

/// An input event (Rule 3.4): keys and encoders by index, host LEDs by
/// their index in `builtin_constants::HOST_LEDS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScenarioInput {
    Press(u16),
    Release(u16),
    /// An encoder step: the encoder, and `true` for `cw`.
    Step(u16, bool),
    Led(u8, bool),
    Suspend,
    Resume,
}

/// An expected output event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expected {
    /// A keyboard report: modifier bits, and host keys sorted.
    Kb {
        mods: u8,
        keys: Vec<u8>,
    },
    /// A consumer report: consumer controls sorted.
    Cc(Vec<u16>),
    /// An indicator change.
    Ind(u16, bool),
    Bootloader,
    Reset,
}
