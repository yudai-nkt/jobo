//! Semantic errors, as data (see `jobo-syntax`'s diagnostics).

mod render;

use jobo_syntax::Span;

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
        }
    }
}

/// One semantic error: where, and what went wrong as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub kind: DiagKind,
}

impl Diagnostic {
    pub fn new(span: Span, kind: DiagKind) -> Self {
        Diagnostic { span, kind }
    }

    pub fn code(&self) -> Code {
        match self.kind {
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
        }
    }

    /// The message, in English; `src` is the checked text.
    pub fn render(&self, src: &str) -> String {
        render::render(self, src)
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
