//! The Types section.

use crate::format::{Bytecode, Section};
use crate::words::Words;

/// A type, as the bytecode holds it. Component types are type ids.
#[derive(Debug, Clone, Copy)]
pub enum Ty<'a> {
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
    Enum { id: u32, variants: Variants<'a> },
    Record { id: u32, fields: Words<'a> },
    Set(u32),
    Option(u32),
}

/// An enumeration's variants: each one's field types.
#[derive(Debug, Clone, Copy)]
pub struct Variants<'a> {
    rest: Words<'a>,
    left: u32,
}

impl Variants<'_> {
    /// How many variants the type declares.
    pub fn len(&self) -> u32 {
        self.left
    }

    pub fn is_empty(&self) -> bool {
        self.left == 0
    }
}

impl<'a> Iterator for Variants<'a> {
    type Item = Words<'a>;

    fn next(&mut self) -> Option<Words<'a>> {
        if self.left == 0 {
            return None;
        }
        let n = self.rest.get(0)?;
        let fields = self.rest.slice(1, n)?;
        self.rest = self.rest.slice(1 + n, self.rest.len() - 1 - n)?;
        self.left -= 1;
        Some(fields)
    }
}

impl<'a> Bytecode<'a> {
    /// The rest of section `s` from `at`.
    pub(crate) fn rest(&self, s: Section, at: u32) -> Option<Words<'a>> {
        let (_, len) = self.section(s);
        self.words(s, at, len.checked_sub(at)?)
    }

    /// The number of entries of a section that starts with a count and
    /// one ref per entry; 0 if the refs do not fit the section.
    pub(crate) fn table_len(&self, s: Section) -> u32 {
        let n = self.at(s, 0).unwrap_or(0);
        match n.checked_add(1) {
            Some(end) if end <= self.section(s).1 => n,
            _ => 0,
        }
    }

    /// The ref of entry `i` of such a section.
    pub(crate) fn entry(&self, s: Section, i: u32) -> Option<u32> {
        if i >= self.table_len(s) {
            return None;
        }
        self.at(s, i + 1)
    }

    pub fn types_len(&self) -> u32 {
        self.table_len(Section::Types)
    }

    /// The type with id `t`. Its component types come before it: a type
    /// that names itself or a later type is ill-formed.
    pub fn ty(&self, t: u32) -> Option<Ty<'a>> {
        let ty = self.ty_unchecked(t)?;
        let before = |w: Words<'_>| w.into_iter().all(|c| c < t);
        let ok = match ty {
            Ty::Enum { variants, .. } => {
                let mut n = 0;
                variants.into_iter().all(|v| {
                    n += 1;
                    before(v)
                }) && n == variants.len()
            }
            Ty::Record { fields, .. } => before(fields),
            Ty::Set(c) | Ty::Option(c) => c < t,
            _ => true,
        };
        ok.then_some(ty)
    }

    fn ty_unchecked(&self, t: u32) -> Option<Ty<'a>> {
        let w = self.rest(Section::Types, self.entry(Section::Types, t)?)?;
        Some(match w.get(0)? {
            0 => Ty::Unit,
            1 => Ty::Bool,
            2 => Ty::Int,
            3 => Ty::Duration,
            4 => Ty::HostKey,
            5 => Ty::Modifier,
            6 => Ty::Consumer,
            7 => Ty::HostLed,
            8 => Ty::Intent,
            9 => Ty::Output,
            10 => Ty::Source,
            11 => Ty::Key,
            12 => Ty::Half,
            13 => Ty::Behavior,
            14 => Ty::Function,
            15 => Ty::Enum {
                id: w.get(1)?,
                variants: Variants {
                    rest: w.slice(3, w.len().checked_sub(3)?)?,
                    left: w.get(2)?,
                },
            },
            16 => Ty::Record {
                id: w.get(1)?,
                fields: w.slice(3, w.get(2)?)?,
            },
            17 => Ty::Set(w.get(1)?),
            18 => Ty::Option(w.get(1)?),
            _ => return None,
        })
    }
}
