//! Behavior values as words (`docs/implementation/bytecode-format.md`,
//! Structures): `[structure, data…]`, padded with zeros to
//! `1 + behavior_data`. The data of a declared behavior is, argument by
//! argument, the argument's skeleton (its layout without the behaviors
//! in it), then the data of each behavior in it, in position order.
//!
//! Packing builds a value from a construction's arguments, or from a
//! constant; unpacking turns one back into a behavior's parameters. Both
//! walk the parameter types in the same order.

use jobo_bytecode::{NONE, StructureKind, Ty};

use crate::fault::Fault;
use crate::machine::{Locals, Machine, R};

impl Machine<'_, '_> {
    /// The words of a behavior value.
    pub(crate) fn behavior_words(&self) -> usize {
        self.behavior_data as usize + 1
    }

    /// The data words of structure `s`; none for an absent one.
    fn data_of(&self, s: u32) -> R<usize> {
        if s == NONE {
            return Ok(0);
        }
        match self.code.structure(s) {
            Some(v) => Ok(v.data as usize),
            None => self.fail(Fault::Bytecode),
        }
    }

    /// Turns the arguments of declared behavior `id`, in their layouts on
    /// the stack from `base`, into the behavior value, left at `base`.
    pub(crate) fn pack(&mut self, id: u32, base: usize) -> R {
        let Some(b) = self.code.behavior(id) else {
            return self.fail(Fault::Callable);
        };
        let params = || b.local_types.take(b.params as usize);
        let mut positions = 0usize;
        let mut args = 0usize;
        for t in params() {
            let l = self.layout(t)?;
            positions += l.positions as usize;
            args += l.words as usize;
        }
        if self.sp != base + args {
            return self.fail(Fault::Bytecode);
        }
        let data = self.alloc(self.behavior_data as usize)?;
        let children = self.alloc(positions)?;
        // Where the next data word and the next child go.
        let mut d = data;
        let mut c = children;
        let mut at = base;
        for t in params() {
            // The argument's skeleton, and its behaviors: each one's
            // structure and the place of its value, two words each,
            // above everything else.
            let found = self.sp;
            self.skeleton_out(t, at, &mut d, data)?;
            let mut e = found;
            while e < self.sp {
                let (s, from) = (self.stack[e], self.stack[e + 1] as usize);
                self.stack[c] = s;
                c += 1;
                let n = self.data_of(s)?;
                if d + n > data + self.behavior_data as usize {
                    return self.fail(Fault::Bytecode);
                }
                self.stack.copy_within(from + 1..from + 1 + n, d);
                d += n;
                e += 2;
            }
            self.sp = found;
            at += self.words(t)?;
        }
        let Some(s) = self
            .code
            .find_structure(id, &self.stack[children..children + positions])
        else {
            // A shape the compiler did not list: past `MAX_STRUCTURES`,
            // or damaged bytecode.
            return self.fail(Fault::NotBehavior);
        };
        let n = self.behavior_data as usize;
        // The value takes one word more than its data: past what was
        // allocated when there are no arguments and no children.
        if base + 1 + n > self.stack.len() {
            return self.fail(Fault::Storage);
        }
        self.stack[base] = s;
        self.stack.copy_within(data..data + n, base + 1);
        self.sp = base + 1 + n;
        Ok(())
    }

    /// Writes the skeleton of the value of type `t` at `at` to the data
    /// from `*d` (which must stay within `behavior_data` words from
    /// `data`), and pushes each behavior in it as its structure and place.
    fn skeleton_out(&mut self, t: u32, at: usize, d: &mut usize, data: usize) -> R {
        let l = self.layout(t)?;
        let end = data + self.behavior_data as usize;
        match self.ty(t)? {
            Ty::Behavior => {
                let s = self.stack[at];
                self.push(s)?;
                self.push(at as u32)?;
            }
            Ty::Option(x) => {
                let tag = self.stack[at];
                self.put(d, end, tag)?;
                let skeleton = self.layout(x)?.skeleton as usize;
                if tag == 1 {
                    self.skeleton_out(x, at + 1, d, data)?;
                } else {
                    *d += skeleton;
                    self.absent(self.layout(x)?.positions)?;
                }
            }
            Ty::Record { fields, .. } => {
                let mut off = at;
                for f in fields {
                    self.skeleton_out(f, off, d, data)?;
                    off += self.words(f)?;
                }
            }
            Ty::Enum { variants, .. } => {
                let tag = self.stack[at];
                self.put(d, end, tag)?;
                let Some(fields) = variants.into_iter().nth(tag as usize) else {
                    return self.fail(Fault::Operand);
                };
                let start = *d;
                let found = self.sp;
                let mut off = at + 1;
                for f in fields {
                    self.skeleton_out(f, off, d, data)?;
                    off += self.words(f)?;
                }
                *d = start + l.skeleton as usize - 1;
                let had = ((self.sp - found) / 2) as u32;
                self.absent(l.positions - had)?;
            }
            _ => {
                let n = l.words as usize;
                if *d + n > end {
                    return self.fail(Fault::Bytecode);
                }
                self.stack.copy_within(at..at + n, *d);
                *d += n;
            }
        }
        if *d > end {
            return self.fail(Fault::Bytecode);
        }
        Ok(())
    }

    /// One data word.
    fn put(&mut self, d: &mut usize, end: usize, w: u32) -> R {
        if *d >= end {
            return self.fail(Fault::Bytecode);
        }
        self.stack[*d] = w;
        *d += 1;
        Ok(())
    }

    /// Pushes `n` absent behaviors.
    fn absent(&mut self, n: u32) -> R {
        for _ in 0..n {
            self.push(NONE)?;
            self.push(0)?;
        }
        Ok(())
    }

    /// Writes the parameters of the declared behavior that the behavior
    /// value at `at` on the stack holds into the frame, which must be
    /// zero. The behavior's id.
    pub(crate) fn unpack(&mut self, at: usize) -> R<u32> {
        let s = self.stack[at];
        let Some(v) = self.code.structure(s) else {
            return self.fail(Fault::NotBehavior);
        };
        let StructureKind::Decl(id) = v.kind else {
            return self.fail(Fault::NotBehavior);
        };
        let Some(b) = self.code.behavior(id) else {
            return self.fail(Fault::Callable);
        };
        let mut children = v.children;
        let mut d = at + 1;
        let end = at + self.behavior_words();
        let mut off = 0usize;
        for t in b.local_types.take(b.params as usize) {
            let found = self.sp;
            self.skeleton_in(t, off, &mut d, end)?;
            // The behaviors of this parameter: each one's structure and
            // its data, in position order.
            let mut e = found;
            while e < self.sp {
                let place = self.stack[e] as usize;
                let Some(c) = children.next() else {
                    return self.fail(Fault::Bytecode);
                };
                if c != NONE {
                    let n = self.data_of(c)?;
                    if d + n > end || place + 1 + n > self.frame.len() {
                        return self.fail(Fault::Bytecode);
                    }
                    self.frame[place] = c;
                    self.frame[place + 1..place + 1 + n].copy_from_slice(&self.stack[d..d + n]);
                    d += n;
                }
                e += 1;
            }
            self.sp = found;
            off += self.words(t)?;
        }
        if !matches!(self.locals, Locals::Frame) {
            return self.fail(Fault::Bytecode);
        }
        Ok(id)
    }

    /// Writes the value of type `t` whose skeleton is at `*d` into the
    /// frame at `off`, and pushes the frame place of each behavior in it.
    fn skeleton_in(&mut self, t: u32, off: usize, d: &mut usize, end: usize) -> R {
        let l = self.layout(t)?;
        if off + l.words as usize > self.frame.len() {
            return self.fail(Fault::Storage);
        }
        match self.ty(t)? {
            Ty::Behavior => self.push(off as u32)?,
            Ty::Option(x) => {
                let tag = self.take(d, end)?;
                self.frame[off] = tag;
                let xl = self.layout(x)?;
                if tag == 1 {
                    self.skeleton_in(x, off + 1, d, end)?;
                } else {
                    *d += xl.skeleton as usize;
                    self.places(xl.positions, off)?;
                }
            }
            Ty::Record { fields, .. } => {
                let mut o = off;
                for f in fields {
                    self.skeleton_in(f, o, d, end)?;
                    o += self.words(f)?;
                }
            }
            Ty::Enum { variants, .. } => {
                let tag = self.take(d, end)?;
                self.frame[off] = tag;
                let Some(fields) = variants.into_iter().nth(tag as usize) else {
                    return self.fail(Fault::Bytecode);
                };
                let start = *d;
                let found = self.sp;
                let mut o = off + 1;
                for f in fields {
                    self.skeleton_in(f, o, d, end)?;
                    o += self.words(f)?;
                }
                *d = start + l.skeleton as usize - 1;
                let had = (self.sp - found) as u32;
                self.places(l.positions - had, off)?;
            }
            _ => {
                let n = l.words as usize;
                if *d + n > end {
                    return self.fail(Fault::Bytecode);
                }
                self.frame[off..off + n].copy_from_slice(&self.stack[*d..*d + n]);
                *d += n;
            }
        }
        if *d > end {
            return self.fail(Fault::Bytecode);
        }
        Ok(())
    }

    /// One data word, read.
    fn take(&mut self, d: &mut usize, end: usize) -> R<u32> {
        if *d >= end {
            return self.fail(Fault::Bytecode);
        }
        let w = self.stack[*d];
        *d += 1;
        Ok(w)
    }

    /// Pushes `n` places for absent behaviors: a place no child is
    /// written to, since an absent child is `NONE`.
    fn places(&mut self, n: u32, off: usize) -> R {
        for _ in 0..n {
            self.push(off as u32)?;
        }
        Ok(())
    }

    /// Pushes the value of type `t` that the constant at `c` holds, where
    /// `t` holds a behavior: the constant names its parts by ref.
    pub(crate) fn constant_tree(&mut self, c: u32, t: u32) -> R {
        let l = self.layout(t)?;
        if l.positions == 0 {
            return self.plain_constant(c, t);
        }
        let base = self.sp;
        let word = |m: &Self, at: u32| m.code.constant(c.checked_add(at)?, 1)?.get(0);
        match self.ty(t)? {
            Ty::Behavior => {
                let Some(b) = self.code.behavior_const(c) else {
                    return self.fail(Fault::Bytecode);
                };
                match b {
                    jobo_bytecode::BehaviorConst::Hold(w) => {
                        let (Some(x), Some(y)) = (w.get(0), w.get(1)) else {
                            return self.fail(Fault::Bytecode);
                        };
                        self.load(&[0, x, y])?;
                    }
                    jobo_bytecode::BehaviorConst::Bootloader => self.push(1)?,
                    jobo_bytecode::BehaviorConst::Reset => self.push(2)?,
                    jobo_bytecode::BehaviorConst::Decl { id, args } => {
                        for (ty, r) in args {
                            self.constant_tree(r, ty)?;
                        }
                        return self.pack(id, base);
                    }
                }
            }
            Ty::Record { fields, .. } => {
                for (i, f) in fields.enumerate() {
                    let Some(part) = self.code.const_part(c, i as u32) else {
                        return self.fail(Fault::Bytecode);
                    };
                    self.constant_tree(part, f)?;
                }
            }
            Ty::Option(x) => match word(self, 0) {
                Some(0) => self.push(0)?,
                Some(1) => {
                    let Some(part) = self.code.const_part(c, 1) else {
                        return self.fail(Fault::Bytecode);
                    };
                    self.push(1)?;
                    self.constant_tree(part, x)?;
                }
                _ => return self.fail(Fault::Bytecode),
            },
            Ty::Enum { variants, .. } => {
                let Some(v) = word(self, 0) else {
                    return self.fail(Fault::Bytecode);
                };
                let Some(fields) = variants.into_iter().nth(v as usize) else {
                    return self.fail(Fault::Bytecode);
                };
                self.push(v)?;
                for (i, f) in fields.enumerate() {
                    let Some(part) = self.code.const_part(c, 1 + i as u32) else {
                        return self.fail(Fault::Bytecode);
                    };
                    self.constant_tree(part, f)?;
                }
            }
            _ => return self.fail(Fault::Bytecode),
        }
        self.fit(base, t)
    }
}
