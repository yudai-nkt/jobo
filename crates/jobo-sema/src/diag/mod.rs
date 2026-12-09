//! Semantic errors, as data (see `jobo-syntax`'s diagnostics).

mod render;

use jobo_diag::{Severity, Span};
use jobo_syntax::ast::BinOp;

use crate::features::Feature;

/// The coarse, stable category of a semantic error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Code {
    /// A feature of a later step (Rule 7.26).
    LeftOut,
    UnknownName,
    UnknownModule,
    DuplicateName,
    ShadowsBuiltin,
    AmbiguousVariant,
    Shadowing,
    AssignToImmutable,
    DuplicateEntry,
    RecursiveType,
    NotEnumerable,
    TypeArguments,
    TypeMismatch,
    UndeterminedType,
    AmbiguousField,
    UnknownField,
    NoEquality,
    BadOperands,
    NoHalves,
    PositionalAfterNamed,
    DuplicateArgument,
    MissingArgument,
    UnknownArgument,
    TooManyArguments,
    NotAValue,
    MissingField,
    NoType,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::LeftOut => "left_out",
            Code::UnknownName => "unknown_name",
            Code::UnknownModule => "unknown_module",
            Code::DuplicateName => "duplicate_name",
            Code::ShadowsBuiltin => "shadows_builtin",
            Code::AmbiguousVariant => "ambiguous_variant",
            Code::Shadowing => "shadowing",
            Code::AssignToImmutable => "assign_to_immutable",
            Code::DuplicateEntry => "duplicate_entry",
            Code::RecursiveType => "recursive_type",
            Code::NotEnumerable => "not_enumerable",
            Code::TypeArguments => "type_arguments",
            Code::TypeMismatch => "type_mismatch",
            Code::UndeterminedType => "undetermined_type",
            Code::AmbiguousField => "ambiguous_field",
            Code::UnknownField => "unknown_field",
            Code::NoEquality => "no_equality",
            Code::BadOperands => "bad_operands",
            Code::NoHalves => "no_halves",
            Code::PositionalAfterNamed => "positional_after_named",
            Code::DuplicateArgument => "duplicate_argument",
            Code::MissingArgument => "missing_argument",
            Code::UnknownArgument => "unknown_argument",
            Code::TooManyArguments => "too_many_arguments",
            Code::NotAValue => "not_a_value",
            Code::MissingField => "missing_field",
            Code::NoType => "no_type",
        }
    }
}

/// One semantic diagnostic: where, and what went wrong as data.
pub type Diagnostic = jobo_diag::Diagnostic<DiagKind>;

impl DiagKind {
    pub fn code(&self) -> Code {
        match self {
            DiagKind::LeftOut { .. } => Code::LeftOut,
            DiagKind::UnknownName => Code::UnknownName,
            DiagKind::UnknownModule => Code::UnknownModule,
            DiagKind::DuplicateName { .. } => Code::DuplicateName,
            DiagKind::ShadowsBuiltin => Code::ShadowsBuiltin,
            DiagKind::AmbiguousVariant => Code::AmbiguousVariant,
            DiagKind::Shadowing { .. } => Code::Shadowing,
            DiagKind::AssignToImmutable { .. } => Code::AssignToImmutable,
            DiagKind::DuplicateEntry { .. } => Code::DuplicateEntry,
            DiagKind::RecursiveType => Code::RecursiveType,
            DiagKind::NotEnumerable => Code::NotEnumerable,
            DiagKind::TypeArguments => Code::TypeArguments,
            DiagKind::TypeMismatch { .. } => Code::TypeMismatch,
            DiagKind::UndeterminedType => Code::UndeterminedType,
            DiagKind::AmbiguousField => Code::AmbiguousField,
            DiagKind::UnknownField => Code::UnknownField,
            DiagKind::NoEquality { .. } => Code::NoEquality,
            DiagKind::BadOperands { .. } => Code::BadOperands,
            DiagKind::NoHalves => Code::NoHalves,
            DiagKind::PositionalAfterNamed => Code::PositionalAfterNamed,
            DiagKind::DuplicateArgument => Code::DuplicateArgument,
            DiagKind::MissingArgument { .. } => Code::MissingArgument,
            DiagKind::UnknownArgument => Code::UnknownArgument,
            DiagKind::TooManyArguments => Code::TooManyArguments,
            DiagKind::NotAValue => Code::NotAValue,
            DiagKind::MissingField => Code::MissingField,
            DiagKind::NoType => Code::NoType,
        }
    }

    pub fn severity(&self) -> Severity {
        Severity::Error
    }
}

impl jobo_diag::Kind for DiagKind {
    fn code(&self) -> &'static str {
        DiagKind::code(self).as_str()
    }

    fn severity(&self) -> Severity {
        DiagKind::severity(self)
    }

    fn render(&self, src: &str, span: Span, out: &mut String) {
        render::render(self, src, span, out)
    }

    fn related(&self) -> Option<Span> {
        match self {
            DiagKind::DuplicateName { first }
            | DiagKind::Shadowing { first }
            | DiagKind::DuplicateEntry { first } => Some(*first),
            _ => None,
        }
    }
}

/// What went wrong. Variants carry facts, never text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagKind {
    /// The program uses a feature this implementation leaves out.
    LeftOut { feature: Feature },
    /// A name that refers to nothing in scope: the span.
    UnknownName,
    /// An import of a module that does not exist.
    UnknownModule,
    /// A name declared, or imported, a second time: the span; `first` is
    /// the earlier one.
    DuplicateName { first: Span },
    /// A declaration named like a built-in type or word of the language,
    /// which cannot be shadowed (Rule 10.14): the span.
    ShadowsBuiltin,
    /// A variant name that several types have, unqualified (Rule 7.17).
    AmbiguousVariant,
    /// A local declared with the name of another local in scope.
    Shadowing { first: Span },
    /// An assignment to something that is not a `var` (Rule 7.5).
    AssignToImmutable { what: Immutable },
    /// A second keymap entry for one input source (Rule 7.17).
    DuplicateEntry { first: Span },
    /// A type that contains itself (Rule 7.2): its name is the span.
    RecursiveType,
    /// `Set<T>` of a type that is not enumerable (Rule 7.11): `T` is the
    /// span.
    NotEnumerable,
    /// A type given the wrong number of type arguments: the span.
    TypeArguments,
    /// An expression or pattern of one type where another is required.
    TypeMismatch { expected: TypeDesc, found: TypeDesc },
    /// Nothing determines this parameter's or variable's type, or more
    /// than one type would do (Rule 7.6): its name is the span.
    UndeterminedType,
    /// A field that several record types have, on a value whose type
    /// nothing else determines (Rule 7.6): the field is the span.
    AmbiguousField,
    /// A field the value's type does not have: the field is the span.
    UnknownField,
    /// `==` or `!=` on a type without equality (Rule 7.12).
    NoEquality { ty: TypeDesc },
    /// An operator applied to operands it does not take.
    BadOperands {
        op: BinOp,
        left: TypeDesc,
        right: TypeDesc,
    },
    /// `half` on a keyset that declares no halves (Rule 7.4).
    NoHalves,
    /// A positional argument after a named one (Rule 11.12).
    PositionalAfterNamed,
    /// An argument for a parameter that already has one.
    DuplicateArgument,
    /// A parameter without an argument: `param` is its name.
    MissingArgument { param: Span },
    /// A named argument for no parameter of that name.
    UnknownArgument,
    /// More positional arguments than parameters.
    TooManyArguments,
    /// A name that is not a value used as one (a type, a module, a
    /// keyset, `host` alone, ...): the span.
    NotAValue,
    /// A record literal without a value for one of its fields.
    MissingField,
    /// `bootloader(…)` or `reset()` where a value is wanted: they have no
    /// type (Rule 7.7). The span is the name.
    NoType,
}

/// A type, as a message names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeDesc {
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
    Behavior,
    /// A keyset's type; `keyset` is the keyset's name.
    PhysicalKey {
        keyset: Span,
    },
    InputSource {
        keyset: Span,
    },
    Half {
        keyset: Span,
    },
    /// A user-defined type: `name` is its declaration's name.
    Named {
        name: Span,
    },
    Set(Box<TypeDesc>),
    Option(Box<TypeDesc>),
    Fn(Vec<TypeDesc>, Box<TypeDesc>),
    /// Not determined yet.
    Unknown,
}

/// What an assignment's place is, when it cannot be assigned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Immutable {
    /// A variable declared with `let`, a loop variable or a pattern's.
    Let,
    Parameter,
    /// A constant or another declaration.
    Declaration,
}
