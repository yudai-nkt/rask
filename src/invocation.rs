//! Turning what the user gave (CLI words or a hook entry) into a value for every task input.

use std::collections::BTreeMap;

use clap::{Arg, ArgAction, Command};

use crate::config::{CallValue, DefaultValue, InputKind, Task, TaskCall, ValueSpec, ValueType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Flag(bool),
    Single(String),
    Many(Vec<String>),
    /// An omitted optional input whose default is `#null`.
    Null,
}

/// Only the inputs the user actually gave.
pub type Provided = BTreeMap<String, Value>;
/// A value for every input of the task.
pub type Values = BTreeMap<String, Value>;

#[derive(Debug, thiserror::Error)]
pub enum UsageError {
    #[error("{0}")]
    Cli(clap::Error),
    #[error("`{value}` is not an int (for `{name}`)")]
    InvalidInt { name: String, value: String },
    #[error("`{value}` is not allowed for `{name}` (choices: {})", choices.join(", "))]
    NotInChoices {
        name: String,
        value: String,
        choices: Vec<String>,
    },
    #[error("missing required input: {}", .0.join(", "))]
    MissingRequired(Vec<String>),
}

/// The task's inputs as a clap command, so `rask <task> --help` and argument errors come from clap.
///
/// Nothing is marked required here: missing required inputs are reported by [`resolve`], so the
/// interactive path can ask for them instead.
pub fn task_command(task: &Task) -> Command {
    let mut cmd = Command::new(task.name.clone()).bin_name(format!("rask {}", task.cli_name()));
    if let Some(desc) = &task.desc {
        cmd = cmd.about(desc.clone());
    }
    for input in &task.inputs {
        let mut arg = Arg::new(input.name.clone());
        if let Some(desc) = &input.desc {
            arg = arg.help(desc.clone());
        }
        arg = match (input.kind, &input.spec) {
            (InputKind::Flag, _) => arg.long(input.name.clone()).action(ArgAction::SetTrue),
            (InputKind::Option, _) => arg
                .long(input.name.clone())
                .value_name(input.name.clone())
                .num_args(1)
                .action(ArgAction::Set)
                .value_parser(clap::value_parser!(String)),
            (InputKind::Arg, spec) => {
                let variadic = spec.as_ref().is_some_and(|s| s.variadic);
                arg.value_name(input.name.clone())
                    .num_args(if variadic {
                        clap::builder::ValueRange::new(1..)
                    } else {
                        clap::builder::ValueRange::new(1..=1)
                    })
                    .action(if variadic {
                        ArgAction::Append
                    } else {
                        ArgAction::Set
                    })
                    .value_parser(clap::value_parser!(String))
            }
        };
        cmd = cmd.arg(arg);
    }
    cmd
}

pub fn parse_args(task: &Task, args: &[String]) -> Result<Provided, UsageError> {
    let matches = task_command(task)
        .try_get_matches_from(std::iter::once(task.name.clone()).chain(args.iter().cloned()))
        .map_err(UsageError::Cli)?;
    let mut provided = Provided::new();
    for input in &task.inputs {
        let name = input.name.as_str();
        match &input.spec {
            None => {
                if matches.get_flag(name) {
                    provided.insert(name.to_string(), Value::Flag(true));
                }
            }
            Some(spec) if spec.variadic => {
                if let Some(values) = matches.get_many::<String>(name) {
                    provided.insert(name.to_string(), Value::Many(values.cloned().collect()));
                }
            }
            Some(_) => {
                if let Some(value) = matches.get_one::<String>(name) {
                    provided.insert(name.to_string(), Value::Single(value.clone()));
                }
            }
        }
    }
    Ok(provided)
}

/// A hook entry or task call, read exactly as the equivalent command line would be.
pub fn from_call(task: &Task, entry: &TaskCall) -> Result<Provided, UsageError> {
    let mut args = Vec::new();
    for (key, value) in &entry.props {
        match value {
            CallValue::Bool(true) => args.push(format!("--{key}")),
            CallValue::Bool(false) => {}
            CallValue::Text(text) => args.push(format!("--{key}={text}")),
        }
    }
    if !entry.args.is_empty() {
        args.push("--".to_string());
        args.extend(entry.args.iter().cloned());
    }
    parse_args(task, &args)
}

/// Names of required inputs absent from `provided`, in declaration order.
pub fn missing_required(task: &Task, provided: &Provided) -> Vec<String> {
    task.inputs
        .iter()
        .filter(|i| {
            i.spec
                .as_ref()
                .is_some_and(|s| s.default == DefaultValue::Required)
        })
        .filter(|i| !provided.contains_key(&i.name))
        .map(|i| i.name.clone())
        .collect()
}

pub fn resolve(task: &Task, mut provided: Provided) -> Result<Values, UsageError> {
    let missing = missing_required(task, &provided);
    let mut values = Values::new();
    for input in &task.inputs {
        let given = provided.remove(&input.name);
        let value = match (&input.spec, given) {
            (None, given) => given.unwrap_or(Value::Flag(false)),
            (Some(spec), Some(given)) => {
                check(&input.name, spec, &given)?;
                given
            }
            (Some(spec), None) => match &spec.default {
                DefaultValue::Required => continue,
                DefaultValue::Null => Value::Null,
                DefaultValue::Value(v) if spec.variadic => Value::Many(vec![v.clone()]),
                DefaultValue::Value(v) => Value::Single(v.clone()),
            },
        };
        values.insert(input.name.clone(), value);
    }
    if !missing.is_empty() {
        return Err(UsageError::MissingRequired(missing));
    }
    Ok(values)
}

fn check(name: &str, spec: &ValueSpec, value: &Value) -> Result<(), UsageError> {
    let items: Vec<&String> = match value {
        Value::Single(v) => vec![v],
        Value::Many(vs) => vs.iter().collect(),
        Value::Flag(_) | Value::Null => vec![],
    };
    for item in items {
        if spec.ty == ValueType::Int && item.parse::<i64>().is_err() {
            return Err(UsageError::InvalidInt {
                name: name.to_string(),
                value: item.clone(),
            });
        }
        if !spec.choices.is_empty() && !spec.choices.contains(item) {
            return Err(UsageError::NotInChoices {
                name: name.to_string(),
                value: item.clone(),
                choices: spec.choices.clone(),
            });
        }
    }
    Ok(())
}
