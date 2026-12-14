//! Keysets (Rules 7.4, 10.6, 10.8): the names a keyset or a hardware
//! declaration that declares its own keys defines, and the program's
//! keyset. The values of hardware parts are checked with ch. 4 (plan 3c).

use jobo_syntax::ast::{self, Cell, DeclKind, ExprKind, PartKind, TopItem, Type};

use super::{DeclId, Entity, KeysetId, ModuleTable};

/// The names one keyset defines.
#[derive(Debug, Clone)]
pub(crate) struct KeysetInfo {
    pub name: String,
    pub decl: DeclId,
    pub keys: Vec<ast::Name>,
    pub encoders: Vec<ast::Name>,
    pub indicators: Vec<ast::Name>,
    /// Always empty while split keyboards are left out (Rule 4.10).
    pub halves: Vec<ast::Name>,
    /// For a hardware declaration written against a keyset: its name.
    /// Such a hardware declaration defines no names of its own.
    pub implements: Option<String>,
    /// The program's keyset as a module other than the entry module sees
    /// it (Rule 10.8): which keys, encoders and halves exist is not
    /// known, so it has none, and its `decl` means nothing.
    pub opaque: bool,
}

impl KeysetInfo {
    /// The key, encoder or indicator of this keyset named `name`.
    pub(crate) fn member(&self, id: KeysetId, name: &str) -> Option<Entity> {
        let find =
            |names: &[ast::Name]| names.iter().position(|n| n.text == name).map(|i| i as u32);
        if let Some(i) = find(&self.keys) {
            return Some(Entity::Key(id, i));
        }
        if let Some(i) = find(&self.encoders) {
            return Some(Entity::Encoder(id, i));
        }
        find(&self.indicators).map(|i| Entity::Indicator(id, i))
    }

    pub(crate) fn members(&self) -> impl Iterator<Item = &ast::Name> {
        self.keys
            .iter()
            .chain(&self.encoders)
            .chain(&self.indicators)
    }
}

/// The keyset a keyset or hardware declaration defines.
pub(super) fn keyset_of(decl: DeclId, d: &ast::Decl) -> Option<KeysetInfo> {
    let (name, implements, parts) = match &d.kind {
        DeclKind::Keyset { name, parts, .. } => (name, None, parts),
        DeclKind::Hardware {
            name,
            implements,
            parts,
        } => (name, implements.as_ref().and_then(type_name), parts),
        _ => return None,
    };
    let mut info = KeysetInfo {
        name: name.text.clone(),
        decl,
        keys: Vec::new(),
        encoders: Vec::new(),
        indicators: Vec::new(),
        halves: Vec::new(),
        implements: implements.clone(),
        opaque: false,
    };
    if implements.is_none() {
        collect(parts, false, &mut info);
    }
    Some(info)
}

fn type_name(t: &Type) -> Option<String> {
    match t {
        Type::Path { path, .. } => path.last().map(|n| n.text.clone()),
        _ => None,
    }
}

/// Keys are the wirings (`K0 = direct(…)`) and the row names of a
/// `keys` section; encoders and indicators are their named parts.
fn collect(parts: &[ast::Part], in_keys: bool, info: &mut KeysetInfo) {
    for p in parts {
        match &p.kind {
            PartKind::Section { name, parts, .. } => {
                collect(parts, in_keys || name.text == "keys", info)
            }
            PartKind::Wiring { name, .. } if in_keys => info.keys.push(name.clone()),
            PartKind::Row(cells) if in_keys => {
                for c in cells {
                    if let Cell::Expr(e) = c
                        && let ExprKind::Name(n) = &e.kind
                    {
                        info.keys.push(n.clone());
                    }
                }
            }
            PartKind::Named { kind, name, .. } if kind.text == "encoder" => {
                info.encoders.push(name.clone())
            }
            PartKind::Named { kind, name, .. } if kind.text == "indicator" => {
                info.indicators.push(name.clone())
            }
            _ => {}
        }
    }
}

/// The program's keyset in a module that is not the entry module.
pub(super) fn opaque() -> KeysetInfo {
    KeysetInfo {
        name: String::new(),
        decl: DeclId(u32::MAX),
        keys: Vec::new(),
        encoders: Vec::new(),
        indicators: Vec::new(),
        halves: Vec::new(),
        implements: None,
        opaque: true,
    }
}

/// The keyset of the hardware `main` names (`main = Firmware { hardware:
/// H, … }`): `H`'s own, or the keyset `H` implements.
pub(super) fn program_keyset(module: &ast::Module, table: &ModuleTable) -> Option<KeysetId> {
    let hardware = module.items.iter().find_map(|item| match item {
        TopItem::Decl(d) => match &d.kind {
            DeclKind::Main { value } => match &value.kind {
                ExprKind::Record { fields, .. } => {
                    fields
                        .iter()
                        .find_map(|(label, e)| match (&label.text[..], &e.kind) {
                            ("hardware", ExprKind::Name(n)) => Some(n.text.clone()),
                            _ => None,
                        })
                }
                _ => None,
            },
            _ => None,
        },
        _ => None,
    })?;
    let position = |name: &str| {
        table
            .keysets
            .iter()
            .position(|k| k.name == name)
            .map(|i| KeysetId(i as u32))
    };
    let own = position(&hardware)?;
    match &table.keysets[own.0 as usize].implements {
        Some(k) => position(k),
        None => Some(own),
    }
}
