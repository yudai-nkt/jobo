//! Runs of words inside a bytecode.

/// `len` words of the bytecode, from word `at`. As an iterator it gives
/// them in order.
#[derive(Debug, Clone, Copy)]
pub struct Words<'a> {
    bytes: &'a [u8],
    at: u32,
    len: u32,
}

impl<'a> Words<'a> {
    pub(crate) fn new(bytes: &'a [u8], at: u32, len: u32) -> Words<'a> {
        Words { bytes, at, len }
    }

    pub fn len(&self) -> u32 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The `i`th word.
    pub fn get(&self, i: u32) -> Option<u32> {
        if i >= self.len {
            return None;
        }
        let k = (self.at as usize).checked_add(i as usize)?.checked_mul(4)?;
        let b = self.bytes.get(k..k.checked_add(4)?)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// The words from `from`, `n` of them, if they are inside.
    pub fn slice(&self, from: u32, n: u32) -> Option<Words<'a>> {
        if from.checked_add(n)? > self.len {
            return None;
        }
        Some(Words::new(self.bytes, self.at + from, n))
    }
}

impl Iterator for Words<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        let w = self.get(0)?;
        self.at += 1;
        self.len -= 1;
        Some(w)
    }
}
