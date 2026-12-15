//! Functions, bindings, states and constants.

use crate::expr::items;
use crate::format::{Bytecode, Section};
use crate::words::Words;

/// A function or an indicator's binding.
#[derive(Debug, Clone, Copy)]
pub struct Callable<'a> {
    pub params: u32,
    pub locals: u32,
    pub result: u32,
    /// The body, an expression ref.
    pub body: u32,
    pub local_types: Words<'a>,
}

/// A constant of type `Behavior`.
#[derive(Debug, Clone, Copy)]
pub enum BehaviorConst<'a> {
    /// The held output item's two words.
    Hold(Words<'a>),
    Bootloader,
    Reset,
    /// A declared behavior, by index, and its arguments.
    Decl {
        id: u32,
        args: ConstArgs<'a>,
    },
}

/// A declared behavior's arguments: each one's type and constant ref,
/// before the constant that holds them.
#[derive(Debug, Clone, Copy)]
pub struct ConstArgs<'a>(Words<'a>);

impl ConstArgs<'_> {
    pub fn len(&self) -> u32 {
        self.0.len() / 2
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Iterator for ConstArgs<'_> {
    type Item = (u32, u32);

    fn next(&mut self) -> Option<(u32, u32)> {
        let a = (self.0.get(0)?, self.0.get(1)?);
        self.0 = self.0.slice(2, self.0.len() - 2)?;
        Some(a)
    }
}

impl<'a> Bytecode<'a> {
    fn callable(&self, s: Section, i: u32) -> Option<Callable<'a>> {
        let w = self.rest(s, self.entry(s, i)?)?;
        let locals = w.get(1)?;
        Some(Callable {
            params: w.get(0)?,
            locals,
            result: w.get(2)?,
            body: w.get(3)?,
            local_types: w.slice(4, locals)?,
        })
    }

    pub fn functions_len(&self) -> u32 {
        self.table_len(Section::Functions)
    }

    pub fn function(&self, i: u32) -> Option<Callable<'a>> {
        self.callable(Section::Functions, i)
    }

    pub fn bindings_len(&self) -> u32 {
        self.table_len(Section::Bindings)
    }

    pub fn binding(&self, i: u32) -> Option<Callable<'a>> {
        self.callable(Section::Bindings, i)
    }

    /// The number of state variables; 0 if they do not fit the section.
    pub fn states_len(&self) -> u32 {
        let n = self.at(Section::States, 0).unwrap_or(0);
        match n.checked_mul(2).and_then(|w| w.checked_add(1)) {
            Some(end) if end <= self.section(Section::States).1 => n,
            _ => 0,
        }
    }

    /// State variable `i`: its type and its initial value's constant.
    pub fn state(&self, i: u32) -> Option<(u32, u32)> {
        if i >= self.states_len() {
            return None;
        }
        let w = self.words(Section::States, 1 + 2 * i, 2)?;
        Some((w.get(0)?, w.get(1)?))
    }

    /// The `len` words of the constant at `r`.
    pub fn constant(&self, r: u32, len: u32) -> Option<Words<'a>> {
        self.words(Section::Constants, r, len)
    }

    /// Part `at` of the structural constant at `r` (a record's field, an
    /// option's or a variant's payload): a ref, which must come before
    /// `r`.
    pub fn const_part(&self, r: u32, at: u32) -> Option<u32> {
        let x = self.at(Section::Constants, r.checked_add(at)?)?;
        (x < r).then_some(x)
    }

    /// The constant of type `Behavior` at `r`.
    pub fn behavior_const(&self, r: u32) -> Option<BehaviorConst<'a>> {
        let w = self.rest(Section::Constants, r)?;
        Some(match w.get(0)? {
            0 => BehaviorConst::Hold(w.slice(1, 2)?),
            1 => BehaviorConst::Bootloader,
            2 => BehaviorConst::Reset,
            3 => {
                let args = items(&w, 3, w.get(2)?, 2)?;
                if !ConstArgs(args).all(|(_, a)| a < r) {
                    return None;
                }
                BehaviorConst::Decl {
                    id: w.get(1)?,
                    args: ConstArgs(args),
                }
            }
            _ => return None,
        })
    }
}
