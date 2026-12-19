//! Each type's layout in words (milestone 4 design, §5.1), as
//! `jobo-ir`'s `Program::words` computes it.

use crate::format::{Bytecode, CONSUMER_CONTROLS, HOST_KEYS, HOST_LEDS, MODIFIERS};
use crate::types::Ty;

/// A type's layout: the words a value takes; its *skeleton*, the words
/// it takes with each nested `Behavior` counted as none; and its
/// *positions*, how many behaviors it holds at most.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Layout {
    pub words: u32,
    pub skeleton: u32,
    pub positions: u32,
}

impl Layout {
    /// The empty value, for `const` and `static` arrays; the same as
    /// `Default`.
    pub const EMPTY: Layout = Layout {
        words: 0,
        skeleton: 0,
        positions: 0,
    };
}

impl Bytecode<'_> {
    /// Fills `out` with every type's layout, by type id. `None` if `out`
    /// is shorter than the type table or a type is ill-formed. A type's
    /// components come before it, so one pass suffices.
    pub fn layouts(&self, out: &mut [Layout]) -> Option<()> {
        let info = self.info()?;
        let n = self.types_len();
        if out.len() < n as usize {
            return None;
        }
        for t in 0..n {
            let one = |words| Layout {
                words,
                skeleton: words,
                positions: 0,
            };
            let at = |c: u32| out.get(c as usize).copied();
            let sum = |parts: &mut dyn Iterator<Item = u32>| -> Option<Layout> {
                let mut l = Layout::default();
                for c in parts {
                    let x = at(c)?;
                    l.words = l.words.saturating_add(x.words);
                    l.skeleton = l.skeleton.saturating_add(x.skeleton);
                    l.positions = l.positions.saturating_add(x.positions);
                }
                Some(l)
            };
            let l = match self.ty(t)? {
                Ty::Unit => one(0),
                Ty::Duration | Ty::Output => one(2),
                Ty::Behavior => Layout {
                    words: info.behavior_data.saturating_add(1),
                    skeleton: 0,
                    positions: 1,
                },
                Ty::Set(e) => {
                    let card = match self.ty(e)? {
                        Ty::Bool => 2,
                        Ty::HostKey => HOST_KEYS,
                        Ty::Modifier => MODIFIERS,
                        Ty::Consumer => CONSUMER_CONTROLS,
                        Ty::HostLed => HOST_LEDS,
                        Ty::Key => info.keys as u32,
                        Ty::Source => info.keys as u32 + 2 * info.encoders as u32,
                        Ty::Half => info.halves as u32,
                        Ty::Enum { variants, .. } => {
                            let n = variants.len();
                            if variants.into_iter().all(|v| v.is_empty()) {
                                n
                            } else {
                                0
                            }
                        }
                        _ => 0,
                    };
                    one(card.div_ceil(32))
                }
                Ty::Option(x) => {
                    let x = at(x)?;
                    Layout {
                        words: x.words.saturating_add(1),
                        skeleton: x.skeleton.saturating_add(1),
                        positions: x.positions,
                    }
                }
                Ty::Record { fields, .. } => sum(&mut fields.into_iter())?,
                Ty::Enum { variants, .. } => {
                    let mut l = Layout::default();
                    for v in variants {
                        let x = sum(&mut v.into_iter())?;
                        l.words = l.words.max(x.words);
                        l.skeleton = l.skeleton.max(x.skeleton);
                        l.positions = l.positions.max(x.positions);
                    }
                    l.words = l.words.saturating_add(1);
                    l.skeleton = l.skeleton.saturating_add(1);
                    l
                }
                _ => one(1),
            };
            out[t as usize] = l;
        }
        Some(())
    }
}
