//! The intermediate representation that the compiler lowers a checked
//! entry module to, and that an interpreter (or a later back end)
//! executes on the runtime (design §4.4). Only data: values, expression
//! trees, and for each behavior a control-flow graph whose blocks end in
//! waits, branches or the behavior's end.

mod bounds;
pub mod builtin_constants;
mod burst;
mod bytecode;
mod cfg;
mod expr;
mod known;
mod scenario;
mod spin;
mod test;
mod types;
mod validate;
mod value;

pub use bounds::{Bounds, ForBound, bounds};
pub use bytecode::{from_bytecode, to_bytecode};
pub use cfg::{Behavior, Block, Outcome, Stmt, Subject, Term, Timeout, WaitArm};
pub use expr::{Arm, BinOp, CoerceKind, Expr, ExprKind, Function, HostRead, Pattern, UnOp};
pub use jobo_bytecode::arith;
pub use jobo_bytecode::{
    Debounce, EncoderPins, EncoderSetting, HostSetting, IndicatorPin, KeySetting, KeyWiring, Mode,
    Timing,
};
pub use known::{Env, evaluate};
pub use scenario::{Expected, Scenario, ScenarioInput, ScenarioLine};
pub use spin::{Spin, spinning};
pub use test::{Assertion, Test, TestKind, Tests};
pub use types::{Type, TypeId, Types};
pub use validate::{Invalid, Place, Problem, validate};
pub use value::{BehaviorValue, OutputItem, Shape, Structure, Value};

/// A lowered entry module.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub functions: Vec<Function>,
    pub behaviors: Vec<Behavior>,
    /// The function that is the program's keymap: from an input source
    /// to a behavior (Rules 8.1, 10.12).
    pub keymap: u32,
    /// Each indicator's binding, by indicator index (Rule 4.25), as a
    /// function without parameters (it may have locals).
    pub bindings: Vec<Function>,
    pub keys: u16,
    pub encoders: u16,
    pub indicators: u16,
    /// Each shared state variable's initial value, by variable (Rule
    /// 3.6).
    pub states: Vec<Value>,
    /// The largest number of events all activations together may defer
    /// (Rule 5.13): `main`'s `deferral_capacity`, or 16 (Rule 9.4).
    pub deferral_capacity: u32,
    /// Every type the program's values have.
    pub types: Types,
    /// Each shared state variable's type, by variable.
    pub state_types: Vec<TypeId>,
    /// The halves of a split keyboard; 0 when it is not split.
    pub halves: u16,
    /// The most data words a behavior value holds besides its structure
    /// (Rule 7.10; milestone 4 design, §5.1).
    pub behavior_data: u32,
    /// Every shape a behavior value of the program can have, children
    /// before their parents; the first three are [`Structure::base`].
    pub structures: Vec<Structure>,
    /// The most `become tap` hand-overs on one chain within a reaction
    /// (Rule 5.17), which bounds the releases they make up (Rule 5.10).
    pub handovers: u32,
    /// The most hand-overs, by `become` or `become tap`, on one chain
    /// within a reaction (Rule 5.17): what a reaction's successors can
    /// add to its report changes (Rule 7.23).
    pub chain: u32,
    /// What the input boundary needs of `main`'s hardware (Rules 4.9,
    /// 4.11, 4.13).
    pub hardware: Hardware,
    /// The MCU and bootloader the program is built for: those of the
    /// board `main` runs on, `Virtual` without one.
    pub target: jobo_bytecode::target::Target,
}

/// The hardware's timing, each key's debounce settings and each
/// encoder's, in declaration order: the bytecode's Hardware section.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hardware {
    pub timing: Timing,
    pub keys: Vec<KeySetting>,
    pub encoders: Vec<EncoderSetting>,
    /// The host connection (Rules 4.21, 4.22).
    pub host: HostSetting,
    /// Each key's wiring, each encoder's pins and each indicator's pin,
    /// in declaration order, as MCU pins (milestone 4 design, §5.5).
    pub keys_wiring: Vec<KeyWiring>,
    pub encoder_pins: Vec<EncoderPins>,
    pub indicators: Vec<IndicatorPin>,
}

impl Default for Program {
    fn default() -> Self {
        Program {
            functions: Vec::new(),
            behaviors: Vec::new(),
            keymap: 0,
            bindings: Vec::new(),
            keys: 0,
            encoders: 0,
            indicators: 0,
            states: Vec::new(),
            deferral_capacity: 16,
            types: Types::default(),
            state_types: Vec::new(),
            halves: 0,
            behavior_data: 0,
            structures: Structure::base(),
            handovers: 0,
            chain: 0,
            hardware: Hardware::default(),
            target: jobo_bytecode::target::Target::default(),
        }
    }
}

/// A program's names, by the IR's numbers: what tools show and read, and
/// nothing a run needs. It is kept apart from [`Program`], so an IR given
/// to a device carries no strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Symbols {
    /// Physical keys, by declaration index.
    pub keys: Vec<String>,
    pub encoders: Vec<String>,
    pub indicators: Vec<String>,
    /// Indexed like `Program::functions`.
    pub functions: Vec<String>,
    /// Indexed like `Program::behaviors`.
    pub behaviors: Vec<String>,
    /// Indexed like `Program::states`.
    pub states: Vec<String>,
}
