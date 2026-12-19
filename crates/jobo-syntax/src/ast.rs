//! The syntax tree: the program as ch. 11 reads it, with spans.
//!
//! The tree keeps what was written (`if` stays an `If`, Rule 11.15 is
//! applied by semantic analysis). `Elided` nodes stand for `…` in the
//! specification's examples only (TV 11.1). `Error` nodes stand where a
//! syntax error was reported.

use crate::Span;

/// A name or label as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

impl Name {
    pub fn is_upper(&self) -> bool {
        self.text.starts_with(|c: char| c.is_ascii_uppercase())
    }
}

// ---- Modules and declarations (Rules 11.8–11.12, 11.18–11.20) ----

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Module {
    pub imports: Vec<Import>,
    pub items: Vec<TopItem>,
}

/// `import std.tap_hold.{Hand, tap_or_hold};`
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub path: Vec<Name>,
    /// The names in braces, for the form that lists them.
    pub names: Option<Vec<Name>>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TopItem {
    Decl(Box<Decl>),
    Test(TestBlock),
    Scenario(ScenarioBlock),
    Elided(Span),
}

/// `@expect(unreachable)`
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    pub name: Name,
    pub args: Vec<Name>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decl {
    pub annotations: Vec<Annotation>,
    pub export: bool,
    /// The doc comments directly before the declaration (Rule 11.3).
    pub doc: Option<Span>,
    pub kind: DeclKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeclKind {
    Type {
        name: Name,
        body: TypeBody,
    },
    Const {
        name: Name,
        ty: Option<Type>,
        value: Expr,
    },
    State {
        name: Name,
        ty: Type,
        value: Expr,
    },
    Main {
        value: Expr,
    },
    Fn {
        name: Name,
        params: Vec<Param>,
        ret: Option<Type>,
        effects: Option<Vec<Name>>,
        body: Block,
    },
    Behavior {
        name: Name,
        params: Vec<Param>,
        effects: Option<Vec<Name>>,
        body: Block,
    },
    /// `keymap k { … }`, `keymap k(src: T) { … }`, or `keymap k(src) = e;`.
    Keymap {
        name: Name,
        form: KeymapForm,
    },
    Base {
        name: Name,
        param: Option<Param>,
        body: MatchBody,
    },
    Layer {
        name: Name,
        param: Option<Param>,
        body: MatchBody,
    },
    Resident {
        name: Name,
        body: ResidentBody,
    },
    Bind {
        target: Expr,
        value: Expr,
    },
    Mapping {
        name: Name,
        claim: Name,
        mods: Name,
        body: Block,
    },
    Hardware {
        name: Name,
        implements: Option<Type>,
        parts: Vec<Part>,
    },
    Keyset {
        name: Name,
        extends: Option<Type>,
        parts: Vec<Part>,
    },
    Board {
        name: Name,
        implements: Vec<Type>,
        parts: Vec<Part>,
    },
    Connector {
        name: Name,
        parts: Vec<Part>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum KeymapForm {
    Match {
        param: Option<Param>,
        body: MatchBody,
    },
    Expr {
        params: Vec<Param>,
        value: Expr,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResidentBody {
    Block(Block),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeBody {
    Variants(Vec<Variant>),
    Record(Vec<Field>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub doc: Option<Span>,
    pub name: Name,
    pub fields: Vec<Type>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub doc: Option<Span>,
    pub label: Name,
    pub ty: Type,
}

/// `const tap t: Behavior`
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub doc: Option<Span>,
    pub is_const: bool,
    pub label: Option<Name>,
    pub name: Name,
    pub ty: Option<Type>,
}

// ---- Types (Rule 11.10) ----

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    /// `Set<Layer>`, `Ortho.PhysicalKey`
    Path {
        path: Vec<Name>,
        args: Vec<Type>,
        span: Span,
    },
    Unit(Span),
    Fn {
        params: Vec<Type>,
        ret: Box<Type>,
        span: Span,
    },
    Error(Span),
}

// ---- Blocks and statements (Rule 11.13) ----

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub items: Vec<Item>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub annotations: Vec<Annotation>,
    pub stmt: Stmt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    /// `:=`
    Set,
    /// `|=`, only in a scoped add (Rule 8.8).
    Union,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let {
        mutable: bool,
        name: Name,
        ty: Option<Type>,
        value: Expr,
    },
    Assign {
        place: Expr,
        op: AssignOp,
        value: Expr,
    },
    Scoped {
        place: Expr,
        op: AssignOp,
        value: Expr,
    },
    /// `tap x`: taps an output item or key intent (Rule 5.11).
    Tap(Expr),
    /// `become y`, or `become tap y` (`tap: true`), which gives `y` a
    /// press and a release made up now (Rule 5.10).
    Become {
        tap: bool,
        target: Expr,
    },
    Claim(Expr),
    End(Expr),
    Take(Span),
    Return(Option<Expr>, Span),
    Expr(Expr),
    Elided(Span),
}

// ---- Expressions (Rules 11.14, 11.15, 11.17, 11.18) ----

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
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

impl BinOp {
    pub fn as_str(self) -> &'static str {
        match self {
            BinOp::Or => "||",
            BinOp::And => "&&",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::In => "in",
            BinOp::Union => "|",
            BinOp::Inter => "&",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixOp {
    Neg,
    Not,
}

/// An argument; `label` for a named one (`tap: A`).
#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub label: Option<Name>,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Int(u64),
    /// In microseconds.
    Duration(u64),
    Bool(bool),
    Unit,
    Name(Name),
    SelfValue,
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Prefix {
        op: PrefixOp,
        expr: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
    },
    Field {
        expr: Box<Expr>,
        name: Name,
    },
    Set(Vec<Expr>),
    /// Pins in a hardware declaration (Rule 11.20).
    List(Vec<Expr>),
    Record {
        path: Vec<Name>,
        fields: Vec<(Name, Expr)>,
    },
    Block(Block),
    If {
        cond: Box<Expr>,
        then: Block,
        otherwise: Option<Box<Expr>>,
    },
    Match {
        head: Box<Expr>,
        body: MatchBody,
    },
    Wait {
        deferring: bool,
        branches: Vec<WaitBranch>,
    },
    Loop(Block),
    While {
        cond: Box<Expr>,
        body: Block,
    },
    For {
        var: Name,
        start: Box<Expr>,
        end: Option<Box<Expr>>,
        body: Block,
    },
    Chain {
        head: Box<Expr>,
        entries: Vec<(Name, Expr)>,
        over: Box<Expr>,
    },
    AnonFn {
        params: Vec<Param>,
        ret: Option<Type>,
        body: Block,
    },
    /// `@expect(x) (e)`
    Annotated {
        annotation: Annotation,
        expr: Box<Expr>,
    },
    Elided,
    Error,
}

// ---- Patterns, matches, waits and grids (Rules 11.16, 11.17) ----

#[derive(Debug, Clone, PartialEq)]
pub struct MatchBody {
    pub items: Vec<MatchItem>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchItem {
    pub annotations: Vec<Annotation>,
    pub kind: MatchItemKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatchItemKind {
    Branch(Box<Branch>),
    Grid(Grid),
    Elided(Span),
}

/// `Pattern ("if" Expr)? "=>" Body`
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Stmt,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub name: Option<Name>,
    pub rows: Vec<Vec<Cell>>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Gap(Span),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaitBranch {
    pub annotations: Vec<Annotation>,
    pub outcomes: Vec<Outcome>,
    pub guard: Option<Expr>,
    pub body: Stmt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedState {
    On,
    Off,
    Any,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Press(Subject),
    Release(Subject),
    After(Expr),
    Full,
    Began(Pattern),
    Ended(Pattern),
    Led(Pattern, LedState),
    Suspend,
    Resume,
    Elided,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    SelfValue,
    Other(Option<Pattern>),
    Deferred(Option<Pattern>),
    Pattern(Pattern),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    Wildcard,
    Bind(Name),
    Int(i64),
    Duration(u64),
    Bool(bool),
    Unit,
    /// A variant, constant, key or narrowing, with arguments if given.
    Path {
        path: Vec<Name>,
        args: Option<Vec<Pattern>>,
    },
    Record {
        path: Vec<Name>,
        fields: Vec<(Name, Option<Pattern>)>,
    },
    Or(Vec<Pattern>),
    Elided,
    Error,
}

// ---- Hardware declarations (Rule 11.20) ----

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub annotations: Vec<Annotation>,
    pub kind: PartKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartKind {
    /// `board: VirtualBoard;`
    Setting {
        label: Name,
        value: Expr,
    },
    /// `K0 = direct(D2, active: Low);`
    Wiring {
        name: Name,
        value: Expr,
    },
    /// `LeftHalf: VirtualBoard;`, `LeftHalf: L0 L1;`
    Half {
        name: Name,
        cells: Vec<Cell>,
    },
    /// `encoder E0 = encoder(…);`, `indicator NavInd;`
    Named {
        kind: Name,
        name: Name,
        value: Option<Expr>,
    },
    /// `keys { … };`, `layout ansi { … };`, `Mx { … };`
    Section {
        name: Name,
        second: Option<Name>,
        parts: Vec<Part>,
    },
    Row(Vec<Cell>),
    Elided,
}

// ---- Test blocks (Rule 11.21) ----

// ---- Timelines (Rule 11.21) ----

/// A timeline: its nodes as read, and, in scenario mode, its `at` nodes
/// as events.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Timeline {
    /// Every top-level node that was read, in order.
    pub nodes: Vec<Node>,
    /// The `at` nodes, checked into events; filled in scenario mode only.
    pub ats: Vec<At>,
    /// From the first node to the end of the timeline: the `}` of its
    /// scenario block, or the end of the text. Empty, at that end, for a
    /// timeline without nodes.
    pub span: Span,
}

/// A node of a timeline: `name args props { children }`.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: Name,
    pub args: Vec<NodeValue>,
    /// `name=value`, which only the vector notation of ch. 2 has.
    pub props: Vec<(Name, NodeValue)>,
    /// `None` without braces; `Some` of the nodes in braces.
    pub children: Option<Vec<Node>>,
    pub span: Span,
}

/// An argument or property value of a node.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeValue {
    /// A value path (`K0`, `std.A`) or a word (`cw`, `on`).
    Word(Expr),
    /// A time in milliseconds, as microseconds (`25.001` is 25001).
    Time { micros: u64, span: Span },
}

impl NodeValue {
    pub fn span(&self) -> Span {
        match self {
            NodeValue::Word(e) => e.span,
            NodeValue::Time { span, .. } => *span,
        }
    }
}

/// An `at` node: the inputs at a time, then the outputs expected.
#[derive(Debug, Clone, PartialEq)]
pub struct At {
    /// In microseconds.
    pub time: u64,
    pub time_span: Span,
    pub inputs: Vec<TestInput>,
    pub expect: Vec<Expected>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TestBlock {
    pub name: Name,
    pub items: Vec<TestItem>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TestItem {
    Assert(Expr),
    Elided,
}

/// `scenario name { parts; timeline }`
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioBlock {
    pub name: Name,
    /// The parts before the timeline, in order.
    pub parts: Vec<ScenarioPart>,
    pub timeline: Timeline,
    pub span: Span,
}

/// A part of a scenario block before its timeline.
#[derive(Debug, Clone, PartialEq)]
pub enum ScenarioPart {
    Keyset(Type),
    KeymapName(Expr),
    KeymapBody(MatchBody),
    DeferralCapacity(u64),
    Elided,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TestInput {
    Press(Expr),
    Release(Expr),
    Step { encoder: Expr, cw: bool },
    Led { led: Expr, on: bool },
    Suspend,
    Resume,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expected {
    Kb(Vec<Expr>),
    Cc(Vec<Expr>),
    Ind { indicator: Expr, on: bool },
    Bootloader(Option<Expr>),
    Reset,
}
