//! The Exprs section, and statements, which stand inline.

use crate::format::{Bytecode, NONE, Section};
use crate::words::Words;

/// `NONE` as `None`.
pub(crate) fn opt(w: u32) -> Option<u32> {
    (w != NONE).then_some(w)
}

/// An expression node. Child expressions are refs into Exprs; operators,
/// coercions and statements are numbered as the format says.
#[derive(Debug, Clone, Copy)]
pub enum Expr<'a> {
    Const(u32),
    Local(u32),
    Call {
        func: u32,
        args: Words<'a>,
    },
    CallValue {
        callee: u32,
        args: Words<'a>,
    },
    Unary(u32, u32),
    Binary(u32, u32, u32),
    Field(u32, u32),
    Record(u32, Words<'a>),
    Variant(u32, u32, Words<'a>),
    Set(Words<'a>),
    If(u32, u32, u32),
    Match(u32, Arms<'a>),
    Block(Stmts<'a>, Option<u32>),
    While(u32, u32),
    For {
        var: u32,
        start: u32,
        end: u32,
        body: u32,
    },
    /// `for x in s` over a set: `var` takes each element of `set`,
    /// lowest index first.
    ForIn {
        var: u32,
        set: u32,
        body: u32,
    },
    Coerce(u32, u32),
    Host(u32),
    Behavior {
        id: u32,
        site: u32,
        args: Words<'a>,
    },
    Intent {
        key: u32,
        add: u32,
        suppress: u32,
    },
    Return(u32),
    SelfSource,
    State(u32),
    BaseValue(u32),
}

/// Match arms: each a pattern ref, a guard and a body (an expression
/// ref, or a block number in a behavior).
#[derive(Debug, Clone, Copy)]
pub struct Arms<'a>(pub(crate) Words<'a>);

impl Arms<'_> {
    pub fn len(&self) -> u32 {
        self.0.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Iterator for Arms<'_> {
    type Item = (u32, Option<u32>, u32);

    fn next(&mut self) -> Option<Self::Item> {
        let arm = (self.0.get(0)?, opt(self.0.get(1)?), self.0.get(2)?);
        self.0 = self.0.slice(3, self.0.len() - 3)?;
        Some(arm)
    }
}

/// A statement: its tag, its slot or variable, and its expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stmt {
    pub tag: u32,
    pub a: u32,
    pub expr: Option<u32>,
}

/// Statements, 3 words each.
#[derive(Debug, Clone, Copy)]
pub struct Stmts<'a>(pub(crate) Words<'a>);

impl Stmts<'_> {
    pub fn len(&self) -> u32 {
        self.0.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Iterator for Stmts<'_> {
    type Item = Stmt;

    fn next(&mut self) -> Option<Stmt> {
        let s = Stmt {
            tag: self.0.get(0)?,
            a: self.0.get(1)?,
            expr: opt(self.0.get(2)?),
        };
        self.0 = self.0.slice(3, self.0.len() - 3)?;
        Some(s)
    }
}

/// `n` items of `size` words from `at` in `w`.
pub(crate) fn items<'a>(w: &Words<'a>, at: u32, n: u32, size: u32) -> Option<Words<'a>> {
    w.slice(at, n.checked_mul(size)?)
}

/// Whether every word of `w` is `NONE` or a ref before `r`.
fn all_before(w: Words<'_>, r: u32) -> bool {
    w.into_iter().all(|x| x == NONE || x < r)
}

impl<'a> Bytecode<'a> {
    /// The expression node at `r`: its type and its kind. A child that
    /// is not before the node makes it ill-formed.
    pub fn expr(&self, r: u32) -> Option<(u32, Expr<'a>)> {
        let w = self.rest(Section::Exprs, r)?;
        let tag = w.get(0)?;
        let ty = w.get(1)?;
        let o = w.slice(2, w.len().checked_sub(2)?)?;
        let at = |i| o.get(i);
        // The words of the node that are child refs.
        let (e, kids) = match tag {
            0 => (Expr::Const(at(0)?), o.slice(0, 0)?),
            1 => (Expr::Local(at(0)?), o.slice(0, 0)?),
            2 | 3 => {
                let args = o.slice(2, at(1)?)?;
                let e = if tag == 2 {
                    Expr::Call { func: at(0)?, args }
                } else {
                    Expr::CallValue {
                        callee: at(0)?,
                        args,
                    }
                };
                if tag == 3 && at(0)? >= r {
                    return None;
                }
                (e, args)
            }
            4 => (Expr::Unary(at(0)?, at(1)?), o.slice(1, 1)?),
            5 => (Expr::Binary(at(0)?, at(1)?, at(2)?), o.slice(1, 2)?),
            6 => (Expr::Field(at(0)?, at(1)?), o.slice(0, 1)?),
            7 => {
                let es = o.slice(2, at(1)?)?;
                (Expr::Record(at(0)?, es), es)
            }
            8 => {
                let es = o.slice(3, at(2)?)?;
                (Expr::Variant(at(0)?, at(1)?, es), es)
            }
            9 => {
                let es = o.slice(1, at(0)?)?;
                (Expr::Set(es), es)
            }
            10 => (Expr::If(at(0)?, at(1)?, at(2)?), o.slice(0, 3)?),
            11 => {
                let arms = items(&o, 2, at(1)?, 3)?;
                if !Arms(arms).all(|(_, g, body)| g.is_none_or(|g| g < r) && body < r) {
                    return None;
                }
                (Expr::Match(at(0)?, Arms(arms)), o.slice(0, 1)?)
            }
            12 => {
                let n = at(0)?;
                let stmts = items(&o, 1, n, 3)?;
                if !Stmts(stmts).all(|s| s.expr.is_none_or(|x| x < r)) {
                    return None;
                }
                let tail = 1 + stmts.len();
                (Expr::Block(Stmts(stmts), opt(at(tail)?)), o.slice(tail, 1)?)
            }
            13 => (Expr::While(at(0)?, at(1)?), o.slice(0, 2)?),
            14 => (
                Expr::For {
                    var: at(0)?,
                    start: at(1)?,
                    end: at(2)?,
                    body: at(3)?,
                },
                o.slice(1, 3)?,
            ),
            15 => (Expr::Coerce(at(0)?, at(1)?), o.slice(1, 1)?),
            16 => (Expr::Host(at(0)?), o.slice(0, 0)?),
            17 => {
                let args = o.slice(3, at(2)?)?;
                (
                    Expr::Behavior {
                        id: at(0)?,
                        site: at(1)?,
                        args,
                    },
                    args,
                )
            }
            18 => (
                Expr::Intent {
                    key: at(0)?,
                    add: at(1)?,
                    suppress: at(2)?,
                },
                o.slice(0, 3)?,
            ),
            19 => (Expr::Return(at(0)?), o.slice(0, 1)?),
            20 => (Expr::SelfSource, o.slice(0, 0)?),
            21 => (Expr::State(at(0)?), o.slice(0, 0)?),
            22 => (Expr::BaseValue(at(0)?), o.slice(0, 0)?),
            23 => (
                Expr::ForIn {
                    var: at(0)?,
                    set: at(1)?,
                    body: at(2)?,
                },
                o.slice(1, 2)?,
            ),
            _ => return None,
        };
        all_before(kids, r).then_some((ty, e))
    }
}
