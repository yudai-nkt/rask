//! The `rask.kdl` model and how to find and load it.

mod error;
mod parse;

pub use error::ConfigError;
pub use parse::parse_str;

#[derive(Debug, Clone)]
pub struct Config {
    pub tasks: Vec<Task>,
    pub hooks: Vec<Hook>,
}

impl Config {
    pub fn task(&self, name: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.name == name)
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    pub name: String,
    pub desc: Option<String>,
    pub inputs: Vec<Input>,
    pub runs: Vec<Run>,
}

impl Task {
    pub fn input(&self, name: &str) -> Option<&Input> {
        self.inputs.iter().find(|i| i.name == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Flag,
    Option,
    Arg,
}

#[derive(Debug, Clone)]
pub struct Input {
    pub kind: InputKind,
    pub name: String,
    pub desc: Option<String>,
    /// `None` if and only if `kind` is [`InputKind::Flag`].
    pub spec: Option<ValueSpec>,
}

#[derive(Debug, Clone)]
pub struct ValueSpec {
    pub ty: ValueType,
    pub default: DefaultValue,
    pub variadic: bool,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    String,
    Int,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultValue {
    Required,
    Null,
    Value(String),
}

#[derive(Debug, Clone)]
pub struct Run {
    pub base: String,
    pub pieces: Vec<Piece>,
}

/// One `opt` or `pos` child of `run`, appended to the command in written order.
#[derive(Debug, Clone)]
pub struct Piece {
    pub kind: PieceKind,
    pub values: Vec<PieceValue>,
    /// `if=<flag>`: the piece is included only when that flag is set.
    pub cond: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    Opt,
    Pos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PieceValue {
    Literal(String),
    /// `(var)<name>`: a reference to an option or arg.
    Var(String),
}

#[derive(Debug, Clone)]
pub struct Hook {}
