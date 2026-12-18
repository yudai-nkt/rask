//! The task list as JSON, for agents and other non-interactive callers.

use serde_json::{json, Value};

use crate::cli::BUILTINS;
use crate::config::{Config, DefaultValue, Input, InputKind, Task, ValueType};

pub fn listing(config: &Config) -> Value {
    json!({ "tasks": config.tasks.iter().map(task).collect::<Vec<_>>() })
}

fn task(task: &Task) -> Value {
    json!({
        "name": task.name,
        "desc": task.desc,
        "invocation": if BUILTINS.contains(&task.name.as_str()) {
            format!("rask --task {}", task.name)
        } else {
            format!("rask {}", task.name)
        },
        "inputs": task.inputs.iter().map(input).collect::<Vec<_>>(),
    })
}

fn input(input: &Input) -> Value {
    let name = &input.name;
    let Some(spec) = &input.spec else {
        return json!({
            "kind": "flag", "name": name, "cli": format!("--{name}"), "type": null,
            "required": false, "default": false, "variadic": false, "choices": [],
            "desc": input.desc,
        });
    };
    let (kind, cli) = match input.kind {
        InputKind::Option => ("option", format!("--{name} <{name}>")),
        _ if spec.variadic => ("arg", format!("<{name}>...")),
        _ => ("arg", format!("<{name}>")),
    };
    let default = match &spec.default {
        DefaultValue::Value(v) if spec.variadic => json!([v]),
        DefaultValue::Value(v) => json!(v),
        DefaultValue::Null | DefaultValue::Required => Value::Null,
    };
    json!({
        "kind": kind, "name": name, "cli": cli,
        "type": match spec.ty { ValueType::String => "string", ValueType::Int => "int" },
        "required": spec.default == DefaultValue::Required,
        "default": default, "variadic": spec.variadic, "choices": spec.choices,
        "desc": input.desc,
    })
}
