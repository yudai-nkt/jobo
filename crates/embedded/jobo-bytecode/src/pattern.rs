//! The Patterns section.

use crate::format::{Bytecode, Section};
use crate::words::Words;

/// A pattern node. Subpatterns are refs into Patterns, each before the
/// node that holds it.
#[derive(Debug, Clone, Copy)]
pub enum Pattern<'a> {
    Wild,
    Bind(u32),
    /// A value of the type, by its constant.
    Value {
        ty: u32,
        constant: u32,
    },
    Variant {
        id: u32,
        variant: u32,
        subs: Words<'a>,
    },
    Record {
        id: u32,
        subs: Words<'a>,
    },
    Some(u32),
    None,
    SourceKey(u32),
    SourceOfKey(u32),
    Or(Words<'a>),
}

impl<'a> Bytecode<'a> {
    pub fn pattern(&self, r: u32) -> Option<Pattern<'a>> {
        let w = self.rest(Section::Patterns, r)?;
        let at = |i| w.get(i);
        let (p, subs) = match at(0)? {
            0 => (Pattern::Wild, w.slice(0, 0)?),
            1 => (Pattern::Bind(at(1)?), w.slice(0, 0)?),
            2 => (
                Pattern::Value {
                    ty: at(1)?,
                    constant: at(2)?,
                },
                w.slice(0, 0)?,
            ),
            3 => {
                let subs = w.slice(4, at(3)?)?;
                (
                    Pattern::Variant {
                        id: at(1)?,
                        variant: at(2)?,
                        subs,
                    },
                    subs,
                )
            }
            4 => {
                let subs = w.slice(3, at(2)?)?;
                (Pattern::Record { id: at(1)?, subs }, subs)
            }
            5 => (Pattern::Some(at(1)?), w.slice(1, 1)?),
            6 => (Pattern::None, w.slice(0, 0)?),
            7 => (Pattern::SourceKey(at(1)?), w.slice(0, 0)?),
            8 => (Pattern::SourceOfKey(at(1)?), w.slice(1, 1)?),
            9 => {
                let subs = w.slice(2, at(1)?)?;
                (Pattern::Or(subs), subs)
            }
            _ => return None,
        };
        subs.into_iter().all(|s| s < r).then_some(p)
    }
}
