//! The `rask.kdl` model and how to find and load it.

mod error;
mod parse;

use std::path::{Path, PathBuf};

pub use error::ConfigError;
pub use parse::parse_str;

pub const FILE_NAME: &str = "rask.kdl";

#[derive(Debug, Clone)]
pub struct Config {
    pub tasks: Vec<Task>,
    pub hooks: Vec<Hook>,
}

impl Config {
    pub fn task(&self, name: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.name == name)
    }

    pub fn hook(&self, name: &str) -> Option<&Hook> {
        self.hooks.iter().find(|h| h.name == name)
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    pub name: String,
    pub desc: Option<String>,
    pub inputs: Vec<Input>,
    /// `env` children, in written order.
    pub envs: Vec<EnvVar>,
    /// `run` and `task` children, in written order.
    pub steps: Vec<Step>,
}

/// What a task does, one child at a time.
#[derive(Debug, Clone)]
pub enum Step {
    Run(Run),
    /// `task <name> ...`: run another task at this point.
    Call(TaskCall),
}

/// `env <NAME> <value>` or `env <NAME> default=<value>`, optionally with `if=<flag>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvVar {
    pub name: String,
    /// `default=`: set only when the variable is not already set (absent or empty).
    pub default: bool,
    pub value: EnvValue,
    /// `if=<flag>`: the variable is set only when that flag is set.
    pub cond: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvValue {
    Literal(String),
    /// `(var)<name>`: a reference to an option or arg.
    Var(String),
    /// `(cmd)"<command>"`: the command's standard output.
    Cmd(String),
}

impl Task {
    pub fn input(&self, name: &str) -> Option<&Input> {
        self.inputs.iter().find(|i| i.name == name)
    }

    pub fn runs(&self) -> impl Iterator<Item = &Run> {
        self.steps.iter().filter_map(|s| match s {
            Step::Run(run) => Some(run),
            Step::Call(_) => None,
        })
    }

    pub fn calls(&self) -> impl Iterator<Item = &TaskCall> {
        self.steps.iter().filter_map(|s| match s {
            Step::Call(call) => Some(call),
            Step::Run(_) => None,
        })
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
pub struct Hook {
    pub name: String,
    pub parallel: bool,
    pub tasks: Vec<TaskCall>,
    /// Glob; the hook is skipped when no staged file matches it.
    pub changed: Option<String>,
}

/// `task <name> <arg values>... <flag-or-option>=<value>...` inside a hook or a task.
#[derive(Debug, Clone)]
pub struct TaskCall {
    pub task: String,
    pub args: Vec<String>,
    pub props: Vec<(String, CallValue)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallValue {
    Bool(bool),
    /// Strings and ints (as decimal text).
    Text(String),
}

/// Finds `rask.kdl` in `start` or the nearest ancestor that has one.
pub fn discover(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|d| d.join(FILE_NAME))
        .find(|p| p.is_file())
}

/// Reads and parses a config file.
#[allow(clippy::result_large_err)] // see parse.rs
pub fn load(path: &Path) -> Result<Config, ConfigError> {
    let source = std::fs::read_to_string(path).map_err(|e| ConfigError {
        message: format!("cannot read {}: {e}", path.display()),
        help: None,
        span: None,
        src: miette::NamedSource::new(path.display().to_string(), String::new()),
    })?;
    parse_str(&source, &path.display().to_string())
}
