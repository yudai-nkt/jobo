//! Expressions, as trees. An expression never waits: functions cannot
//! (Rule 6.5), and a wait ends a statement.

use crate::cfg::Stmt;
use crate::types::TypeId;
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    /// `size(s)` (Rule 7.11).
    Size,
    /// `Key(k)`: the input source of a physical key (Rule 7.4).
    SourceOfKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    Union,
    Inter,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

/// A coercion of Rule 7.7's table (and Rule 8.4's), made explicit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoerceKind {
    /// A host key or modifier to a key intent.
    IntentOf,
    /// A key intent or consumer control to an output item.
    OutputOf,
    /// An output item to the behavior that holds it (Rule 3.7).
    BehaviorOf,
    /// A value to `Some` of it (Rule 8.4).
    SomeOf,
}

/// What `host.x` reads (Rule 4.24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostRead {
    /// A host LED, by its index in Rule 7.3's order.
    Led(u8),
    Suspended,
}

/// An expression with its type.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub ty: TypeId,
    pub kind: ExprKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Const(Value),
    /// A parameter or local variable, by slot.
    Local(u32),
    /// A call of a function, by index into `Program::functions`.
    Call {
        func: u32,
        args: Vec<Expr>,
    },
    /// A call through a value of function type (Rule 7.13): the callee
    /// evaluates to a `Value::Function`.
    CallValue {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// A record's field, by its position.
    Field(Box<Expr>, u32),
    Record(u32, Vec<Expr>),
    Variant(u32, u32, Vec<Expr>),
    Set(Vec<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Match(Box<Expr>, Vec<Arm>),
    /// Statements, then the value.
    Block(Vec<Stmt>, Option<Box<Expr>>),
    While(Box<Expr>, Box<Expr>),
    For {
        var: u32,
        start: Box<Expr>,
        end: Box<Expr>,
        body: Box<Expr>,
        /// Where the loop is, numbered with the constructions' sites;
        /// not in the bytecode, which reads it back as 0.
        site: u32,
    },
    /// `for x in s` over a set (Rules 7.11, 7.16): the body once per
    /// element of `set`, in the order of the element type's values.
    ForIn {
        var: u32,
        set: Box<Expr>,
        body: Box<Expr>,
        /// As `For`'s.
        site: u32,
    },
    Coerce(CoerceKind, Box<Expr>),
    Host(HostRead),
    /// A declared behavior with its arguments, as a value. `site`
    /// numbers the place in the source that makes it, for the check of
    /// Rule 7.10; it means nothing at run time.
    Behavior {
        id: u32,
        args: Vec<Expr>,
        site: u32,
    },
    /// `intent(key, add: …, suppress: …)` (Rule 3.12): an
    /// `Option<HostKey>` and two sets of modifiers.
    Intent {
        key: Box<Expr>,
        add: Box<Expr>,
        suppress: Box<Expr>,
    },
    /// `return e;` in a function.
    Return(Box<Expr>),
    /// `self` in a behavior: its own input source.
    SelfSource,
    /// What a shared state variable reads (Rule 6.7).
    State(u32),
    /// `base_value(x)`: a variable's base value (Rule 6.7).
    BaseValue(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Wild,
    /// Binds the value to a slot.
    Bind(u32),
    /// A value of the given type: the matched value's type.
    Value(TypeId, Value),
    Variant(u32, u32, Vec<Pattern>),
    Record(u32, Vec<Pattern>),
    Some(Box<Pattern>),
    None,
    /// An input source that is a given key, by key index (`Key(K0)`).
    SourceKey(u16),
    /// An input source that is a key, whose physical key the pattern
    /// matches (`Key(k)`, `Key(_)`).
    SourceOfKey(Box<Pattern>),
    Or(Vec<Pattern>),
}

/// A pure function: its parameters are slots `0..params`.
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub params: u32,
    pub locals: u32,
    /// Each slot's type, parameters first; as long as `locals`.
    pub local_types: Vec<TypeId>,
    pub result: TypeId,
    pub body: Expr,
}
