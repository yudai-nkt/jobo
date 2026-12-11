//! Run-time values.

/// A value of a Jobo expression at run time.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Value {
    Int(i32),
    Duration(u64),
    Bool(bool),
    Unit,
    /// An index into Rule 7.3's host keys.
    HostKey(u8),
    /// A modifier, by its bit (Rule 7.3's order).
    Modifier(u8),
    Consumer(u16),
    HostLed(u8),
    /// A key intent (Rule 3.12): its key, and modifier bits.
    Intent {
        key: Option<u8>,
        add: u8,
        suppress: u8,
    },
    Output(OutputItem),
    /// A variant of a user type: the type, the variant, its values.
    Variant(u32, u32, Vec<Value>),
    /// A record of a user type: the type, its fields in order.
    Record(u32, Vec<Value>),
    /// Elements sorted, each once.
    Set(Vec<Value>),
    Option(Option<Box<Value>>),
    /// An input source, by its index among the program's (keys first,
    /// then each encoder's `cw` and `ccw`).
    Source(u16),
    /// A physical key, by its declaration index.
    Key(u16),
    Behavior(BehaviorValue),
}

/// An output item (Rule 3.11): a key intent or a consumer control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputItem {
    Intent {
        key: Option<u8>,
        add: u8,
        suppress: u8,
    },
    Consumer(u16),
}

/// A behavior as a value: what the keymap gives, or what a behavior
/// parameter holds.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BehaviorValue {
    /// Claims the item while its press is held (Rule 3.7).
    Hold(OutputItem),
    Bootloader,
    Reset,
    /// A declared behavior, by index into `Program::behaviors`, with its
    /// arguments.
    Decl {
        id: u32,
        args: Vec<Value>,
    },
}
