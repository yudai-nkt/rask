//! The `rask.kdl` model and how to find and load it.

mod parse;

use std::path::{Path, PathBuf};

use miette::{NamedSource, SourceSpan};

use crate::diagnostic::{Diagnostic, Page, Severity};

pub use parse::analyze;

pub const FILE_NAME: &str = "rask.kdl";

/// Hook names git invokes (githooks(5)).
pub const GIT_HOOKS: &[&str] = &[
    "applypatch-msg",
    "pre-applypatch",
    "post-applypatch",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-rebase",
    "post-checkout",
    "post-merge",
    "pre-push",
    "pre-receive",
    "update",
    "proc-receive",
    "post-receive",
    "post-update",
    "reference-transaction",
    "push-to-checkout",
    "pre-auto-gc",
    "post-rewrite",
    "sendemail-validate",
    "fsmonitor-watchman",
    "p4-changelist",
    "p4-prepare-changelist",
    "p4-post-changelist",
    "p4-pre-submit",
    "post-index-change",
];

#[derive(Debug, Clone)]
pub struct Config {
    /// Every task, top-level and in groups, in written order.
    pub tasks: Vec<Task>,
    pub groups: Vec<Group>,
    pub hooks: Vec<Hook>,
}

impl Config {
    /// A task by its full name: `lint` (top level) or `fmt.rust` (in group `fmt`).
    pub fn task(&self, full_name: &str) -> Option<&Task> {
        let (group, name) = match full_name.split_once('.') {
            Some((group, name)) => (Some(group), name),
            None => (None, full_name),
        };
        self.tasks
            .iter()
            .find(|t| t.group.as_deref() == group && t.name == name)
    }

    pub fn group(&self, name: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.name == name)
    }

    /// The tasks of a group in written order; `None` is the unnamed root group's own tasks.
    pub fn tasks_in(&self, group: Option<&str>) -> Vec<&Task> {
        self.tasks
            .iter()
            .filter(|t| t.group.as_deref() == group)
            .collect()
    }

    pub fn hook(&self, name: &str) -> Option<&Hook> {
        self.hooks.iter().find(|h| h.name == name)
    }
}

/// `group <name> { task ... }`: tasks that share a first word on the command line.
#[derive(Debug, Clone)]
pub struct Group {
    pub name: String,
    pub desc: Option<String>,
    /// The `group` node.
    pub span: SourceSpan,
}

#[derive(Debug, Clone)]
pub struct Task {
    /// The task's own name, without its group.
    pub name: String,
    /// The group it is defined in; `None` for a top-level task.
    pub group: Option<String>,
    pub desc: Option<String>,
    pub inputs: Vec<Input>,
    /// `env` children, in written order.
    pub envs: Vec<EnvVar>,
    /// `run` and `call` children, in written order.
    pub steps: Vec<Step>,
    /// The `task` node.
    pub span: SourceSpan,
}

/// What a task does, one child at a time.
#[derive(Debug, Clone)]
pub enum Step {
    Run(Run),
    /// `call <name> ...`: run another task at this point.
    Call(TaskCall),
}

/// `if=<flag>` or `unless=<flag>` on `opt`, `pos` or `env`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cond {
    pub flag: String,
    /// `unless=`: applies when the flag is off.
    pub negated: bool,
}

impl From<&str> for Cond {
    /// An `if=` condition.
    fn from(flag: &str) -> Self {
        Cond {
            flag: flag.to_string(),
            negated: false,
        }
    }
}

/// `env <NAME> <value>` or `env <NAME> default=<value>`, optionally with `if=` or `unless=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvVar {
    pub name: String,
    /// `default=`: set only when the variable is not already set (absent or empty).
    pub default: bool,
    pub value: EnvValue,
    /// `if=`/`unless=`: the variable is set only when the condition holds.
    pub cond: Option<Cond>,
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
    /// `fmt.rust` or `lint`: how `rask.kdl` and config errors name the task.
    pub fn full_name(&self) -> String {
        match &self.group {
            Some(group) => format!("{group}.{}", self.name),
            None => self.name.clone(),
        }
    }

    /// `fmt rust` or `lint`: how the task is typed on the command line.
    pub fn cli_name(&self) -> String {
        match &self.group {
            Some(group) => format!("{group} {}", self.name),
            None => self.name.clone(),
        }
    }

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
    /// The `flag`, `option` or `arg` node.
    pub span: SourceSpan,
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
    /// `if=`/`unless=`: the piece is included only when the condition holds.
    pub cond: Option<Cond>,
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
    /// The `changed` value; `Some` if and only if `changed` is.
    pub changed_span: Option<SourceSpan>,
    /// The `hook` node.
    pub span: SourceSpan,
}

/// `call <name> <arg values>... <flag-or-option>=<value>...` inside a hook or a task.
#[derive(Debug, Clone)]
pub struct TaskCall {
    /// The callee's full name (`fmt.rust`), resolved from where the call is written.
    pub task: String,
    pub args: Vec<String>,
    pub props: Vec<(String, CallValue)>,
    /// The `call` node.
    pub span: SourceSpan,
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

/// What [`analyze`] found in a config file.
#[derive(Debug)]
pub struct Analysis {
    /// The tasks, groups and hooks without errors (and calling only such tasks); `None` when
    /// the file is not valid KDL.
    pub config: Option<Config>,
    /// Every top-level `hook` whose name parsed, including those dropped from `config`.
    pub hook_names: Vec<String>,
    /// The `changed` glob of every hook in `hook_names` that has one, with the span of its
    /// value, including those dropped from `config`.
    pub changed_globs: Vec<(String, SourceSpan)>,
    /// Every error, in source order.
    pub diagnostics: Vec<Diagnostic>,
    pub src: NamedSource<String>,
}

impl Analysis {
    /// The config, if nothing was wrong; otherwise every error.
    fn into_result(self) -> Result<Config, Vec<Diagnostic>> {
        match self.config {
            Some(config) if self.diagnostics.is_empty() => Ok(config),
            _ => Err(self.diagnostics),
        }
    }
}

/// Parses `source` (named `file_name` in diagnostics), failing with every error in it.
pub fn parse_str(source: &str, file_name: &str) -> Result<Config, Vec<Diagnostic>> {
    analyze(source, file_name).into_result()
}

/// Reads and parses a config file, failing with every error in it.
pub fn load(path: &Path) -> Result<Config, Vec<Diagnostic>> {
    load_analysis(path).map_err(|e| vec![e])?.into_result()
}

/// Reads and analyzes a config file; fails only when it cannot be read.
// `Diagnostic` carries its source for miette; this error path is taken once per run.
#[allow(clippy::result_large_err)]
pub fn load_analysis(path: &Path) -> Result<Analysis, Diagnostic> {
    let source = std::fs::read_to_string(path).map_err(|e| Diagnostic {
        severity: Severity::Error,
        code: "rask::io",
        message: format!("cannot read {}: {e}", path.display()),
        span: None,
        label: String::new(),
        related: Vec::new(),
        help: None,
        url: Some(Page::Overview.url()),
        src: None,
    })?;
    Ok(analyze(&source, &path.display().to_string()))
}
