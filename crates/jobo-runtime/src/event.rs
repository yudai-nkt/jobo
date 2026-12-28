//! Input events (Rule 3.4) and input sources.

/// Semantic time, in microseconds (Rule 7.9).
pub type Time = u64;

/// A physical key, by its index in declaration order (Rule 4.14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(pub u16);

/// An encoder, by its index in declaration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Encoder(pub u16);

/// An encoder's direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dir {
    Cw,
    Ccw,
}

/// An input source: a key, or a direction of an encoder (Rule 3.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Key(Key),
    Step(Encoder, Dir),
}

impl Source {
    /// The source's index among all of a keyboard's input sources, of
    /// which `keys` are keys: the keys first, then each encoder's `cw`
    /// and `ccw`.
    pub fn index(&self, keys: u16) -> u16 {
        match *self {
            Source::Key(Key(k)) => k,
            Source::Step(Encoder(e), d) => keys + 2 * e + if d == Dir::Cw { 0 } else { 1 },
        }
    }
}

/// A host LED (Rule 7.3's `HostLed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostLed {
    Num,
    Caps,
    Scroll,
    Compose,
    Kana,
}

/// A host event (Rule 3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostEvent {
    Led(HostLed, bool),
    Suspend,
    Resume,
}

/// An input event, without its timestamp (Rule 3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Input {
    Press(Key),
    Release(Key),
    Step(Encoder, Dir),
    Host(HostEvent),
}

impl Input {
    /// A placeholder for `const` and `static` arrays.
    pub const EMPTY: Input = Input::Press(Key(0));
}
