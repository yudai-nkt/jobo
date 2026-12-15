//! Types, their layouts in 32-bit words, and the word encoding of values
//! (milestone 4 design, §5.1). Every type has finitely many values (Rule
//! 7.2), so every value fits a size known when the program is compiled.

use crate::Program;
use crate::builtin_constants::{CONSUMER_CONTROLS, HOST_KEYS, HOST_LEDS, MODIFIERS};
use crate::value::{OutputItem, Value};

/// A type, by index into [`Types`].
pub type TypeId = u32;

/// A type of the IR: the language's types (Rule 7.1), with the user's
/// enumerations and records by their program-wide number.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Unit,
    Bool,
    Int,
    Duration,
    HostKey,
    Modifier,
    Consumer,
    HostLed,
    Intent,
    Output,
    Source,
    Key,
    Half,
    Behavior,
    Function,
    /// An enumeration: its number, and each variant's payload types.
    Enum {
        id: u32,
        variants: Vec<Vec<TypeId>>,
    },
    /// A record: its number, and its fields' types in order.
    Record {
        id: u32,
        fields: Vec<TypeId>,
    },
    Set(TypeId),
    Option(TypeId),
}

/// Every type of a program, each stored once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Types {
    list: Vec<Type>,
}

impl Types {
    pub fn intern(&mut self, t: Type) -> TypeId {
        if let Some(i) = self.list.iter().position(|x| *x == t) {
            return i as TypeId;
        }
        self.list.push(t);
        (self.list.len() - 1) as TypeId
    }

    pub fn get(&self, id: TypeId) -> &Type {
        &self.list[id as usize]
    }

    /// Every type, by id.
    pub fn list(&self) -> &[Type] {
        &self.list
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// The intent bits in one word: key + 1 (0 for none), `add`, `suppress`.
fn intent_word(key: Option<u8>, add: u8, suppress: u8) -> u32 {
    let k = key.map_or(0, |k| k as u32 + 1);
    k | (add as u32) << 8 | (suppress as u32) << 16
}

fn word_intent(w: u32) -> (Option<u8>, u8, u8) {
    let k = (w & 0xff) as u8;
    let key = if k == 0 { None } else { Some(k - 1) };
    (key, (w >> 8) as u8, (w >> 16) as u8)
}

/// An output item's two words: 0 and the intent word, or 1 and the
/// consumer control.
pub(crate) fn output_words(item: &OutputItem) -> [u32; 2] {
    match item {
        OutputItem::Intent { key, add, suppress } => [0, intent_word(*key, *add, *suppress)],
        OutputItem::Consumer(c) => [1, *c as u32],
    }
}

/// The output item that two words hold.
pub(crate) fn words_output(w: &[u32]) -> Option<OutputItem> {
    match (w.first()?, w.get(1)?) {
        (0, x) => {
            let (key, add, suppress) = word_intent(*x);
            Some(OutputItem::Intent { key, add, suppress })
        }
        (1, c) => Some(OutputItem::Consumer(u16::try_from(*c).ok()?)),
        _ => None,
    }
}

impl Program {
    /// How many 32-bit words a value of `t` takes.
    pub fn words(&self, t: TypeId) -> u32 {
        match self.types.get(t) {
            Type::Unit => 0,
            Type::Duration => 2,
            Type::Output => 2,
            Type::Behavior => self.behavior_data.saturating_add(1),
            Type::Set(e) => self.cardinality(*e).unwrap_or(0).div_ceil(32),
            Type::Option(x) => self.words(*x).saturating_add(1),
            Type::Record { fields, .. } => self.sum_words(fields),
            Type::Enum { variants, .. } => {
                let payload = variants
                    .iter()
                    .map(|v| self.sum_words(v))
                    .max()
                    .unwrap_or(0);
                payload.saturating_add(1)
            }
            _ => 1,
        }
    }

    /// The words of values of `ts` side by side. Sums saturate, so a
    /// type read from damaged bytecode cannot overflow them.
    fn sum_words(&self, ts: &[TypeId]) -> u32 {
        ts.iter()
            .fold(0, |n: u32, f| n.saturating_add(self.words(*f)))
    }

    /// How many values `t` has, if it is enumerable (Rule 7.11).
    pub fn cardinality(&self, t: TypeId) -> Option<u32> {
        Some(match self.types.get(t) {
            Type::Bool => 2,
            Type::HostKey => HOST_KEYS.len() as u32,
            Type::Modifier => MODIFIERS.len() as u32,
            Type::Consumer => CONSUMER_CONTROLS.len() as u32,
            Type::HostLed => HOST_LEDS.len() as u32,
            Type::Key => self.keys as u32,
            Type::Source => self.keys as u32 + 2 * self.encoders as u32,
            Type::Half => self.halves as u32,
            Type::Enum { variants, .. } if variants.iter().all(|v| v.is_empty()) => {
                variants.len() as u32
            }
            _ => return None,
        })
    }

    /// The index of `v` among the values of its enumerable type.
    fn index_of(&self, v: &Value) -> Option<u32> {
        Some(match v {
            Value::Bool(b) => *b as u32,
            Value::HostKey(k) | Value::Modifier(k) | Value::HostLed(k) => *k as u32,
            Value::Consumer(c) => *c as u32,
            Value::Key(k) | Value::Source(k) => *k as u32,
            Value::Variant(_, i, args) if args.is_empty() => *i,
            _ => return None,
        })
    }

    /// The value at index `i` of enumerable type `t`.
    fn value_at(&self, t: TypeId, i: u32) -> Option<Value> {
        Some(match self.types.get(t) {
            Type::Bool => Value::Bool(i != 0),
            Type::HostKey => Value::HostKey(i as u8),
            Type::Modifier => Value::Modifier(i as u8),
            Type::HostLed => Value::HostLed(i as u8),
            Type::Consumer => Value::Consumer(i as u16),
            Type::Key => Value::Key(i as u16),
            Type::Source => Value::Source(i as u16),
            Type::Enum { id, .. } => Value::Variant(*id, i, Vec::new()),
            _ => return None,
        })
    }

    /// Appends `v`, a value of `t`, as `words(t)` words. A value that is
    /// not of `t` is encoded as zeros: ill-formed IR, which the front end
    /// never produces. Behavior values are not encoded here: the bytecode
    /// holds them by structure, and the interpreter packs them (plan 2c).
    pub fn encode(&self, v: &Value, t: TypeId, out: &mut Vec<u32>) {
        let start = out.len();
        match (self.types.get(t), v) {
            (Type::Unit, _) => {}
            (Type::Duration, Value::Duration(d)) => {
                out.push(*d as u32);
                out.push((*d >> 32) as u32);
            }
            (Type::Int, Value::Int(n)) => out.push(*n as u32),
            (Type::Function, Value::Function(f)) => out.push(*f),
            (Type::Intent, Value::Intent { key, add, suppress }) => {
                out.push(intent_word(*key, *add, *suppress))
            }
            (Type::Output, Value::Output(item)) => out.extend(output_words(item)),
            (Type::Set(_), Value::Set(vs)) => {
                let n = self.words(t) as usize;
                out.resize(start + n, 0);
                for x in vs {
                    if let Some(i) = self.index_of(x)
                        && (i as usize) < n * 32
                    {
                        out[start + i as usize / 32] |= 1 << (i % 32);
                    }
                }
            }
            (Type::Option(x), Value::Option(o)) => match o {
                Some(inner) => {
                    out.push(1);
                    self.encode(inner, *x, out);
                }
                None => out.push(0),
            },
            (Type::Record { fields, .. }, Value::Record(_, vs)) => {
                for (f, x) in fields.iter().zip(vs) {
                    self.encode(x, *f, out);
                }
            }
            (Type::Enum { variants, .. }, Value::Variant(_, i, vs)) => {
                out.push(*i);
                if let Some(fields) = variants.get(*i as usize) {
                    for (f, x) in fields.iter().zip(vs) {
                        self.encode(x, *f, out);
                    }
                }
            }
            (_, x) => {
                if let Some(i) = self.index_of(x) {
                    out.push(i);
                }
            }
        }
        // Pad what is shorter than the layout (a smaller variant, an
        // absent option), and cut what is ill-formed.
        out.resize(start + self.words(t) as usize, 0);
    }

    /// The value of `t` that `w` holds, or `None` if `w` is shorter than
    /// the layout or holds no value of `t`.
    pub fn decode(&self, w: &[u32], t: TypeId) -> Option<Value> {
        if w.len() < self.words(t) as usize {
            return None;
        }
        Some(match self.types.get(t) {
            Type::Unit => Value::Unit,
            Type::Int => Value::Int(w[0] as i32),
            Type::Duration => Value::Duration(w[0] as u64 | (w[1] as u64) << 32),
            Type::Function => Value::Function(w[0]),
            Type::Intent => {
                let (key, add, suppress) = word_intent(w[0]);
                Value::Intent { key, add, suppress }
            }
            Type::Output => Value::Output(words_output(w)?),
            Type::Set(e) => {
                let n = self.cardinality(*e)?;
                let mut vs = Vec::new();
                for i in 0..n {
                    if w[i as usize / 32] & (1 << (i % 32)) != 0 {
                        vs.push(self.value_at(*e, i)?);
                    }
                }
                Value::Set(vs)
            }
            Type::Option(x) => match w[0] {
                0 => Value::Option(None),
                _ => Value::Option(Some(Box::new(self.decode(&w[1..], *x)?))),
            },
            Type::Record { id, fields } => {
                let mut vs = Vec::new();
                let mut at = 0;
                for f in fields {
                    vs.push(self.decode(&w[at..], *f)?);
                    at += self.words(*f) as usize;
                }
                Value::Record(*id, vs)
            }
            Type::Enum { id, variants } => {
                let fields = variants.get(w[0] as usize)?;
                let mut vs = Vec::new();
                let mut at = 1;
                for f in fields {
                    vs.push(self.decode(&w[at..], *f)?);
                    at += self.words(*f) as usize;
                }
                Value::Variant(*id, w[0], vs)
            }
            Type::Behavior => return None,
            _ => self.value_at(t, w[0])?,
        })
    }
}
