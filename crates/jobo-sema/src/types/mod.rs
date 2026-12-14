//! Types (Rule 7.1): an arena of interned types, written types lowered
//! into it, and the questions other rules ask of a type (enumerable,
//! Rule 7.11; equality, Rule 7.12).

mod decls;

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast;

use crate::builtins::BuiltinType;
use crate::diag::{DiagKind, Diagnostic};
use crate::names::{Entity, KeysetId, Lookup, ModuleTable, TypeId};

pub(crate) use decls::{TypeInfo, lower_all};

/// A type, by index into [`Types`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TyId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    Bool,
    Int,
    Duration,
    Unit,
    HostKey,
    Modifier,
    ConsumerControl,
    KeyIntent,
    Output,
    HostLed,
    Firmware,
    PhysicalKey(KeysetId),
    InputSource(KeysetId),
    Half(KeysetId),
    Behavior,
    Enum(TypeId),
    Record(TypeId),
    Set(TyId),
    Option(TyId),
    Fn(Vec<TyId>, TyId),
    /// An inference variable.
    Var(u32),
    /// Already reported: nothing more is said about it.
    Error,
}

/// Every type the analysis has met, each stored once.
#[derive(Debug, Default)]
pub(crate) struct Types {
    tys: Vec<Ty>,
    ids: HashMap<Ty, TyId>,
}

impl Types {
    pub(crate) fn intern(&mut self, ty: Ty) -> TyId {
        if let Some(&id) = self.ids.get(&ty) {
            return id;
        }
        let id = TyId(self.tys.len() as u32);
        self.tys.push(ty.clone());
        self.ids.insert(ty, id);
        id
    }

    /// The id of `ty`, if the analysis has met it.
    pub(crate) fn find(&self, ty: &Ty) -> Option<TyId> {
        self.ids.get(ty).copied()
    }

    pub(crate) fn get(&self, id: TyId) -> &Ty {
        &self.tys[id.0 as usize]
    }

    pub(crate) fn error(&mut self) -> TyId {
        self.intern(Ty::Error)
    }
}

/// Lowers written types, reporting unknown names and misapplied types.
pub(crate) struct Lowerer<'a> {
    pub table: &'a ModuleTable,
    pub types: &'a mut Types,
    pub out: &'a mut Vec<Diagnostic>,
}

impl Lowerer<'_> {
    pub(crate) fn lower(&mut self, t: &ast::Type) -> TyId {
        match t {
            ast::Type::Unit(_) => self.types.intern(Ty::Unit),
            ast::Type::Error(_) => self.types.error(),
            ast::Type::Fn { params, ret, .. } => {
                let params = params.iter().map(|p| self.lower(p)).collect();
                let ret = self.lower(ret);
                self.types.intern(Ty::Fn(params, ret))
            }
            ast::Type::Path { path, args, span } => self.path(path, args, *span),
        }
    }

    fn report(&mut self, span: Span, kind: DiagKind) -> TyId {
        self.out.push(Diagnostic::new(span, kind));
        self.types.error()
    }

    fn path(&mut self, path: &[ast::Name], args: &[ast::Type], span: Span) -> TyId {
        let entity = match path {
            [n] => match self.table.lookup(&n.text) {
                Some(Lookup::Found(e)) => Some(e),
                _ => None,
            },
            [k, n] => match self.table.lookup(&k.text) {
                Some(Lookup::Found(Entity::Keyset(ks))) => match &n.text[..] {
                    "PhysicalKey" => return self.no_args(args, span, Ty::PhysicalKey(ks)),
                    "InputSource" => return self.no_args(args, span, Ty::InputSource(ks)),
                    "Half" => return self.no_args(args, span, Ty::Half(ks)),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let ty = match entity {
            Some(Entity::Type(t)) => {
                let ty = if self.table.types[t.0 as usize].is_record {
                    Ty::Record(t)
                } else {
                    Ty::Enum(t)
                };
                return self.no_args(args, span, ty);
            }
            Some(Entity::BuiltinType(b)) => b,
            Some(Entity::Error) => return self.types.error(),
            _ => return self.report(span, DiagKind::UnknownName),
        };
        let program = self.table.program_keyset;
        let simple = match ty {
            BuiltinType::Int => Ty::Int,
            BuiltinType::Bool => Ty::Bool,
            BuiltinType::Duration => Ty::Duration,
            BuiltinType::Behavior => Ty::Behavior,
            BuiltinType::Output => Ty::Output,
            BuiltinType::KeyIntent => Ty::KeyIntent,
            BuiltinType::HostKey => Ty::HostKey,
            BuiltinType::Modifier => Ty::Modifier,
            BuiltinType::ConsumerControl => Ty::ConsumerControl,
            BuiltinType::HostLed => Ty::HostLed,
            BuiltinType::Firmware => Ty::Firmware,
            BuiltinType::PhysicalKey | BuiltinType::InputSource | BuiltinType::Half => {
                // The program's keyset's types (Rule 7.4): none without one.
                let Some(ks) = program else {
                    return self.report(span, DiagKind::UnknownName);
                };
                match ty {
                    BuiltinType::PhysicalKey => Ty::PhysicalKey(ks),
                    BuiltinType::InputSource => Ty::InputSource(ks),
                    _ => Ty::Half(ks),
                }
            }
            BuiltinType::Set | BuiltinType::Option => {
                let [arg] = args else {
                    return self.report(span, DiagKind::TypeArguments);
                };
                let inner = self.lower(arg);
                if ty == BuiltinType::Option {
                    return self.types.intern(Ty::Option(inner));
                }
                if !matches!(self.types.get(inner), Ty::Error) && !self.is_enumerable(inner) {
                    self.out
                        .push(Diagnostic::new(type_span(arg), DiagKind::NotEnumerable));
                }
                return self.types.intern(Ty::Set(inner));
            }
        };
        self.no_args(args, span, simple)
    }

    fn no_args(&mut self, args: &[ast::Type], span: Span, ty: Ty) -> TyId {
        if !args.is_empty() {
            return self.report(span, DiagKind::TypeArguments);
        }
        self.types.intern(ty)
    }

    /// Rule 7.11: `Bool`, an enumeration whose variants carry no values,
    /// the built-in key types and the keyset types.
    pub(crate) fn is_enumerable(&self, ty: TyId) -> bool {
        is_enumerable(self.types, self.table, ty)
    }
}

pub(crate) fn is_enumerable(types: &Types, table: &ModuleTable, ty: TyId) -> bool {
    match types.get(ty) {
        Ty::Bool
        | Ty::HostKey
        | Ty::Modifier
        | Ty::ConsumerControl
        | Ty::PhysicalKey(_)
        | Ty::InputSource(_)
        | Ty::Half(_) => true,
        Ty::Enum(t) => !table.types[t.0 as usize].has_values,
        _ => false,
    }
}

pub(crate) fn type_span(t: &ast::Type) -> Span {
    match t {
        ast::Type::Path { span, .. } | ast::Type::Fn { span, .. } => *span,
        ast::Type::Unit(span) | ast::Type::Error(span) => *span,
    }
}

/// A built-in type without arguments, by name (Rule 7.1).
fn simple_builtin(name: &str) -> Option<Ty> {
    Some(match crate::builtins::builtin_type(name)? {
        BuiltinType::Int => Ty::Int,
        BuiltinType::Bool => Ty::Bool,
        BuiltinType::Duration => Ty::Duration,
        BuiltinType::Behavior => Ty::Behavior,
        BuiltinType::Output => Ty::Output,
        BuiltinType::KeyIntent => Ty::KeyIntent,
        BuiltinType::HostKey => Ty::HostKey,
        BuiltinType::Modifier => Ty::Modifier,
        BuiltinType::ConsumerControl => Ty::ConsumerControl,
        BuiltinType::HostLed => Ty::HostLed,
        _ => return None,
    })
}

/// Whether the entry module can type `t`, a written type of an imported
/// declaration: a built-in type, `Set` or `Option` of one, or a
/// function type of such types. A type declared in a library, and a
/// keyset's types, wait for types across modules (plan 3d).
pub(crate) fn typeable(t: &ast::Type) -> bool {
    match t {
        ast::Type::Unit(_) => true,
        ast::Type::Error(_) => false,
        ast::Type::Fn { params, ret, .. } => params.iter().all(typeable) && typeable(ret),
        ast::Type::Path { path, args, .. } => match path.as_slice() {
            [name] if name.text == "Set" || name.text == "Option" => {
                matches!(args.as_slice(), [arg] if typeable(arg))
            }
            [name] => args.is_empty() && simple_builtin(&name.text).is_some(),
            _ => false,
        },
    }
}

/// Whether the entry module can type the signature of the imported
/// declaration `d`: its parameters', result's or constant's written
/// types are all [`typeable`].
pub(crate) fn signature_is_typeable(d: &ast::Decl) -> bool {
    match &d.kind {
        ast::DeclKind::Fn { params, ret, .. } => {
            params.iter().all(|p| p.ty.as_ref().is_some_and(typeable))
                && ret.as_ref().is_none_or(typeable)
        }
        ast::DeclKind::Behavior { params, .. } => {
            params.iter().all(|p| p.ty.as_ref().is_some_and(typeable))
        }
        ast::DeclKind::Const { ty, .. } => ty.as_ref().is_some_and(typeable),
        _ => true,
    }
}

/// A written type of an imported declaration, which [`typeable`]
/// accepted; anything else is the error type.
pub(crate) fn lower_builtin(types: &mut Types, t: &ast::Type) -> TyId {
    match t {
        ast::Type::Unit(_) => types.intern(Ty::Unit),
        ast::Type::Fn { params, ret, .. } => {
            let params = params.iter().map(|p| lower_builtin(types, p)).collect();
            let ret = lower_builtin(types, ret);
            types.intern(Ty::Fn(params, ret))
        }
        ast::Type::Path { path, args, .. } => {
            let [name] = path.as_slice() else {
                return types.error();
            };
            if name.text == "Set" || name.text == "Option" {
                let [arg] = args.as_slice() else {
                    return types.error();
                };
                let inner = lower_builtin(types, arg);
                return types.intern(if name.text == "Set" {
                    Ty::Set(inner)
                } else {
                    Ty::Option(inner)
                });
            }
            match simple_builtin(&name.text) {
                Some(ty) => types.intern(ty),
                None => types.error(),
            }
        }
        ast::Type::Error(_) => types.error(),
    }
}
