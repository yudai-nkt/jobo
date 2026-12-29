//! The Structures section: every shape a behavior value can have.

use crate::format::{Bytecode, NONE, Section};
use crate::words::Words;

/// What is at the root of a behavior value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureKind {
    /// An output item held while its press is (Rule 3.7).
    Hold,
    Bootloader,
    Reset,
    /// A declared behavior, by index.
    Decl(u32),
}

/// A structure: its root, how many data words a value of it holds, and
/// the structure at each behavior position of its arguments (`NONE`
/// where the value has none).
#[derive(Debug, Clone, Copy)]
pub struct StructureView<'a> {
    pub kind: StructureKind,
    pub data: u32,
    pub children: Words<'a>,
}

impl<'a> Bytecode<'a> {
    pub fn structures_len(&self) -> u32 {
        self.table_len(Section::Structures)
    }

    /// Structure `s`. Its children come before it: one that names
    /// itself or a later structure is ill-formed.
    pub fn structure(&self, s: u32) -> Option<StructureView<'a>> {
        let w = self.rest(Section::Structures, self.entry(Section::Structures, s)?)?;
        let kind = match (w.get(0)?, w.get(1)?) {
            (0, _) => StructureKind::Hold,
            (1, _) => StructureKind::Bootloader,
            (2, _) => StructureKind::Reset,
            (3, id) => StructureKind::Decl(id),
            _ => return None,
        };
        let children = w.slice(4, w.get(3)?)?;
        if !children.into_iter().all(|c| c == NONE || c < s) {
            return None;
        }
        Some(StructureView {
            kind,
            data: w.get(2)?,
            children,
        })
    }

    /// The structure of declared behavior `id` with `children`.
    pub fn find_structure(&self, id: u32, children: &[u32]) -> Option<u32> {
        (0..self.structures_len()).find(|&s| {
            self.structure(s).is_some_and(|v| {
                v.kind == StructureKind::Decl(id)
                    && v.children.len() as usize == children.len()
                    && v.children.into_iter().zip(children).all(|(a, b)| a == *b)
            })
        })
    }
}
