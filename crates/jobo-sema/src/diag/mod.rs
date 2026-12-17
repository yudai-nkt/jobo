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
    NotState,
    NotSet,
    NotALayer,
    DuplicateLayer,
    ChainOutsideKeymap,
    CompileTimeState,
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
    UnknownEffect,
    EffectNotListed,
    EffectNotAllowedHere,
    AfterBootloader,
    AfterBecome,
    MissingFull,
    FullCycle,
    GrowingBehaviorValue,
    ImplementationLimit,
    BecomeCycle,
    ZeroTimeoutLoop,
    DeferWithoutTimeout,
    DeferredPress,
    Closure,
    FunctionReturnsBehavior,
    CompileTimeFunctionValue,
    DivisorNotConstant,
    DivisionByZero,
    NotCompileTime,
    ConstantSaturation,
    IntentConflict,
    TwoKeys,
    ConstantCycle,
    NotExhaustive,
    Unreachable,
    UnboundedLoop,
    CallCycle,
    BehaviorCall,
    ClaimAcrossIterations,
    TakeNotPress,
    LingeringWithoutPress,
    UnknownPin,
    UnknownSetting,
    MissingSetting,
    UnmappedPosition,
    NotA,
    ReservedPin,
    PinUsedTwice,
    OnBoardPart,
    NotGeneralPurpose,
    ConnectorNotImplemented,
    BadResolution,
    BadCapacity,
    LatencyBelowBound,
    DuplicateWiring,
    NotRowAndColumn,
    DirectionRequired,
    DirectionNotAllowed,
    MatrixGridShape,
    LayoutCell,
    MissingFromLayouts,
    UnnamedLayout,
    GridShape,
    KeymapCall,
    KeymapParams,
    BoardNotOpen,
    BoardNotChosen,
    BoardLacksConnector,
    DeviceCannot,
    NoBinding,
    SecondBinding,
    DuplicateSetting,
    KeymapSource,
    NoLayout,
    ShadowsPin,
    EmptyMatrix,
    TimeOrder,
    MixedTest,
    KeysetInEntryTest,
    NotAKeymap,
    SameTimeOrder,
    InputAlternation,
    ShadowingImport,
    SelfOutsideBehavior,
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
            Code::NotState => "not_state",
            Code::NotSet => "not_set",
            Code::NotALayer => "not_a_layer",
            Code::DuplicateLayer => "duplicate_layer",
            Code::ChainOutsideKeymap => "chain_outside_keymap",
            Code::CompileTimeState => "compile_time_state",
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
            Code::UnknownEffect => "unknown_effect",
            Code::EffectNotListed => "effect_not_listed",
            Code::EffectNotAllowedHere => "effect_not_allowed_here",
            Code::AfterBootloader => "after_bootloader",
            Code::AfterBecome => "after_become",
            Code::MissingFull => "missing_full",
            Code::FullCycle => "full_cycle",
            Code::GrowingBehaviorValue => "growing_behavior_value",
            Code::ImplementationLimit => "implementation_limit",
            Code::BecomeCycle => "become_cycle",
            Code::ZeroTimeoutLoop => "zero_timeout_loop",
            Code::DeferWithoutTimeout => "defer_without_timeout",
            Code::DeferredPress => "deferred_press",
            Code::Closure => "closure",
            Code::FunctionReturnsBehavior => "function_returns_behavior",
            Code::CompileTimeFunctionValue => "compile_time_function_value",
            Code::DivisorNotConstant => "divisor_not_constant",
            Code::DivisionByZero => "division_by_zero",
            Code::NotCompileTime => "not_compile_time",
            Code::ConstantSaturation => "constant_saturation",
            Code::IntentConflict => "intent_conflict",
            Code::TwoKeys => "two_keys",
            Code::ConstantCycle => "constant_cycle",
            Code::NotExhaustive => "not_exhaustive",
            Code::Unreachable => "unreachable",
            Code::UnboundedLoop => "unbounded_loop",
            Code::CallCycle => "call_cycle",
            Code::BehaviorCall => "behavior_call",
            Code::ClaimAcrossIterations => "claim_across_iterations",
            Code::TakeNotPress => "take_not_press",
            Code::LingeringWithoutPress => "lingering_without_press",
            Code::UnknownPin => "unknown_pin",
            Code::UnknownSetting => "unknown_setting",
            Code::MissingSetting => "missing_setting",
            Code::UnmappedPosition => "unmapped_position",
            Code::NotA => "not_a",
            Code::ReservedPin => "reserved_pin",
            Code::PinUsedTwice => "pin_used_twice",
            Code::OnBoardPart => "on_board_part",
            Code::NotGeneralPurpose => "not_general_purpose",
            Code::ConnectorNotImplemented => "connector_not_implemented",
            Code::BadResolution => "bad_resolution",
            Code::BadCapacity => "bad_capacity",
            Code::LatencyBelowBound => "latency_below_bound",
            Code::DuplicateWiring => "duplicate_wiring",
            Code::NotRowAndColumn => "not_row_and_column",
            Code::DirectionRequired => "direction_required",
            Code::DirectionNotAllowed => "direction_not_allowed",
            Code::MatrixGridShape => "matrix_grid_shape",
            Code::LayoutCell => "layout_cell",
            Code::MissingFromLayouts => "missing_from_layouts",
            Code::UnnamedLayout => "unnamed_layout",
            Code::GridShape => "grid_shape",
            Code::KeymapCall => "keymap_call",
            Code::KeymapParams => "keymap_params",
            Code::BoardNotOpen => "board_not_open",
            Code::BoardNotChosen => "board_not_chosen",
            Code::BoardLacksConnector => "board_lacks_connector",
            Code::DeviceCannot => "device_cannot",
            Code::NoBinding => "no_binding",
            Code::SecondBinding => "second_binding",
            Code::DuplicateSetting => "duplicate_setting",
            Code::KeymapSource => "keymap_source",
            Code::NoLayout => "no_layout",
            Code::ShadowsPin => "shadows_pin",
            Code::EmptyMatrix => "empty_matrix",
            Code::TimeOrder => "time_order",
            Code::MixedTest => "mixed_test",
            Code::KeysetInEntryTest => "keyset_in_entry_test",
            Code::NotAKeymap => "not_a_keymap",
            Code::SameTimeOrder => "same_time_order",
            Code::InputAlternation => "input_alternation",
            Code::ShadowingImport => "shadowing_import",
            Code::SelfOutsideBehavior => "self_outside_behavior",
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
            DiagKind::NotState { .. } => Code::NotState,
            DiagKind::NotSet { .. } => Code::NotSet,
            DiagKind::NotALayer { .. } => Code::NotALayer,
            DiagKind::DuplicateLayer { .. } => Code::DuplicateLayer,
            DiagKind::ChainOutsideKeymap => Code::ChainOutsideKeymap,
            DiagKind::CompileTimeState => Code::CompileTimeState,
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
            DiagKind::UnknownEffect => Code::UnknownEffect,
            DiagKind::EffectNotListed { .. } => Code::EffectNotListed,
            DiagKind::EffectNotAllowedHere { .. } | DiagKind::BecomeOutsideBehavior => {
                Code::EffectNotAllowedHere
            }
            DiagKind::AfterBootloader => Code::AfterBootloader,
            DiagKind::AfterBecome => Code::AfterBecome,
            DiagKind::MissingFull => Code::MissingFull,
            DiagKind::FullCycle => Code::FullCycle,
            DiagKind::GrowingBehaviorValue => Code::GrowingBehaviorValue,
            DiagKind::ImplementationLimit => Code::ImplementationLimit,
            DiagKind::BecomeCycle => Code::BecomeCycle,
            DiagKind::ZeroTimeoutLoop => Code::ZeroTimeoutLoop,
            DiagKind::DeferWithoutTimeout => Code::DeferWithoutTimeout,
            DiagKind::DeferredPress => Code::DeferredPress,
            DiagKind::Closure { .. } => Code::Closure,
            DiagKind::FunctionReturnsBehavior => Code::FunctionReturnsBehavior,
            DiagKind::CompileTimeFunctionValue => Code::CompileTimeFunctionValue,
            DiagKind::TapOfBehavior => Code::TypeMismatch,
            DiagKind::DivisorNotConstant => Code::DivisorNotConstant,
            DiagKind::DivisionByZero => Code::DivisionByZero,
            DiagKind::NotCompileTime { .. } => Code::NotCompileTime,
            DiagKind::ConstantSaturation => Code::ConstantSaturation,
            DiagKind::IntentConflict => Code::IntentConflict,
            DiagKind::TwoKeys => Code::TwoKeys,
            DiagKind::ConstantCycle => Code::ConstantCycle,
            DiagKind::NotExhaustive { .. } => Code::NotExhaustive,
            DiagKind::Unreachable => Code::Unreachable,
            DiagKind::UnboundedLoop => Code::UnboundedLoop,
            DiagKind::CallCycle => Code::CallCycle,
            DiagKind::BehaviorCall => Code::BehaviorCall,
            DiagKind::ClaimAcrossIterations => Code::ClaimAcrossIterations,
            DiagKind::TakeNotPress => Code::TakeNotPress,
            DiagKind::LingeringWithoutPress => Code::LingeringWithoutPress,
            DiagKind::UnknownPin => Code::UnknownPin,
            DiagKind::UnknownSetting => Code::UnknownSetting,
            DiagKind::MissingSetting { .. } => Code::MissingSetting,
            DiagKind::UnmappedPosition { .. } => Code::UnmappedPosition,
            DiagKind::NotA { .. } => Code::NotA,
            DiagKind::MissingNamedArgument { .. } => Code::MissingArgument,
            DiagKind::ReservedPin { .. } => Code::ReservedPin,
            DiagKind::PinUsedTwice { .. } => Code::PinUsedTwice,
            DiagKind::OnBoardPart { .. } => Code::OnBoardPart,
            DiagKind::NotGeneralPurpose { .. } => Code::NotGeneralPurpose,
            DiagKind::ConnectorNotImplemented => Code::ConnectorNotImplemented,
            DiagKind::BadResolution => Code::BadResolution,
            DiagKind::BadCapacity | DiagKind::BadDeferralCapacity => Code::BadCapacity,
            DiagKind::LatencyBelowBound { .. } => Code::LatencyBelowBound,
            DiagKind::DuplicateWiring { .. } => Code::DuplicateWiring,
            DiagKind::NotRowAndColumn => Code::NotRowAndColumn,
            DiagKind::DirectionRequired => Code::DirectionRequired,
            DiagKind::DirectionNotAllowed => Code::DirectionNotAllowed,
            DiagKind::MatrixGridShape { .. } => Code::MatrixGridShape,
            DiagKind::LayoutCell { .. } => Code::LayoutCell,
            DiagKind::MissingFromLayouts { .. } => Code::MissingFromLayouts,
            DiagKind::UnnamedLayout => Code::UnnamedLayout,
            DiagKind::GridShape { .. } => Code::GridShape,
            DiagKind::KeymapCall => Code::KeymapCall,
            DiagKind::KeymapParams => Code::KeymapParams,
            DiagKind::BoardNotOpen => Code::BoardNotOpen,
            DiagKind::BoardNotChosen => Code::BoardNotChosen,
            DiagKind::BoardLacksConnector { .. } => Code::BoardLacksConnector,
            DiagKind::DeviceCannot { .. } => Code::DeviceCannot,
            DiagKind::NoBinding { .. } => Code::NoBinding,
            DiagKind::SecondBinding { .. } => Code::SecondBinding,
            DiagKind::DuplicateSetting { .. } => Code::DuplicateSetting,
            DiagKind::KeymapSource => Code::KeymapSource,
            DiagKind::NoLayout => Code::NoLayout,
            DiagKind::ShadowsPin => Code::ShadowsPin,
            DiagKind::EmptyMatrix => Code::EmptyMatrix,
            DiagKind::TimeOrder => Code::TimeOrder,
            DiagKind::MixedTest => Code::MixedTest,
            DiagKind::KeysetInEntryTest => Code::KeysetInEntryTest,
            DiagKind::NotAKeymap => Code::NotAKeymap,
            DiagKind::SameTimeOrder => Code::SameTimeOrder,
            DiagKind::InputAlternation { .. } => Code::InputAlternation,
            DiagKind::ShadowingImport { .. } => Code::ShadowingImport,
            DiagKind::SelfOutsideBehavior => Code::SelfOutsideBehavior,
            DiagKind::DuplicatePart { .. } | DiagKind::SecondMain { .. } => Code::DuplicateName,
        }
    }

    pub fn severity(&self) -> Severity {
        match self {
            DiagKind::ConstantSaturation
            | DiagKind::Unreachable
            | DiagKind::DeferWithoutTimeout
            | DiagKind::OnBoardPart { .. } => Severity::Warning,
            _ => Severity::Error,
        }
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
            | DiagKind::DuplicateEntry { first, .. }
            | DiagKind::DuplicatePart { first, .. }
            | DiagKind::SecondMain { first }
            | DiagKind::PinUsedTwice { first }
            | DiagKind::DuplicateWiring { first }
            | DiagKind::SecondBinding { first }
            | DiagKind::DuplicateSetting { first }
            | DiagKind::DuplicateLayer { first } => Some(*first),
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
    /// A `scoped` place, or the argument of `base_value`, that is not a
    /// shared state variable (Rule 6.7).
    NotState { what: StateUse },
    /// A scoped add to, or a chain over, a state that is not of a set
    /// type (Rules 8.8, 8.10). `found`: the state's type.
    NotSet { site: SetSite, found: TypeDesc },
    /// A chain entry's layer that is not a variant of the layer set's
    /// element type (Rule 8.10). `set`: the layer set's type.
    NotALayer { set: TypeDesc },
    /// The same layer in a second entry of one chain (Rule 8.10).
    /// `first`: its first entry's name.
    DuplicateLayer { first: Span },
    /// A layer chain outside a keymap declaration (Rule 8.7).
    ChainOutsideKeymap,
    /// A shared state variable of a compile-time type (Rule 7.18).
    CompileTimeState,
    /// A second keymap entry for one input source (Rule 7.17).
    /// `key`: the key's name, when the span is a grid's cell.
    DuplicateEntry { first: Span, key: Option<String> },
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
    /// A name in an effect list that is not an effect kind, a behavior
    /// parameter or a parameter of function type (Rule 6.1): the span.
    UnknownEffect,
    /// Code that performs an effect its declaration's effect list does
    /// not contain (Rule 6.4).
    EffectNotListed { effect: Effect },
    /// An effect where it may not occur (Rule 6.5).
    EffectNotAllowedHere { effect: EffectKind, place: Place },
    /// `main`'s `deferral_capacity` is not a positive integer (Rule 5.13).
    BadDeferralCapacity,
    /// A deferring wait without a `full` outcome (Rule 5.13): the wait.
    MissingFull,
    /// The reaction to `full` can defer again: it reaches a deferring
    /// wait of the same behavior, or following `full` leads back to a
    /// behavior already passed (Rule 5.13). The `full` branch's body.
    FullCycle,
    /// A place that makes a behavior value which can end up inside a
    /// value made at the same place, so values grow without bound (Rule
    /// 7.10): the place.
    GrowingBehaviorValue,
    /// The behavior values of the program have more structures than
    /// this implementation lists (`structures::MAX_LISTED`), so it
    /// cannot check them (Rule 7.26): `main`.
    ImplementationLimit,
    /// Hand-overs by `become` or `become tap` that can lead back to the
    /// same behavior with arguments of the same structure within one
    /// reaction (Rule 5.17): each place on the cycle that makes the
    /// behavior value handed over to.
    BecomeCycle,
    /// A behavior whose loop, not bounded at compile time, can go round
    /// with a total timeout of zero, given the arguments it is made with
    /// (Rule 5.17): the place that makes it, or `main` for a place in a
    /// library or a value in a constant.
    ZeroTimeoutLoop,
    /// A warning: a deferring wait without an `after` outcome (Rules
    /// 7.20, 5.8): the wait.
    DeferWithoutTimeout,
    /// `press(deferred …)`, which no wait can list (Rule 5.3): the wait.
    DeferredPress,
    /// An anonymous function that refers to a parameter or local of the
    /// code around it, or to `self` (Rule 7.13): the first such name.
    Closure {
        /// The anonymous function.
        function: Span,
    },
    /// A parameter of a function type whose result holds a behavior
    /// (Rule 6.3): its type.
    FunctionReturnsBehavior,
    /// A function with compile-time parameters, marked or implicit, used
    /// as a value (Rule 7.13): the value.
    CompileTimeFunctionValue,
    /// `become` outside a behavior (Rule 6.5); `become` is not an effect,
    /// but shares the code of effects where none may occur.
    BecomeOutsideBehavior,
    /// A statement after `bootloader(…)` or `reset()` in its block (Rule
    /// 6.9): the statement is the span.
    AfterBootloader,
    /// A statement after `become` or `become tap` in its block (Rule
    /// 5.17): the statement is the span.
    AfterBecome,
    /// `tap` of an operand of type `Behavior` (Rule 5.11), reported as a
    /// type mismatch: the operand. A behavior is tapped by `become tap`
    /// (Rule 5.10).
    TapOfBehavior,
    /// A divisor that is not compile-time evaluable (Rule 7.8): the span.
    DivisorNotConstant,
    /// A divisor that is zero (Rule 7.8): the divisor, or the call that
    /// makes it zero.
    DivisionByZero,
    /// Something that must be compile-time evaluable and is not (Rules
    /// 3.6, 7.10): the span, and what requires it.
    NotCompileTime { site: CompileTimeSite },
    /// A warning: an operation saturates while a compile-time context is
    /// evaluated (Rule 7.10). The context is the span.
    ConstantSaturation,
    /// A key intent that would add and suppress one modifier, formed in
    /// a compile-time context (Rule 3.12).
    IntentConflict,
    /// A `+` of two key intents that both have a key, in a compile-time
    /// context (Rule 3.12).
    TwoKeys,
    /// A constant whose value depends on itself (Rule 7.10): its name is
    /// the span.
    ConstantCycle,
    /// A `match` on a value that some value matches no branch of (Rule
    /// 7.15); `missing` is one such value.
    NotExhaustive { missing: Witness },
    /// A warning: a branch whose pattern matches only what earlier
    /// branches without guards match (Rule 7.15): the pattern is the
    /// span.
    Unreachable,
    /// A loop that can go round without an `await` and is not bounded
    /// at compile time (Rules 7.16, 5.17): the loop, or the range bound
    /// that is not compile-time evaluable.
    UnboundedLoop,
    /// A function on a cycle of calls (Rule 7.16): its name is the span.
    CallCycle,
    /// A behavior called as a statement, not by `become` or `tap` (Rule
    /// 5.17): the call is the span.
    BehaviorCall,
    /// A claim begun in a loop not bounded at compile time that a path
    /// back to the loop's start does not end (Rule 5.17): the claim.
    ClaimAcrossIterations,
    /// `take` outside a wait branch whose outcome is a press (Rule 5.5).
    TakeNotPress,
    /// A wait of a behavior the keymap can start, at which its key may
    /// be released, without a `press(self)` outcome that takes the press
    /// or finishes (Rule 5.14): the wait is the span.
    LingeringWithoutPress,
    /// A pin reference that is not a pin of the MCU, a name the board
    /// prints or a connector position (Rules 4.2, 4.3): the span.
    UnknownPin,
    /// A part that this declaration cannot have (Rule 11.20): the span.
    UnknownSetting,
    /// A declaration without a setting it needs: the declaration's name
    /// is the span.
    MissingSetting { name: Setting },
    /// A board that implements a connector without mapping one of its
    /// general-purpose positions (Rule 4.2): the board's name is the span.
    UnmappedPosition { position: String },
    /// A name or value that is not the kind of thing its place needs.
    NotA { expected: Expected },
    /// A parameter of the hardware vocabulary without an argument.
    MissingNamedArgument { param: &'static str },
    /// A pin reserved by the MCU or the board (Rule 4.3): the use.
    ReservedPin { by: Reserver },
    /// A pin with a use already (Rule 4.3): the second use; `first` is
    /// the first.
    PinUsedTwice { first: Span },
    /// A key on a pin the board wires to an on-board part (Rule 4.3), a
    /// warning: the pin reference.
    OnBoardPart { part: String },
    /// A connector position for power or ground (Rule 4.2).
    NotGeneralPurpose { position: String },
    /// A position of a connector the board does not implement (Rule 4.2).
    ConnectorNotImplemented,
    /// An encoder resolution other than 1, 2 or 4 (Rule 4.9).
    BadResolution,
    /// A report capacity that is not a positive integer (Rule 4.22).
    BadCapacity,
    /// A declared delivery bound below the least the declarations allow
    /// (Rule 4.13), in µs.
    LatencyBelowBound { least: u64 },
    /// A second key at one wiring (Rule 4.4): its name; `first` is the
    /// first key's.
    DuplicateWiring { first: Span },
    /// A matrix key whose pins are not a row pin and a column pin of its
    /// matrix (Rule 4.6).
    NotRowAndColumn,
    /// A key of a duplex matrix without its direction (Rule 4.6).
    DirectionRequired,
    /// A direction on a key of a matrix that is not duplex (Rule 4.6).
    DirectionNotAllowed,
    /// A row of a matrix's grid shorthand beyond its row pins, or longer
    /// than its column pins: the row, counted from 1.
    MatrixGridShape { row: u32 },
    /// A cell of a layout that is not a physical key, or names one the
    /// layout already has (Rule 4.8): the row, counted from 1.
    LayoutCell { row: u32, problem: CellProblem },
    /// A key that no layout of the keyboard has (Rule 4.8): the key's
    /// declaration.
    MissingFromLayouts { key: String },
    /// A layout without a name next to another layout (Rule 4.8), or a
    /// grid without a layout name on a keyboard with several (Rule 8.3).
    UnnamedLayout,
    /// A grid whose shape differs from its layout's (Rule 8.3): the
    /// first row that differs, counted from 1.
    GridShape { row: u32, problem: GridProblem },
    /// A call of a keymap declaration from anything but a keymap
    /// declaration (Rule 10.12): the callee.
    KeymapCall,
    /// `main` naming a keymap declaration with further parameters (Rule
    /// 10.12).
    KeymapParams,
    /// `main` naming a board for hardware whose board is fixed (Rule
    /// 10.10).
    BoardNotOpen,
    /// Something the device back end cannot build (milestone 4 design,
    /// §2, §5.7). Only `jobo build` reports it (`Analysis::device`): it
    /// is no verdict of the language (Rule 7.27).
    DeviceCannot { what: DeviceLimit },
    /// `main` naming no board for hardware written against a connector
    /// (Rule 10.10): `main`'s value.
    BoardNotChosen,
    /// `main` naming a board that does not implement the connector the
    /// hardware is written against (Rule 10.10).
    BoardLacksConnector { connector: String },
    /// An indicator of the program's keyset without a binding (Rules
    /// 4.25, 10.13): the indicator's declaration.
    NoBinding { indicator: String },
    /// A second binding of one indicator (Rule 10.13): its target;
    /// `first` is the first binding's.
    SecondBinding { first: Span },
    /// A setting, section or field given a second time: its label;
    /// `first` is the first one's.
    DuplicateSetting { first: Span },
    /// `main` naming a keymap whose parameter is not the program's
    /// `InputSource` (Rule 10.11).
    KeymapSource,
    /// A grid on a keyboard that declares no layout (Rule 8.3).
    NoLayout,
    /// A printed name that is a pin name of the board's MCU (Rule 4.2).
    ShadowsPin,
    /// A matrix without row pins or without column pins (Rule 4.6).
    EmptyMatrix,
    /// A scenario line earlier than the line before it (Rule 6.12).
    TimeOrder,
    /// A key, encoder or indicator name, or a layout name, declared
    /// again in one declaration (Rules 4.4, 4.8).
    DuplicatePart { first: Span, part: PartName },
    /// A second `main` in one module (Rule 10.11): the declaration.
    SecondMain { first: Span },
    /// A test block with both assertions and a scenario (Rule 6.12): the
    /// block's name.
    MixedTest,
    /// A scenario of the entry module that states a keyset (Rule 10.15).
    KeysetInEntryTest,
    /// A scenario's keymap by name that is not a keymap declaration with
    /// no further parameters (Rule 10.15).
    NotAKeymap,
    /// A scenario line at the same time as the line before it, in an
    /// order Rule 4.14 does not give them: the input's source.
    SameTimeOrder,
    /// A press of an input source already pressed, or a release of one
    /// not pressed (Rules 3.4, 6.12): the input's source.
    InputAlternation { press: bool },
    /// A name imported by name (form 2 of Rule 10.3) whose declaration
    /// shadows a built-in constant (Rule 7.17): the name; `module` is the
    /// last name of the import's path.
    ShadowingImport { module: Span },
    /// `self` outside a behavior's body (ch. 11, Rule 7.19).
    SelfOutsideBehavior,
}

/// What a name declared twice in a hardware declaration names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartName {
    /// A key, an encoder or an indicator.
    Member,
    Layout,
}

/// How a grid's row differs from its layout's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridProblem {
    Rows {
        expected: u32,
        found: u32,
    },
    Cells {
        expected: u32,
        found: u32,
    },
    /// A cell, counted from 1, where the layout has a gap.
    CellAtGap {
        cell: u32,
    },
    /// A gap where the layout has a key.
    GapAtKey {
        cell: u32,
    },
}

/// What is wrong with a layout's cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellProblem {
    NotAKey,
    Repeated,
}

/// Who reserves a pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reserver {
    Mcu,
    Board,
}

/// A setting a declaration needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Mcu,
    Board,
    Debounce,
    Host,
}

/// What the device back end cannot build (milestone 4 design, §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLimit {
    /// A matrix: the engine scans direct pins only.
    Matrix,
    /// A board whose MCU and bootloader have no prebuilt engine.
    NoEngine,
}

/// What a place in a hardware, board or connector declaration, or in
/// `main`, needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    Mcu,
    /// A bootloader of `intrinsic.boot` (Rule 10.10).
    Bootloader,
    Board,
    Connector,
    Hardware,
    Keymap,
    Indicator,
    PositionKind,
    PinList,
    Duration,
    Level,
    Diodes,
    Direction,
    Debounce,
    Host,
    Int,
    Bool,
    Firmware,
    Matrix,
}

/// A value, or a set of values, as a pattern shows it: `Some(Sym)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    /// The constructor's name (a variant, key, constant, `Some`, ...);
    /// `None` for any value (`_`).
    pub name: Option<String>,
    pub args: Vec<Witness>,
    /// A record, shown as its type's name and `{ … }`.
    pub record: bool,
}

/// An effect kind (Rule 6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    Await,
    Claim,
    Reads,
    Writes,
    Host,
    System,
}

impl EffectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EffectKind::Await => "await",
            EffectKind::Claim => "claim",
            EffectKind::Reads => "reads",
            EffectKind::Writes => "writes",
            EffectKind::Host => "host",
            EffectKind::System => "system",
        }
    }
}

/// What an effect list may name (Rule 6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Kind(EffectKind),
    /// The effects of the argument for a parameter: its name.
    Param {
        name: Span,
    },
}

/// Code whose effects Rule 6.5 restricts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A function: never `await` or `system`.
    Function,
    /// The keymap: nothing, except reading what the language gives it.
    Keymap,
    /// A base or layer block: nothing, not even reading state (Rules
    /// 8.1, 6.5).
    Block,
    /// An indicator binding: nothing.
    Binding,
    /// A wait's guard: nothing but `reads` (Rule 5.3).
    Guard,
    /// A test block's assertion: nothing (Rule 6.5).
    Assertion,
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
    /// A keyset's type; `keyset` is the keyset's name, or `None` for
    /// the program's keyset outside the entry module (Rule 10.8).
    PhysicalKey {
        keyset: Option<Span>,
    },
    InputSource {
        keyset: Option<Span>,
    },
    Half {
        keyset: Option<Span>,
    },
    /// A user-defined type: `name` is its declaration's name.
    Named {
        name: Span,
    },
    /// A type declared in an imported module, by its name there, and
    /// the module's path (`std.m`), empty if unknown.
    Imported {
        module: String,
        name: String,
    },
    Set(Box<TypeDesc>),
    Option(Box<TypeDesc>),
    Fn(Vec<TypeDesc>, Box<TypeDesc>),
    /// Not determined yet.
    Unknown,
}

/// What requires a compile-time value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileTimeSite {
    /// The argument of a compile-time parameter (Rule 7.10).
    Argument,
    /// A constant's value (Rule 7.10).
    Constant,
    /// A shared state variable's initial value (Rule 3.6).
    InitialValue,
}

/// Where a shared state variable was required.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateUse {
    /// The place of `scoped x := v`.
    Scoped,
    /// The argument of `base_value(x)`.
    BaseValue,
    /// The head of a layer chain (Rule 8.10).
    Chain,
}

/// Where a state of a set type was required.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetSite {
    /// The place of `scoped x |= s` (Rule 8.8).
    ScopedAdd,
    /// The head of a layer chain (Rule 8.10).
    Chain,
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
