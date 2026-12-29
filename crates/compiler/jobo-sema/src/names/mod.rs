//! Names (Rules 7.17, 10.3, 10.5, 10.14): the module table — every
//! top-level name, the standard-library imports and the keysets — and
//! the resolution of every name in the bodies (`scope`).

mod keyset;
mod mirror;
mod scope;

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::{self, DeclKind, TopItem, TypeBody};

use std::rc::Rc;

use crate::builtins::{self, BuiltinType, Constant, Limit, Vocab};
use crate::diag::{DiagKind, Diagnostic};
use crate::features::{Feature, Gate};
use crate::modules::{self, Imported, ModuleRef};
use crate::units::{UnitId, Units};

pub(crate) use keyset::KeysetInfo;
pub(crate) use mirror::origin as mirror_origin;

/// A top-level item of the module, by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct DeclId(pub u32);

/// A user-defined type, by index into [`ModuleTable::types`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TypeId(pub u32);

/// A keyset, by index into [`ModuleTable::keysets`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct KeysetId(pub u32);

/// A parameter or local variable, by index into [`Resolutions::locals`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LocalId(pub u32);

/// What a name refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entity {
    Type(TypeId),
    Variant(TypeId, u32),
    Const(DeclId),
    Fn(DeclId),
    Behavior(DeclId),
    Keymap(DeclId),
    /// A base or layer block (Rules 8.5, 8.6).
    Block(DeclId),
    /// A shared state variable (Rule 3.6).
    State(DeclId),
    Hardware(DeclId),
    Board(DeclId),
    Connector(DeclId),
    Keyset(KeysetId),
    Key(KeysetId, u32),
    Encoder(KeysetId, u32),
    Indicator(KeysetId, u32),
    BuiltinType(BuiltinType),
    Constant(Constant),
    Limit(Limit),
    Vocab(Vocab),
    /// A declaration of an imported module: the module, its item.
    Imported(u32, u32),
    /// An imported declaration of a later step (Rule 7.26), not yet
    /// reported where it is used.
    LeftOut,
    /// An MCU of `intrinsic.mcu`.
    Mcu(jobo_bytecode::target::Mcu),
    /// A bootloader of `intrinsic.boot`.
    Bootloader(jobo_bytecode::target::Bootloader),
    Module(ModuleRef),
    Local(LocalId),
    /// Left out (Rule 7.26), or already reported: nothing more is said.
    Error,
}

/// Where a type of another module is declared: the unit, and the type's
/// number there (never a mirror's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Origin {
    pub unit: UnitId,
    pub ty: TypeId,
}

/// A user-defined type: one of the module's own, or a *mirror* of an
/// imported module's type, which stands for it in this module.
#[derive(Debug, Clone)]
pub(crate) struct UserType {
    /// Its declaration, for one of the module's own.
    pub decl: Option<DeclId>,
    pub name: String,
    /// For a mirror, the type it stands for.
    pub origin: Option<Origin>,
    /// The variants' names, for an enumeration.
    pub variants: Vec<String>,
    /// Some variant carries values (it is then not enumerable, Rule 7.11).
    pub has_values: bool,
    pub is_record: bool,
}

/// What kind of local a name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalKind {
    Param,
    Let,
    Var,
    /// A `for` loop's variable.
    Loop,
    /// Bound by a pattern or a wait's outcome.
    Pattern,
}

#[derive(Debug, Clone)]
pub(crate) struct LocalInfo {
    pub name: String,
    pub span: Span,
    pub kind: LocalKind,
}

/// The module's top-level names.
#[derive(Debug, Default)]
pub(crate) struct ModuleTable {
    /// Unqualified names: declarations and imported names, with where
    /// they were declared.
    pub names: HashMap<String, (Entity, Span)>,
    /// Module aliases of `import intrinsic.mcu;`.
    pub aliases: HashMap<String, ModuleRef>,
    pub types: Vec<UserType>,
    /// Unqualified variant names, with every type that has one.
    pub variants: HashMap<String, Vec<(TypeId, u32)>>,
    pub keysets: Vec<KeysetInfo>,
    /// The keyset of the hardware that `main` names.
    pub program_keyset: Option<KeysetId>,
    /// An entry module whose `main` names no hardware: upper names that
    /// name nothing could be its keyset's, so they are `Entity::Error`.
    pub program_unknown: bool,
    /// The modules the loader gave, as their units hold them.
    pub imported: Vec<Rc<Imported>>,
    /// The mirror of each imported module's type this module reaches.
    pub mirrors: HashMap<Origin, TypeId>,
    /// The mirror of each exported type, by its module (in
    /// [`ModuleTable::imported`]) and item.
    pub imported_types: HashMap<(u32, u32), TypeId>,
}

/// The entity of every name expression and pattern, by span, and the
/// locals.
#[derive(Debug, Default)]
pub(crate) struct Resolutions {
    pub entities: HashMap<Span, Entity>,
    pub locals: Vec<LocalInfo>,
}

impl ModuleTable {
    /// The entity an unqualified name refers to at module level, after
    /// the built-in types and vocabulary and before the prelude.
    pub(crate) fn lookup(&self, name: &str) -> Option<Lookup> {
        if let Some(t) = builtins::builtin_type(name) {
            return Some(Lookup::Found(Entity::BuiltinType(t)));
        }
        if let Some(v) = builtins::vocab(name) {
            return Some(Lookup::Found(Entity::Vocab(v)));
        }
        if let Some(&(e, _)) = self.names.get(name) {
            return Some(Lookup::Found(e));
        }
        if let Some(m) = self.aliases.get(name) {
            return Some(Lookup::Found(Entity::Module(*m)));
        }
        if let Some(vs) = self.variants.get(name) {
            return Some(match vs.as_slice() {
                [(t, i)] => Lookup::Found(Entity::Variant(*t, *i)),
                _ => Lookup::Ambiguous,
            });
        }
        if let Some(ks) = self.program_keyset
            && let Some(e) = self.keysets[ks.0 as usize].member(ks, name)
        {
            return Some(Lookup::Found(e));
        }
        builtins::constant(name)
            .map(|c| Lookup::Found(Entity::Constant(c)))
            .or_else(|| {
                (self.program_unknown && name.starts_with(|c: char| c.is_ascii_uppercase()))
                    .then_some(Lookup::Found(Entity::Error))
            })
    }

    /// `Base.Name`: a variant, a key of a keyset, a built-in constant, or
    /// a declaration of a std module.
    pub(crate) fn qualified(&self, base: Entity, name: &str) -> Option<Entity> {
        match base {
            Entity::BuiltinType(t) => builtins::constant_of(t, name)
                .map(Entity::Constant)
                .or_else(|| builtins::limit(t, name).map(Entity::Limit)),
            Entity::Type(t) => {
                let i = self.types[t.0 as usize]
                    .variants
                    .iter()
                    .position(|v| v == name)?;
                Some(Entity::Variant(t, i as u32))
            }
            Entity::Keyset(k) => self.keysets[k.0 as usize].member(k, name),
            Entity::Module(ModuleRef::Mcu) => {
                jobo_bytecode::target::Mcu::from_name(name).map(Entity::Mcu)
            }
            Entity::Module(ModuleRef::Boot) => {
                jobo_bytecode::target::Bootloader::from_name(name).map(Entity::Bootloader)
            }
            Entity::Module(ModuleRef::Loaded(m)) => {
                let module = &self.imported[m as usize];
                let item = module.export(name)?;
                if let Some(&t) = self.imported_types.get(&(m, item)) {
                    return Some(Entity::Type(t));
                }
                // A declaration of a later step: reported where it is
                // imported or used, then nothing more (Rule 7.26).
                Some(if module.left_out(item) {
                    Entity::LeftOut
                } else {
                    Entity::Imported(m, item)
                })
            }
            Entity::Error => Some(Entity::Error),
            _ => None,
        }
    }

    /// The type, keyset or module `e` names, if it is a name or a
    /// qualified name of one (`m.V` in `m.V.Vy`). A name for which
    /// `local` holds is a local, which qualifies nothing; `record` is
    /// told each qualifier found, by its span.
    pub(crate) fn qualifier(
        &self,
        e: &ast::Expr,
        local: &dyn Fn(&str) -> bool,
        record: &mut dyn FnMut(Span, Entity),
    ) -> Option<Entity> {
        let b = match &e.kind {
            ast::ExprKind::Name(n) if !local(&n.text) => match self.lookup(&n.text) {
                Some(Lookup::Found(b)) => b,
                _ => return None,
            },
            ast::ExprKind::Field { expr, name } => {
                let base = self.qualifier(expr, local, record)?;
                self.qualified(base, &name.text)?
            }
            _ => return None,
        };
        if !matches!(
            b,
            Entity::BuiltinType(_) | Entity::Type(_) | Entity::Keyset(_) | Entity::Module(_)
        ) {
            return None;
        }
        record(e.span, b);
        Some(b)
    }

    /// What the value path `e` (`K0`, `HostKey.A`, `m.X`) names where no
    /// local is in scope, resolved as a name in a body is (Rules 7.17,
    /// 10.5): the names of a timeline (Rules 10.15, 11.21). `None` if it
    /// names nothing.
    pub(crate) fn value_path(&self, e: &ast::Expr) -> Option<Lookup> {
        match &e.kind {
            ast::ExprKind::Name(n) => self.lookup(&n.text),
            ast::ExprKind::Field { expr, name } => {
                let base = self.qualifier(expr, &|_| false, &mut |_, _| {})?;
                self.qualified(base, &name.text).map(Lookup::Found)
            }
            _ => None,
        }
    }
}

/// The result of an unqualified lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lookup {
    Found(Entity),
    /// A variant name that several types have.
    Ambiguous,
}

/// Builds the module table, then resolves every body. `imported`: the
/// module is not the entry module; `units`: the modules it imports,
/// already checked.
pub(crate) fn resolve(
    module: &ast::Module,
    imported: bool,
    gate: &Gate,
    units: &Units,
    out: &mut Vec<Diagnostic>,
) -> (ModuleTable, Resolutions) {
    let mut table = ModuleTable::default();
    declare(module, gate, &mut table, out);
    import(module, gate, units, &mut table, out);
    table.program_keyset = if imported {
        // The program's keyset, which only the entry module knows
        // (Rule 10.8).
        table.keysets.push(keyset::opaque());
        Some(KeysetId(table.keysets.len() as u32 - 1))
    } else {
        keyset::program_keyset(module, &table)
    };
    // An entry module whose `main` names no hardware: its error is
    // reported at `main`, and the names of the program's keyset are not
    // reported one by one.
    table.program_unknown = table.program_keyset.is_none()
        && module.items.iter().any(
            |item| matches!(item, TopItem::Decl(d) if matches!(d.kind, DeclKind::Main { .. })),
        );
    let res = scope::resolve_bodies(module, gate, &table, out);
    (table, res)
}

fn declare(module: &ast::Module, gate: &Gate, table: &mut ModuleTable, out: &mut Vec<Diagnostic>) {
    let mut keysets = Vec::new();
    for (i, item) in module.items.iter().enumerate() {
        let TopItem::Decl(d) = item else { continue };
        let id = DeclId(i as u32);
        let gated = gate.declaration[i];
        let (name, entity) = match &d.kind {
            DeclKind::Type { name, body } => {
                let t = TypeId(table.types.len() as u32);
                let (variants, is_record) = match body {
                    TypeBody::Variants(vs) => {
                        (vs.iter().map(|v| v.name.text.clone()).collect(), false)
                    }
                    TypeBody::Record(_) => (Vec::new(), true),
                };
                let has_values = matches!(body, TypeBody::Variants(vs) if vs.iter().any(|v| !v.fields.is_empty()));
                for (k, v) in variants.iter().enumerate() {
                    table
                        .variants
                        .entry(v.clone())
                        .or_default()
                        .push((t, k as u32));
                }
                table.types.push(UserType {
                    decl: Some(id),
                    name: name.text.clone(),
                    origin: None,
                    variants,
                    has_values,
                    is_record,
                });
                (name, Entity::Type(t))
            }
            DeclKind::Const { name, .. } => (name, Entity::Const(id)),
            DeclKind::Fn { name, .. } => (name, Entity::Fn(id)),
            DeclKind::Behavior { name, .. } => (name, Entity::Behavior(id)),
            DeclKind::Keymap { name, .. } => (name, Entity::Keymap(id)),
            DeclKind::Base { name, .. } | DeclKind::Layer { name, .. } => (name, Entity::Block(id)),
            DeclKind::Hardware { name, .. } => {
                keysets.push((i, d.as_ref()));
                (name, Entity::Hardware(id))
            }
            DeclKind::Keyset { name, .. } => {
                if !gated {
                    keysets.push((i, d.as_ref()));
                }
                (name, Entity::Error)
            }
            DeclKind::Board { name, .. } => (name, Entity::Board(id)),
            DeclKind::Connector { name, .. } => (name, Entity::Connector(id)),
            DeclKind::State { name, .. } => (name, Entity::State(id)),
            DeclKind::Resident { name, .. } | DeclKind::Mapping { name, .. } => {
                (name, Entity::Error)
            }
            DeclKind::Main { .. } | DeclKind::Bind { .. } => continue,
        };
        let entity = if gated { Entity::Error } else { entity };
        add_name(table, name, entity, out);
    }
    for (i, d) in keysets {
        let k = KeysetId(table.keysets.len() as u32);
        if let Some(info) = keyset::keyset_of(DeclId(i as u32), d) {
            if let DeclKind::Keyset { name, .. } = &d.kind {
                table
                    .names
                    .insert(name.text.clone(), (Entity::Keyset(k), name.span));
            }
            table.keysets.push(info);
        }
    }
    // A declaration must not reuse a key, encoder or indicator name of a
    // keyset in scope (Rule 7.17).
    let mut clashes = Vec::new();
    for ks in &table.keysets {
        for member in ks.members() {
            if let Some(&(_, span)) = table.names.get(&member.text) {
                out.push(Diagnostic::new(
                    span,
                    DiagKind::DuplicateName { first: member.span },
                ));
                clashes.push(member.text.clone());
            }
        }
    }
    // The reported declaration means nothing more.
    for name in clashes {
        if let Some(entry) = table.names.get_mut(&name) {
            entry.0 = Entity::Error;
        }
    }
}

fn add_name(table: &mut ModuleTable, name: &ast::Name, entity: Entity, out: &mut Vec<Diagnostic>) {
    if builtins::builtin_type(&name.text).is_some() || builtins::vocab(&name.text).is_some() {
        out.push(Diagnostic::new(name.span, DiagKind::ShadowsBuiltin));
        return;
    }
    if let Some(&(_, first)) = table.names.get(&name.text) {
        out.push(Diagnostic::new(
            name.span,
            DiagKind::DuplicateName { first },
        ));
        return;
    }
    table.names.insert(name.text.clone(), (entity, name.span));
}

/// Imports (Rules 10.3, 10.14). An imported name that the module also
/// declares, or that another import brings in, is an error at the import
/// (Rule 10.5).
fn import(
    module: &ast::Module,
    gate: &Gate,
    units: &Units,
    table: &mut ModuleTable,
    out: &mut Vec<Diagnostic>,
) {
    for (i, imp) in module.imports.iter().enumerate() {
        let path: Vec<&str> = imp.path.iter().map(|n| n.text.as_str()).collect();
        let last = imp.path.last().expect("an import has a path");
        if gate.import[i] {
            // Left out: its names refer to nothing that can be checked.
            match &imp.names {
                Some(names) => names.iter().for_each(|n| {
                    table
                        .names
                        .entry(n.text.clone())
                        .or_insert((Entity::Error, n.span));
                }),
                None => {
                    table
                        .names
                        .entry(last.text.clone())
                        .or_insert((Entity::Error, last.span));
                }
            }
            continue;
        }
        let loaded = if path == [modules::INTRINSIC, "mcu"] {
            Some(ModuleRef::Mcu)
        } else if path == [modules::INTRINSIC, "boot"] {
            Some(ModuleRef::Boot)
        } else if path[0] == modules::INTRINSIC {
            None
        } else {
            // A module on an import cycle, or one the loader does not
            // have, has no unit (Rule 10.13's order checks it first).
            units.at(&path).map(|u| {
                table
                    .imported
                    .push(Rc::clone(&units.list[u.0 as usize].module));
                let m = table.imported.len() as u32 - 1;
                mirror::module(table, units, m, u);
                ModuleRef::Loaded(m)
            })
        };
        let Some(m) = loaded else {
            out.push(Diagnostic::new(imp.span, DiagKind::UnknownModule));
            // Its names were reported with it.
            for n in imp.names.iter().flatten().chain([last]) {
                table
                    .names
                    .entry(n.text.clone())
                    .or_insert((Entity::Error, n.span));
            }
            continue;
        };
        match &imp.names {
            None => {
                table.aliases.insert(last.text.clone(), m);
            }
            Some(names) => {
                let mut shadowed: Vec<&str> = Vec::new();
                for n in names {
                    let entity = match table.qualified(Entity::Module(m), &n.text) {
                        Some(Entity::LeftOut) => {
                            out.push(Diagnostic::new(
                                n.span,
                                DiagKind::LeftOut {
                                    feature: Feature::Imported,
                                },
                            ));
                            Entity::Error
                        }
                        Some(e) => e,
                        None => {
                            out.push(Diagnostic::new(n.span, DiagKind::UnknownName));
                            continue;
                        }
                    };
                    // A declaration that shadows a built-in constant in
                    // its own module is used qualified elsewhere (Rule
                    // 7.17): the built-in stays in scope here. Reported
                    // once per name, and not on top of an error already
                    // reported for it.
                    if crate::builtins::constant(&n.text).is_some() {
                        if !matches!(entity, Entity::Error) && !shadowed.contains(&n.text.as_str())
                        {
                            out.push(Diagnostic::new(
                                n.span,
                                DiagKind::ShadowingImport { module: last.span },
                            ));
                        }
                        shadowed.push(n.text.as_str());
                        continue;
                    }
                    if let Some(&(_, first)) = table.names.get(&n.text) {
                        out.push(Diagnostic::new(n.span, DiagKind::DuplicateName { first }));
                        continue;
                    }
                    // A type in scope brings its variants (Rule 7.17).
                    if let Entity::Type(t) = entity {
                        for (k, v) in table.types[t.0 as usize]
                            .variants
                            .clone()
                            .into_iter()
                            .enumerate()
                        {
                            table.variants.entry(v).or_default().push((t, k as u32));
                        }
                    }
                    table.names.insert(n.text.clone(), (entity, n.span));
                }
            }
        }
    }
}
