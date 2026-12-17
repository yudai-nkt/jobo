//! Imported modules (Rule 10.3). Their sources come from the
//! [`Loader`](crate::Loader) the caller gives: the compiler knows nothing
//! of the standard library's contents. The package `intrinsic` is the
//! implementation's (Rule 10.2) and never comes from the loader: its
//! modules `intrinsic.mcu` and `intrinsic.boot` hold the MCU descriptions
//! and the bootloaders, which a program cannot write (Rule 10.10).

use jobo_syntax::ast::{self, DeclKind, TopItem};

use crate::Loader;
use crate::features::{self, Gate};

/// The package the implementation provides (Rule 10.2).
pub(crate) const INTRINSIC: &str = "intrinsic";

/// A module an import names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModuleRef {
    /// `intrinsic.mcu`.
    Mcu,
    /// `intrinsic.boot` (Rule 10.10).
    Boot,
    /// A module the loader gave, by index into the module table's list.
    Loaded(u32),
}

/// A module the loader gave, parsed, with what of it a later step has.
#[derive(Debug)]
pub(crate) struct Imported {
    /// Its path (`["std", "behaviors"]`), which identifies it.
    pub path: Vec<String>,
    pub tree: ast::Module,
    pub gate: Gate,
}

impl Imported {
    /// The item of the exported declaration named `name`.
    pub(crate) fn export(&self, name: &str) -> Option<u32> {
        self.tree
            .items
            .iter()
            .position(|item| match item {
                TopItem::Decl(d) => d.export && decl_name(&d.kind) == Some(name),
                _ => false,
            })
            .map(|i| i as u32)
    }

    /// Whether item `i` is an exported declaration.
    pub(crate) fn exports_item(&self, i: u32) -> bool {
        matches!(self.tree.items.get(i as usize), Some(TopItem::Decl(d)) if d.export)
    }

    /// Whether item `i` uses a feature of a later step (Rule 7.26).
    pub(crate) fn left_out(&self, i: u32) -> bool {
        self.gate.declaration[i as usize] || self.gate.body[i as usize]
    }

    pub(crate) fn decl(&self, i: u32) -> Option<&ast::Decl> {
        match &self.tree.items[i as usize] {
            TopItem::Decl(d) => Some(d),
            _ => None,
        }
    }
}

/// Loads and parses the module at `path`. Its declarations are trusted
/// (the standard library draws no diagnostics of its own, Rule 9.1);
/// only what a later step has is noted, per declaration.
pub(crate) fn load(loader: &dyn Loader, path: &[&str]) -> Option<Imported> {
    let src = loader.load(path)?;
    let tree = jobo_syntax::parse_module(&src).tree;
    let mut ignored = Vec::new();
    let gate = features::gate(&tree, true, &mut ignored);
    Some(Imported {
        path: path.iter().map(|p| String::from(*p)).collect(),
        tree,
        gate,
    })
}

fn decl_name(kind: &DeclKind) -> Option<&str> {
    match kind {
        DeclKind::Type { name, .. }
        | DeclKind::Const { name, .. }
        | DeclKind::Fn { name, .. }
        | DeclKind::Behavior { name, .. }
        | DeclKind::Keymap { name, .. }
        | DeclKind::Base { name, .. }
        | DeclKind::Board { name, .. }
        | DeclKind::Connector { name, .. }
        | DeclKind::Hardware { name, .. }
        | DeclKind::Keyset { name, .. }
        | DeclKind::State { name, .. }
        | DeclKind::Layer { name, .. }
        | DeclKind::Resident { name, .. }
        | DeclKind::Mapping { name, .. } => Some(&name.text),
        DeclKind::Main { .. } | DeclKind::Bind { .. } => None,
    }
}
