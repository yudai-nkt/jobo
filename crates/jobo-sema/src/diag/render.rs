//! Semantic errors as English text, with `push_str` only.

use jobo_diag::Span;
use jobo_diag::text::{quoted, slice};

use super::{
    CellProblem, CompileTimeSite, DeviceLimit, DiagKind, Effect, EffectKind, Expected, GridProblem,
    Immutable, PartName, Place, Reserver, SetSite, Setting, StateUse, TypeDesc, Witness,
};
use crate::features::Feature;

pub(super) fn render(kind: &DiagKind, src: &str, span: Span, out: &mut String) {
    let own = slice(src, span);
    match kind {
        DiagKind::LeftOut { feature } => {
            out.push_str(feature_phrase(*feature));
            out.push_str(" is not implemented yet (Rule 7.26)");
        }
        DiagKind::UnknownName => {
            quoted(out, own);
            out.push_str(" is not declared or imported here");
        }
        DiagKind::UnknownModule => out.push_str("the standard library has no such module"),
        DiagKind::DuplicateName { .. } => {
            quoted(out, own);
            out.push_str(" is already declared or imported in this module (Rule 10.5)");
        }
        DiagKind::ShadowsBuiltin => {
            quoted(out, own);
            out.push_str(
                " is a built-in name of the language, which cannot be redeclared (Rule 10.14)",
            );
        }
        DiagKind::AmbiguousVariant => {
            quoted(out, own);
            out.push_str(" is a variant of several types; qualify it with its type (Rule 7.17)");
        }
        DiagKind::Shadowing { .. } => {
            quoted(out, own);
            out.push_str(" is already a parameter or local variable in scope (Rule 7.17)");
        }
        DiagKind::AssignToImmutable { what } => out.push_str(match what {
            Immutable::Let => "only a variable declared with `var` can be assigned (Rule 7.5)",
            Immutable::Parameter => "a parameter cannot be assigned (Rule 7.5)",
            Immutable::Declaration => {
                "only a local variable declared with `var`, or a shared state variable, can be \
                 assigned (Rules 7.5, 3.6)"
            }
        }),
        DiagKind::NotState { what } => out.push_str(match what {
            StateUse::Scoped => "`scoped` writes only a shared state variable (Rule 6.7)",
            StateUse::BaseValue => "`base_value` reads only a shared state variable (Rule 6.7)",
            StateUse::Chain => "a layer chain reads only a shared state variable (Rule 8.10)",
        }),
        DiagKind::NotSet { site, found } => {
            out.push_str(match site {
                SetSite::ScopedAdd => "a scoped add needs a shared state variable of a set type",
                SetSite::Chain => {
                    "a layer chain needs a shared state variable of type `Set<T>`, with `T` an \
                     enumeration whose variants carry no values"
                }
            });
            out.push_str(", and this one is of type ");
            desc(out, src, found);
            out.push_str(match site {
                SetSite::ScopedAdd => " (Rule 8.8)",
                SetSite::Chain => " (Rule 8.10)",
            });
        }
        DiagKind::NotALayer { set } => {
            quoted(out, own);
            out.push_str(" is not a layer of this chain: the layer set is of type ");
            desc(out, src, set);
            out.push_str(", and a layer is a variant of its element type (Rules 8.10, 7.6)");
        }
        DiagKind::DuplicateLayer { .. } => {
            quoted(out, own);
            out.push_str(
                " already has an entry in this chain; write its two maps as one (Rule 8.10)",
            );
        }
        DiagKind::ChainOutsideKeymap => out.push_str(
            "a layer chain stands only in a keymap declaration, which reads state as its \
             arguments (Rule 8.7)",
        ),
        DiagKind::CompileTimeState => {
            out.push_str("shared state cannot hold a behavior or a function (Rule 7.18)")
        }
        DiagKind::DuplicateEntry { key, .. } => {
            quoted(out, key.as_deref().unwrap_or(own));
            out.push_str(" already has an entry in this keymap (Rule 7.17)");
        }
        DiagKind::RecursiveType => {
            quoted(out, own);
            out.push_str(" contains itself; a value of it would have no bounded size (Rule 7.2)");
        }
        DiagKind::NotEnumerable => {
            quoted(out, own);
            out.push_str(
                " is not an enumerable type, so it cannot be the element type of a set (Rule 7.11)",
            );
        }
        DiagKind::TypeArguments => {
            out.push_str("only `Set` and `Option` take a type argument, exactly one (Rule 7.1)")
        }
        DiagKind::TypeMismatch { expected, found } => {
            out.push_str("expected ");
            desc(out, src, expected);
            out.push_str(", found ");
            desc(out, src, found);
        }
        DiagKind::UndeterminedType => {
            out.push_str("nothing determines the type of ");
            quoted(out, own);
            out.push_str("; write it (Rule 7.6)");
        }
        DiagKind::AmbiguousField => {
            out.push_str("several record types have the field ");
            quoted(out, own);
            out.push_str("; write the type of the value (Rule 7.6)");
        }
        DiagKind::UnknownField => {
            out.push_str("this value has no field ");
            quoted(out, own);
        }
        DiagKind::NoEquality { ty } => {
            desc(out, src, ty);
            out.push_str(" values cannot be compared (Rule 7.12)");
        }
        DiagKind::BadOperands { op, left, right } => {
            quoted(out, op.as_str());
            out.push_str(" does not take ");
            desc(out, src, left);
            out.push_str(" and ");
            desc(out, src, right);
        }
        DiagKind::NoHalves => out.push_str("`half` needs a keyset that declares halves (Rule 7.4)"),
        DiagKind::PositionalAfterNamed => {
            out.push_str("a positional argument cannot follow a named one (Rule 11.12)")
        }
        DiagKind::DuplicateArgument => out.push_str("this parameter already has an argument"),
        DiagKind::MissingArgument { param } => {
            out.push_str("no argument for the parameter ");
            quoted(out, slice(src, *param));
        }
        DiagKind::UnknownArgument => {
            out.push_str("there is no parameter ");
            quoted(out, own);
        }
        DiagKind::TooManyArguments => out.push_str("more arguments than parameters"),
        DiagKind::MissingField => out.push_str("a field of this record has no value"),
        DiagKind::NoType => {
            quoted(out, own);
            out.push_str(" has no type: it stands for a behavior where a `Behavior` is expected, or as a statement (Rule 7.7)");
        }
        DiagKind::NotAValue => {
            quoted(out, own);
            out.push_str(" is not a value");
        }
        DiagKind::UnknownEffect => {
            quoted(out, own);
            out.push_str(" is not an effect kind (`await`, `claim`, `reads`, `writes`, `host`, `system`), a behavior parameter or a parameter of function type (Rule 6.1)");
        }
        DiagKind::EffectNotListed { effect } => {
            out.push_str("this performs ");
            match effect {
                Effect::Kind(k) => quoted(out, k.as_str()),
                Effect::Param { name } => {
                    out.push_str("the effects of ");
                    quoted(out, slice(src, *name));
                }
            }
            out.push_str(", which the effect list does not contain (Rule 6.4)");
        }
        DiagKind::BecomeOutsideBehavior => {
            out.push_str("only a behavior can `become` another behavior (Rule 6.5)")
        }
        DiagKind::EffectNotAllowedHere { effect, place } => {
            out.push_str(match place {
                Place::Function => "a function cannot perform ",
                Place::Keymap => "the keymap performs no effects, and this performs ",
                Place::Block => "a base or layer block performs no effects, and this performs ",
                Place::Binding => "an indicator binding performs no effects, and this performs ",
                Place::Guard => "a wait's guard may only read shared state, and this performs ",
                Place::Assertion => "an assertion performs no effects, and this performs ",
            });
            quoted(out, effect.as_str());
            out.push_str(match place {
                Place::Function => {
                    ": only a behavior waits, enters the bootloader or resets (Rule 6.5)"
                }
                Place::Keymap | Place::Binding | Place::Assertion => {
                    "; it may call only pure functions (Rule 6.5)"
                }
                Place::Block if matches!(effect, EffectKind::Reads | EffectKind::Host) => {
                    "; state reaches a block only if the keymap passes it (Rules 8.1, 6.5)"
                }
                Place::Block => "; it may call only pure functions (Rule 6.5)",
                Place::Guard => {
                    "; it is evaluated each time an event is offered, and must not act (Rule 5.3)"
                }
            });
        }
        DiagKind::AfterBootloader => {
            out.push_str("nothing may follow `bootloader(…)` or `reset()` in its block (Rule 6.9)")
        }
        DiagKind::TapOfBehavior => out.push_str(
            "expected an output item or key intent, found `Behavior`: `tap` outputs an item and \
             goes on; to tap a behavior, which ends this code, write `become tap` (Rules 5.11, \
             5.10)",
        ),
        DiagKind::AfterBecome => out.push_str(
            "nothing may follow `become` or `become tap` in its block: it ends the behavior's code (Rule 5.17)",
        ),
        DiagKind::DivisorNotConstant => {
            quoted(out, own);
            out.push_str(" is not compile-time evaluable, and a divisor must be (Rule 7.8)");
        }
        DiagKind::DivisionByZero => out.push_str("this divides by zero (Rule 7.8)"),
        DiagKind::NotCompileTime { site } => {
            quoted(out, own);
            out.push_str(match site {
                CompileTimeSite::Argument => {
                    " is not compile-time evaluable, and it is the argument of a compile-time parameter (Rule 7.10)"
                }
                CompileTimeSite::Constant => {
                    " is not compile-time evaluable, and a constant's value must be (Rule 7.10)"
                }
                CompileTimeSite::InitialValue => {
                    " is not compile-time evaluable, and a state's initial value must be (Rules 3.6, 7.10)"
                }
            });
        }
        DiagKind::ConstantSaturation => out.push_str(
            "an operation saturates while this is evaluated at compile time (Rules 7.8–7.10)",
        ),
        DiagKind::IntentConflict => {
            out.push_str("this key intent would both add and suppress a modifier (Rule 3.12)")
        }
        DiagKind::TwoKeys => out.push_str(
            "both key intents of this `+` have a key, and a key intent has at most one (Rule 3.12)",
        ),
        DiagKind::ConstantCycle => {
            quoted(out, own);
            out.push_str(" depends on itself (Rule 7.10)");
        }
        DiagKind::NotExhaustive { missing } => {
            out.push_str("this `match` has no branch for ");
            out.push('`');
            witness(out, missing);
            out.push('`');
            out.push_str("; add a branch for it, or `_` (Rule 7.15)");
        }
        DiagKind::Unreachable => out.push_str(
            "this branch is unreachable: earlier branches match everything it matches (Rule 7.15)",
        ),
        DiagKind::UnboundedLoop => out.push_str(
            "this loop can go round without an `await`, and it is not bounded at compile time: loop over a set, or over a range with compile-time bounds (Rules 7.16, 5.17)",
        ),
        DiagKind::CallCycle => {
            quoted(out, own);
            out.push_str(" calls itself, directly or through other functions (Rule 7.16)");
        }
        DiagKind::BehaviorCall => out.push_str(
            "a behavior continues as another only by `become` or `tap`, not by calling it (Rule 5.17)",
        ),
        DiagKind::ClaimAcrossIterations => out.push_str(
            "this claim is not ended on a path back to the start of the loop, so claims could pile up (Rule 5.17)",
        ),
        DiagKind::TakeNotPress => out.push_str(
            "only a press can be taken: `take` stands in a wait branch whose outcomes are presses (Rule 5.5)",
        ),
        DiagKind::LingeringWithoutPress => out.push_str(
            "the behavior's key may be released here, so this wait must have a `press(self)` outcome whose branch takes the press or finishes (Rule 5.14)",
        ),
        DiagKind::UnknownPin => {
            quoted(out, own);
            out.push_str(
                " is not a pin of the MCU, a name the board prints, or a connector position (Rule 4.2)",
            );
        }
        DiagKind::UnknownSetting => {
            out.push_str("this declaration cannot have this part (Rule 11.20)");
        }
        DiagKind::MissingSetting { name } => {
            out.push_str(match name {
                Setting::Mcu => "a board names its MCU, as `mcu: mcu.Virtual;` (Rule 10.10)",
                Setting::Board => "a hardware declaration names its board, as `board: VirtualBoard;` (Rule 4.2)",
                Setting::Debounce => {
                    "a hardware declaration gives its debounce settings, as `debounce: debounce(press: eager(5ms), release: eager(5ms));` (Rule 4.11)"
                }
                Setting::Host => "a hardware declaration names its host connection, as `host: usb();` (Rule 4.21)",
            });
        }
        DiagKind::UnmappedPosition { position } => {
            out.push_str("the board does not map the position ");
            quoted(out, position);
            out.push_str(" of a connector it implements (Rule 4.2)");
        }
        DiagKind::NotA { expected } => {
            quoted(out, own);
            out.push_str(" is not ");
            out.push_str(expected_phrase(*expected));
        }
        DiagKind::MissingNamedArgument { param } => {
            out.push_str("no argument for the parameter ");
            quoted(out, param);
        }
        DiagKind::ReservedPin { by } => {
            quoted(out, own);
            out.push_str(match by {
                Reserver::Mcu => " is reserved by the MCU, for example for USB (Rule 4.3)",
                Reserver::Board => " is reserved by the board (Rule 4.3)",
            });
        }
        DiagKind::PinUsedTwice { .. } => {
            quoted(out, own);
            out.push_str(" resolves to a pin that already has a use; a pin has at most one (Rule 4.3)");
        }
        DiagKind::OnBoardPart { part } => {
            quoted(out, own);
            out.push_str(" is wired on the board to its part ");
            quoted(out, part);
            out.push_str(", so the key may misbehave (Rule 4.3)");
        }
        DiagKind::NotGeneralPurpose { position } => {
            out.push_str("the position ");
            quoted(out, position);
            out.push_str(" is for power or ground, not a general-purpose pin (Rule 4.2)");
        }
        DiagKind::ConnectorNotImplemented => {
            quoted(out, own);
            out.push_str(" is a position of a connector the board does not implement (Rule 4.2)");
        }
        DiagKind::Closure { .. } => {
            out.push_str("an anonymous function cannot refer to ");
            quoted(out, own);
            out.push_str(", which belongs to the code around it: it would be a closure (Rule 7.13)");
        }
        DiagKind::CompileTimeFunctionValue => out.push_str(
            "a function with compile-time parameters cannot be used as a value: its parameters must be known where it is called (Rule 7.13)",
        ),
        DiagKind::FunctionReturnsBehavior => out.push_str(
            "a parameter of a function type whose result holds a behavior is not allowed: the effects of the behaviors it returns could not be named (Rule 6.3)",
        ),
        DiagKind::MissingFull => out.push_str(
            "a deferring wait needs a `full` outcome without a guard, for when the deferral capacity is reached (Rule 5.13)",
        ),
        DiagKind::FullCycle => out.push_str(
            "the reaction to `full` can defer again: it must not reach a deferring wait of this behavior, and following `full` from behavior to behavior must not lead back to one already passed (Rule 5.13)",
        ),
        DiagKind::GrowingBehaviorValue => out.push_str(
            "this behavior value can end up inside a value made here, so it can grow without bound (Rule 7.10)",
        ),
        DiagKind::ImplementationLimit => out.push_str(
            "this program's behavior values can take more than 65536 shapes, more than this implementation can check (Rule 7.26)",
        ),
        DiagKind::BecomeCycle => out.push_str(
            "handing over to this behavior can lead back to it without a wait, within one reaction (Rule 5.17)",
        ),
        DiagKind::ZeroTimeoutLoop => out.push_str(
            "this behavior's loop can go round with no time passing: a path back through it waits only for timeouts that can all be zero (Rule 5.17)",
        ),
        DiagKind::DeferWithoutTimeout => out.push_str(
            "this deferring wait has no `after` outcome: while its key is held, the keys pressed behind it wait (Rules 7.20, 5.8)",
        ),
        DiagKind::DeferredPress => out.push_str(
            "a wait can list `release(deferred …)`, a release whose press it deferred, but not `press(deferred …)` (Rule 5.3)",
        ),
        DiagKind::BadDeferralCapacity => {
            out.push_str("a deferral capacity is a positive integer (Rule 5.13)");
        }
        DiagKind::BadCapacity => {
            out.push_str("a report capacity is a positive integer (Rule 4.22)");
        }
        DiagKind::BadResolution => {
            out.push_str("an encoder's resolution is 1, 2 or 4 (Rule 4.9)");
        }
        DiagKind::LatencyBelowBound { least } => {
            out.push_str("the declarations need a delivery bound of at least ");
            push_duration(out, *least);
            out.push_str(" (Rule 4.13)");
        }
        DiagKind::DuplicateWiring { .. } => {
            quoted(out, own);
            out.push_str(" has the wiring of another key; no two keys have the same wiring (Rule 4.4)");
        }
        DiagKind::NotRowAndColumn => {
            out.push_str("a matrix key is wired to one row pin and one column pin of its matrix (Rule 4.6)");
        }
        DiagKind::DirectionRequired => {
            out.push_str("a key of a duplex matrix states its direction, as `Mx(R0, C1, RowToCol)` (Rule 4.6)");
        }
        DiagKind::DirectionNotAllowed => {
            out.push_str("only a key of a duplex matrix (`diodes: PerKey`) states a direction (Rule 4.6)");
        }
        DiagKind::MatrixGridShape { row } => {
            out.push_str("row ");
            jobo_diag::text::push_decimal(out, u64::from(*row));
            out.push_str(" of the grid has no row pin, or more cells than the matrix has column pins (Rule 4.6)");
        }
        DiagKind::LayoutCell { row, problem } => {
            quoted(out, own);
            out.push_str(match problem {
                CellProblem::NotAKey => " is not a physical key, in row ",
                CellProblem::Repeated => " appears a second time in this layout, in row ",
            });
            jobo_diag::text::push_decimal(out, u64::from(*row));
            out.push_str(" (Rule 4.8)");
        }
        DiagKind::MissingFromLayouts { key } => {
            out.push_str("the key ");
            quoted(out, key);
            out.push_str(" appears in none of the keyboard's layouts (Rule 4.8)");
        }
        DiagKind::GridShape { row, problem } => {
            let n = |out: &mut String, v: u32| jobo_diag::text::push_decimal(out, u64::from(v));
            match problem {
                GridProblem::Rows { expected, found } => {
                    out.push_str("the grid has ");
                    n(out, *found);
                    out.push_str(" rows where its layout has ");
                    n(out, *expected);
                    out.push_str(", from row ");
                    n(out, *row);
                }
                GridProblem::Cells { expected, found } => {
                    out.push_str("row ");
                    n(out, *row);
                    out.push_str(" has ");
                    n(out, *found);
                    out.push_str(" cells where its layout has ");
                    n(out, *expected);
                }
                GridProblem::CellAtGap { cell } => {
                    out.push_str("cell ");
                    n(out, *cell);
                    out.push_str(" of row ");
                    n(out, *row);
                    out.push_str(" stands where its layout has a gap");
                }
                GridProblem::GapAtKey { cell } => {
                    out.push_str("cell ");
                    n(out, *cell);
                    out.push_str(" of row ");
                    n(out, *row);
                    out.push_str(" is a gap where its layout has a key");
                }
            }
            out.push_str(" (Rule 8.3)");
        }
        DiagKind::KeymapCall => {
            quoted(out, own);
            out.push_str(" is a keymap declaration, which only a keymap declaration can call (Rule 10.12)");
        }
        DiagKind::KeymapParams => {
            quoted(out, own);
            out.push_str(" has parameters after its input source, so it cannot be the program's keymap (Rule 10.12)");
        }
        DiagKind::DeviceCannot { what } => match what {
            DeviceLimit::Matrix => {
                quoted(out, own);
                out.push_str(" is a matrix: the engine scans only direct-pin keys so far, so `jobo build` cannot build this program (milestone 4 design, §2)");
            }
            DeviceLimit::NoEngine => {
                quoted(out, own);
                out.push_str(" has no prebuilt engine for its MCU and bootloader; `jobo build` has one for `mcu.nRF52840` with `boot.adafruit_nrf52`");
            }
        },
        DiagKind::BoardNotOpen => {
            out.push_str("the hardware names its board, so `main` cannot choose one (Rule 10.10)");
        }
        DiagKind::BoardNotChosen => {
            out.push_str("the hardware is written against a connector, so `main` names its board, as `board: VirtualBoard` (Rule 10.10)");
        }
        DiagKind::BoardLacksConnector { connector } => {
            quoted(out, own);
            out.push_str(" does not implement ");
            quoted(out, connector);
            out.push_str(", which the hardware is written against (Rule 10.10)");
        }
        DiagKind::NoBinding { indicator } => {
            out.push_str("the indicator ");
            quoted(out, indicator);
            out.push_str(" has no binding; each indicator has exactly one (Rule 4.25)");
        }
        DiagKind::SecondBinding { .. } => {
            quoted(out, own);
            out.push_str(" already has a binding; each indicator has exactly one (Rule 10.13)");
        }
        DiagKind::DuplicateSetting { .. } => {
            quoted(out, own);
            out.push_str(" is given a second time");
        }
        DiagKind::KeymapSource => {
            quoted(out, own);
            out.push_str(" does not take the program's `InputSource`, so it cannot be the program's keymap (Rule 10.11)");
        }
        DiagKind::NoLayout => {
            out.push_str("the keyboard declares no layout for this grid to follow (Rule 8.3)");
        }
        DiagKind::ShadowsPin => {
            quoted(out, own);
            out.push_str(" is a pin name of the board's MCU, so it cannot be a printed name (Rule 4.2)");
        }
        DiagKind::MixedTest => {
            out.push_str("a test block holds assertions or a scenario, not both (Rule 6.12)");
        }
        DiagKind::KeysetInEntryTest => {
            out.push_str("a scenario in the entry module runs the module's program, so it states no keyset (Rule 10.15)");
        }
        DiagKind::NotAKeymap => {
            quoted(out, own);
            out.push_str(" is not a keymap declaration with no further parameters, so it cannot be a scenario's keymap (Rule 10.15)");
        }
        DiagKind::SameTimeOrder => {
            out.push_str("at one timestamp, host events come first, then releases, encoder steps and presses, each in declaration order (Rules 4.14, 6.12)");
        }
        DiagKind::InputAlternation { press } => {
            quoted(out, own);
            out.push_str(if *press {
                " is pressed again without a release; presses and releases of one input source alternate (Rules 3.4, 6.12)"
            } else {
                " is released while not pressed; presses and releases of one input source alternate, starting with a press (Rules 3.4, 6.12)"
            });
        }
        DiagKind::SelfOutsideBehavior => {
            out.push_str("`self` is the input source of a behavior's activation, so it can be written only in a behavior (Rule 7.19)");
        }
        DiagKind::ShadowingImport { module } => {
            quoted(out, own);
            out.push_str(" shadows a built-in constant in its own module, so it is used qualified (`");
            out.push_str(slice(src, *module));
            out.push('.');
            out.push_str(own);
            out.push_str("`) and cannot be imported by name (Rule 7.17)");
        }
        DiagKind::TimeOrder => {
            out.push_str("this line is earlier than the line before it; lines are in timestamp order (Rule 6.12)");
        }
        DiagKind::EmptyMatrix => {
            out.push_str("a matrix has at least one row pin and one column pin (Rule 4.6)");
        }
        DiagKind::DuplicatePart { part, .. } => {
            quoted(out, own);
            out.push_str(match part {
                PartName::Member => " is already the name of a key, encoder or indicator of this keyboard (Rule 4.4)",
                PartName::Layout => " is already the name of a layout of this keyboard (Rule 4.8)",
            });
        }
        DiagKind::SecondMain { .. } => {
            out.push_str("a module declares `main` at most once (Rule 10.11)");
        }
        DiagKind::UnnamedLayout => {
            out.push_str("a layout needs a name when the keyboard has more than one (Rule 4.8)");
        }
    }
}

fn witness(out: &mut String, w: &Witness) {
    let Some(name) = &w.name else {
        out.push('_');
        return;
    };
    out.push_str(name);
    if w.record {
        out.push_str(" { … }");
    } else if !w.args.is_empty() {
        out.push('(');
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            witness(out, a);
        }
        out.push(')');
    }
}

/// A type in backquotes.
fn desc(out: &mut String, src: &str, t: &TypeDesc) {
    out.push('`');
    desc_inner(out, src, t);
    out.push('`');
}

fn desc_inner(out: &mut String, src: &str, t: &TypeDesc) {
    let simple = match t {
        TypeDesc::Bool => "Bool",
        TypeDesc::Int => "Int",
        TypeDesc::Duration => "Duration",
        TypeDesc::Unit => "()",
        TypeDesc::HostKey => "HostKey",
        TypeDesc::Modifier => "Modifier",
        TypeDesc::ConsumerControl => "ConsumerControl",
        TypeDesc::KeyIntent => "KeyIntent",
        TypeDesc::Output => "Output",
        TypeDesc::HostLed => "HostLed",
        TypeDesc::Firmware => "Firmware",
        TypeDesc::Behavior => "Behavior",
        TypeDesc::Unknown => "_",
        TypeDesc::PhysicalKey { keyset }
        | TypeDesc::InputSource { keyset }
        | TypeDesc::Half { keyset } => {
            if let Some(k) = keyset {
                out.push_str(slice(src, *k));
                out.push('.');
            }
            match t {
                TypeDesc::PhysicalKey { .. } => "PhysicalKey",
                TypeDesc::InputSource { .. } => "InputSource",
                _ => "Half",
            }
        }
        TypeDesc::Named { name } => slice(src, *name),
        TypeDesc::Imported { module, name } => {
            // Qualified by its module, so that it is never confused with
            // the entry module's type of the same name.
            if !module.is_empty() {
                out.push_str(module);
                out.push('.');
            }
            name
        }
        TypeDesc::Set(inner) | TypeDesc::Option(inner) => {
            out.push_str(if matches!(t, TypeDesc::Set(_)) {
                "Set<"
            } else {
                "Option<"
            });
            desc_inner(out, src, inner);
            ">"
        }
        TypeDesc::Fn(params, ret) => {
            out.push('(');
            for (i, p) in params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                desc_inner(out, src, p);
            }
            out.push_str(") -> ");
            desc_inner(out, src, ret);
            ""
        }
    };
    out.push_str(simple);
}

fn feature_phrase(f: Feature) -> &'static str {
    match f {
        Feature::State => "shared state (`state`, Rule 3.6)",
        Feature::Resident => "a resident behavior (Rule 3.10)",
        Feature::Mapping => "an output mapping (Rule 5.16)",
        Feature::TestBlock => "a test block (Rule 6.12)",
        Feature::ModuleScenario => "a scenario outside an entry module (Rule 10.15)",
        Feature::Export => "`export` (Rule 10.4)",
        Feature::UserImport => "importing a module outside the standard library (Rule 10.3)",
        Feature::Imported => "what this import brings in",
        Feature::NotRun => "running this construct",
        Feature::ClaimLoopBound => {
            "a claim loop whose bound this implementation cannot count (Rule 7.27)"
        }
        Feature::Annotation => "an annotation (Rule 7.25)",
        Feature::Keyset => "a keyset declaration (Rules 10.6, 10.7)",
        Feature::ClaimChange => "a claim-change outcome, `began` or `ended` (Rule 5.15)",
        Feature::SplitHalves => "a split keyboard (Rule 4.10)",
        Feature::RoundRobin => "a round-robin matrix (Rule 4.7)",
    }
}

fn expected_phrase(e: Expected) -> &'static str {
    match e {
        Expected::Mcu => "an MCU of `intrinsic.mcu` (Rule 10.10)",
        Expected::Bootloader => "a bootloader of `intrinsic.boot` (Rule 10.10)",
        Expected::Board => "a board (Rule 4.2)",
        Expected::Connector => "a connector (Rule 4.2)",
        Expected::Hardware => "a hardware declaration (Rule 10.11)",
        Expected::Keymap => "a keymap declaration (Rule 10.11)",
        Expected::Indicator => "an indicator of the program's keyset (Rule 4.25)",
        Expected::PositionKind => "`Io`, `Power` or `Ground` (Rule 4.2)",
        Expected::PinList => "a list of pins, as `[P10, P11]` (Rule 11.20)",
        Expected::Duration => "a duration (Rule 4.11)",
        Expected::Level => "`Low` or `High` (Rules 4.5, 4.25)",
        Expected::Diodes => "`RowToCol`, `ColToRow` or `PerKey` (Rule 4.6)",
        Expected::Direction => "`RowToCol` or `ColToRow` (Rule 4.6)",
        Expected::Debounce => {
            "debounce settings, as `debounce(press: eager(5ms), release: eager(5ms))` (Rule 4.11)"
        }
        Expected::Host => "a host connection, as `usb()` (Rule 4.21)",
        Expected::Int => "an integer known at compile time (Rule 7.10)",
        Expected::Bool => "`true` or `false` (Rule 4.9)",
        Expected::Matrix => {
            "a matrix, as `matrix(rows: [R0], cols: [C0], diodes: ColToRow)` (Rule 4.6)"
        }
        Expected::Firmware => {
            "a description of the firmware, as `Firmware { hardware: Pad, keymap: keys }` (Rule 10.11)"
        }
    }
}

/// A duration in µs, as a literal would write it (`6ms`, `1500us`).
fn push_duration(out: &mut String, us: u64) {
    if us.is_multiple_of(1_000) {
        jobo_diag::text::push_decimal(out, us / 1_000);
        out.push_str("ms");
    } else {
        jobo_diag::text::push_decimal(out, us);
        out.push_str("us");
    }
}
