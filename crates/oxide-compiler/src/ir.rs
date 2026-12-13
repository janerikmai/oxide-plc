//! Target-independent, typed control-flow representation.
use crate::diagnostic::Location;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Bool,
    I16,
    Record(usize),
    Enum(usize),
    Array {
        element: ArrayElement,
        length: usize,
    },
}

#[derive(Clone, Debug)]
pub struct Module {
    pub execution: Vec<ExecutionBound>,
    pub counters: Vec<CounterDeclaration>,
    pub timers: Vec<TimerDeclaration>,
    pub tasks: Vec<CyclicTask>,
    pub functions: Vec<Function>,
    pub blocks: Vec<FunctionBlock>,
    pub instances: Vec<Instance>,
    pub records: Vec<Record>,
    pub enums: Vec<Enumeration>,
}
#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub parameters: Vec<Variable>,
    pub locals: Vec<Variable>,
    pub result: Type,
    pub body: Vec<Statement>,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub struct Variable {
    pub id: usize,
    pub ty: Type,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub struct Expression {
    pub ty: Type,
    pub kind: ExpressionKind,
    pub source_range: crate::diagnostic::SourceRange,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub enum ExpressionKind {
    Bool(bool),
    Integer(i16),
    Enum {
        enumeration: usize,
        variant: usize,
    },
    Variable(usize),
    State(usize),
    Index {
        base: Box<Expression>,
        index: usize,
    },
    Field {
        base: Box<Expression>,
        field: usize,
    },
    Not(Box<Expression>),
    Binary(Binary, Box<Expression>, Box<Expression>),
    Call {
        function: String,
        arguments: Vec<Expression>,
    },
}
#[derive(Clone, Copy, Debug)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}
#[derive(Clone, Debug)]
pub enum Statement {
    /// A finite repetition, with no iterator value, lowered before target execution.
    Repeat {
        source_range: crate::diagnostic::SourceRange,
        iterations: usize,
        body: Vec<Statement>,
    },
    AssignField {
        variable: usize,
        path: Vec<Projection>,
        value: Expression,
    },
    StateAssign {
        field: usize,
        value: Expression,
    },
    Assign {
        variable: usize,
        value: Expression,
    },
    If {
        condition: Expression,
        then_body: Vec<Statement>,
        else_body: Vec<Statement>,
    },
    Return(Expression),
}

/// A scalar initial value, independent of target storage syntax.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialValue {
    Bool(bool),
    Integer(i16),
    Enum { enumeration: usize, variant: usize },
}
#[derive(Clone, Debug)]
pub struct StateField {
    pub source_range: crate::diagnostic::SourceRange,
    pub initial_range: crate::diagnostic::SourceRange,
    pub retain: bool,
    pub id: usize,
    pub name: String,
    pub ty: Type,
    pub initial: InitialValue,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub struct FunctionBlock {
    pub id: usize,
    pub name: String,
    pub fields: Vec<StateField>,
    pub cycle: Function,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub struct Instance {
    pub id: usize,
    pub name: String,
    pub block: usize,
    pub location: Location,
}

/// Logical layout only: no Rust ABI, packing, address or target syntax.
#[derive(Clone, Debug)]
pub struct Record {
    pub specialization: Option<RecordSpecialization>,
    pub id: usize,
    pub name: String,
    pub fields: Vec<RecordField>,
    pub depth: usize,
    pub leaf_count: usize,
    pub logical_bits: usize,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub struct RecordField {
    pub id: usize,
    pub name: String,
    pub ty: Type,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayElement {
    Bool,
    I16,
}
impl ArrayElement {
    pub fn ty(self) -> Type {
        match self {
            Self::Bool => Type::Bool,
            Self::I16 => Type::I16,
        }
    }
}
/// A checked static path into a local aggregate value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Field(usize),
    Index(usize),
}

/// Closed nominal domain; tags are source-order ordinals, not a Rust ABI.
#[derive(Clone, Debug)]
pub struct Enumeration {
    pub id: usize,
    pub name: String,
    pub variants: Vec<String>,
    pub location: Location,
}

/// Finite source identity; not a target layout or native ABI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordSpecialization {
    pub template: String,
    pub length: usize,
}

/// A single logical scan entry, not a physical I/O or scheduler binding.
#[derive(Clone, Debug)]
pub struct CyclicTask {
    pub name: String,
    pub instance: usize,
    pub period_ms: u32,
    /// Channels map positionally to the cycle's copied scalar parameters.
    pub inputs: Vec<String>,
    pub output: String,
    pub location: Location,
}

/// Non-retentive timer families with a fixed positive millisecond preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerKind {
    Ton,
    Tof,
    Tp,
}
#[derive(Clone, Debug)]
pub struct TimerDeclaration {
    pub id: usize,
    pub name: String,
    pub kind: TimerKind,
    pub preset_ms: u32,
    pub location: Location,
}

/// Signed 16-bit, sampled, non-retentive counter recipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterKind {
    Ctu,
    Ctd,
    Ctud,
}
#[derive(Clone, Debug)]
pub struct CounterDeclaration {
    pub id: usize,
    pub name: String,
    pub kind: CounterKind,
    pub preset: i16,
    pub location: Location,
}

/// Conservative logical work units; not bytes, cycles, physical stack or WCET.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecutionCost {
    pub iterations: u64,
    pub calls: u64,
    pub aggregate_cells: u64,
    pub steps: u64,
    pub call_depth: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionBound {
    pub entry: String,
    pub cost: ExecutionCost,
}
