//! The Behaviors section: each behavior's blocks and their terminators.

use crate::expr::{Arms, Stmts, items, opt};
use crate::format::{Bytecode, NONE, Section};
use crate::words::Words;

/// A behavior: its slots and its blocks.
#[derive(Debug, Clone, Copy)]
pub struct BehaviorView<'a> {
    pub params: u32,
    pub locals: u32,
    /// The block it starts in.
    pub entry: u32,
    pub local_types: Words<'a>,
    blocks: Words<'a>,
    code: Bytecode<'a>,
}

/// A block: its statements, then its terminator.
#[derive(Debug, Clone, Copy)]
pub struct BlockView<'a> {
    pub stmts: Stmts<'a>,
    pub term: Term<'a>,
}

/// How a block ends. Expressions are refs into Exprs; blocks are
/// numbers within the behavior.
#[derive(Debug, Clone, Copy)]
pub enum Term<'a> {
    Goto(u32),
    If(u32, u32, u32),
    /// The head, and arms whose bodies are blocks.
    Match(u32, Arms<'a>),
    Wait {
        deferring: bool,
        outcomes: WaitArms<'a>,
        /// The duration, the guard and the block.
        timeout: Option<(u32, Option<u32>, u32)>,
    },
    Finish,
    Become {
        tap: bool,
        target: u32,
    },
    Bootloader,
    Reset,
}

/// What a wait's arm waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Press(Subject),
    Release(Subject),
    /// A host LED, by index, turning on (`Some(true)`), off, or either.
    Led(u8, Option<bool>),
    Suspend,
    Resume,
    Full,
}

/// Whose press or release; the `u32` are pattern refs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    SelfSource,
    Other(Option<u32>),
    Source(u32),
    Deferred(Option<u32>),
}

fn outcome(kind: u32, a: u32, b: u32) -> Option<Outcome> {
    let subject = || {
        Some(match a {
            0 if b == NONE => Subject::SelfSource,
            1 => Subject::Other(opt(b)),
            2 => Subject::Source(opt(b)?),
            3 => Subject::Deferred(opt(b)),
            _ => return None,
        })
    };
    let quiet = a == 0 && b == 0;
    Some(match kind {
        0 => Outcome::Press(subject()?),
        1 => Outcome::Release(subject()?),
        2 => Outcome::Led(
            u8::try_from(a).ok()?,
            match b {
                0 => Some(false),
                1 => Some(true),
                2 => None,
                _ => return None,
            },
        ),
        3 if quiet => Outcome::Suspend,
        4 if quiet => Outcome::Resume,
        5 if quiet => Outcome::Full,
        _ => return None,
    })
}

/// A wait's arms, 5 words each: the outcome (3), the guard and the
/// block. Every outcome was checked when the block was read.
#[derive(Debug, Clone, Copy)]
pub struct WaitArms<'a>(Words<'a>);

impl WaitArms<'_> {
    pub fn len(&self) -> u32 {
        self.0.len() / 5
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Iterator for WaitArms<'_> {
    type Item = (Outcome, Option<u32>, u32);

    fn next(&mut self) -> Option<Self::Item> {
        let w = self.0;
        let o = outcome(w.get(0)?, w.get(1)?, w.get(2)?)?;
        let arm = (o, opt(w.get(3)?), w.get(4)?);
        self.0 = w.slice(5, w.len() - 5)?;
        Some(arm)
    }
}

fn flag(w: u32) -> Option<bool> {
    match w {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

impl<'a> BehaviorView<'a> {
    pub fn blocks_len(&self) -> u32 {
        self.blocks.len()
    }

    /// Block `j`.
    pub fn block(&self, j: u32) -> Option<BlockView<'a>> {
        let w = self.code.rest(Section::Behaviors, self.blocks.get(j)?)?;
        let stmts = items(&w, 1, w.get(0)?, 3)?;
        let t = w.slice(1 + stmts.len(), w.len().checked_sub(1 + stmts.len())?)?;
        let at = |i| t.get(i);
        let term = match at(0)? {
            0 => Term::Goto(at(1)?),
            1 => Term::If(at(1)?, at(2)?, at(3)?),
            2 => Term::Match(at(1)?, Arms(items(&t, 3, at(2)?, 3)?)),
            3 => {
                let n = at(2)?;
                let arms = items(&t, 3, n, 5)?;
                if WaitArms(arms).count() as u32 != n {
                    // An outcome that is not one.
                    return None;
                }
                let end = 3 + arms.len();
                let (d, g, b) = (at(end)?, at(end + 1)?, at(end + 2)?);
                let timeout = match d {
                    NONE if g == NONE && b == NONE => None,
                    NONE => return None,
                    d => Some((d, opt(g), b)),
                };
                Term::Wait {
                    deferring: flag(at(1)?)?,
                    outcomes: WaitArms(arms),
                    timeout,
                }
            }
            4 => Term::Finish,
            5 => Term::Become {
                tap: flag(at(1)?)?,
                target: at(2)?,
            },
            6 => Term::Bootloader,
            7 => Term::Reset,
            _ => return None,
        };
        Some(BlockView {
            stmts: Stmts(stmts),
            term,
        })
    }
}

impl<'a> Bytecode<'a> {
    pub fn behaviors_len(&self) -> u32 {
        self.table_len(Section::Behaviors)
    }

    pub fn behavior(&self, i: u32) -> Option<BehaviorView<'a>> {
        let w = self.rest(Section::Behaviors, self.entry(Section::Behaviors, i)?)?;
        let locals = w.get(1)?;
        let local_types = w.slice(4, locals)?;
        Some(BehaviorView {
            params: w.get(0)?,
            locals,
            entry: w.get(2)?,
            local_types,
            blocks: w.slice(4 + locals, w.get(3)?)?,
            code: *self,
        })
    }
}
