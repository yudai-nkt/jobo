//! Run-time values.

use crate::expr::CoerceKind;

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
    /// A function value (Rule 7.13), by index into `Program::functions`.
    Function(u32),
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

impl Value {
    /// Makes `self` the union of the two sets, sorted, each element
    /// once. On anything but two sets it does nothing: that is
    /// ill-formed IR, which the front end never produces.
    pub fn union_with(&mut self, other: &Value) {
        if let (Value::Set(x), Value::Set(y)) = (self, other) {
            x.extend(y.iter().cloned());
            x.sort();
            x.dedup();
        }
    }

    /// The value coerced as Rule 7.7 (or 8.4) says: what the interpreter
    /// does at run time, and the lowering to an initial value.
    pub fn coerced(self, kind: CoerceKind) -> Value {
        match (kind, self) {
            (CoerceKind::IntentOf, Value::HostKey(k)) => Value::Intent {
                key: Some(k),
                add: 0,
                suppress: 0,
            },
            (CoerceKind::IntentOf, Value::Modifier(m)) => Value::Intent {
                key: None,
                add: 1 << m,
                suppress: 0,
            },
            (CoerceKind::OutputOf, Value::Intent { key, add, suppress }) => {
                Value::Output(OutputItem::Intent { key, add, suppress })
            }
            (CoerceKind::OutputOf, Value::Consumer(c)) => Value::Output(OutputItem::Consumer(c)),
            (CoerceKind::BehaviorOf, Value::Output(item)) => {
                Value::Behavior(BehaviorValue::Hold(item))
            }
            (CoerceKind::SomeOf, v) => Value::Option(Some(Box::new(v))),
            (_, v) => v,
        }
    }
}

/// The shape of a behavior value: what is at its root and, for a
/// declared behavior, the structure at each behavior position of its
/// arguments (`u32::MAX` where the value has none there). A value is
/// its structure's number and its data words (milestone 4 design,
/// §5.1; plan 2c).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Shape {
    Hold,
    Bootloader,
    Reset,
    Decl { id: u32, children: Vec<u32> },
}

/// A behavior structure, and how many data words a value of it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    pub shape: Shape,
    pub data: u32,
}

impl Structure {
    /// The structures every program has, numbered 0, 1 and 2: an output
    /// item held (its two words of data), `bootloader` and `reset`.
    pub fn base() -> Vec<Structure> {
        vec![
            Structure {
                shape: Shape::Hold,
                data: 2,
            },
            Structure {
                shape: Shape::Bootloader,
                data: 0,
            },
            Structure {
                shape: Shape::Reset,
                data: 0,
            },
        ]
    }
}
