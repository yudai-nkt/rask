//! Building the shell command line for each `run` of a task.

use crate::config::{CallValue, Cond, Config, EnvValue, PieceValue, Run, Step, Task, TaskCall};
use crate::invocation::{self, UsageError, Value, Values};

/// One command string per `run`: the base as written, then each included `opt`/`pos` value
/// shell-quoted, in written order.
pub fn render(task: &Task, values: &Values) -> Vec<String> {
    task.runs().map(|run| render_run(run, values)).collect()
}

/// Whether an `if=`/`unless=` condition (or none) holds with these input values.
fn applies(cond: Option<&Cond>, values: &Values) -> bool {
    cond.is_none_or(|c| (values.get(&c.flag) == Some(&Value::Flag(true))) != c.negated)
}

fn render_run(run: &Run, values: &Values) -> String {
    let mut line = run.base.clone();
    for piece in &run.pieces {
        if !applies(piece.cond.as_ref(), values) {
            continue;
        }
        let mut words = Vec::new();
        let mut dropped = false;
        for value in &piece.values {
            match value {
                PieceValue::Literal(text) => words.push(text.clone()),
                PieceValue::Var(name) => match values.get(name) {
                    Some(Value::Single(v)) => words.push(v.clone()),
                    Some(Value::Many(vs)) => words.extend(vs.iter().cloned()),
                    _ => dropped = true,
                },
            }
        }
        if dropped {
            continue;
        }
        for word in words {
            line.push(' ');
            line.push_str(&shell_words::quote(&word));
        }
    }
    line
}

/// Everything a task invocation does: its `env` lines, then its steps in written order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub env: Vec<EnvLine>,
    pub steps: Vec<PlanStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanStep {
    Cmd(String),
    /// A called task; `label` reads like its command line (without `rask`).
    Call {
        label: String,
        plan: Plan,
    },
}

/// The task's env lines and steps with these values; calls resolved recursively.
pub fn plan(config: &Config, task: &Task, values: &Values) -> Result<Plan, UsageError> {
    let mut steps = Vec::new();
    for step in &task.steps {
        steps.push(match step {
            Step::Run(run) => PlanStep::Cmd(render_run(run, values)),
            Step::Call(call) => {
                let callee = config
                    .task(&call.task)
                    .expect("calls are validated at load time");
                let values = invocation::resolve(callee, invocation::from_call(callee, call)?)?;
                PlanStep::Call {
                    label: call_label(call),
                    plan: plan(config, callee, &values)?,
                }
            }
        });
    }
    Ok(Plan {
        env: render_env(task, values),
        steps,
    })
}

/// A call as it would be typed after `rask`: name, args, then props in written order
/// (`#true` → `--k`, `#false` omitted, a value → `--k <value>`), shell-quoted.
pub fn call_label(call: &TaskCall) -> String {
    let mut words: Vec<String> = call.task.split('.').map(str::to_string).collect();
    words.extend(call.args.iter().cloned());
    for (key, value) in &call.props {
        match value {
            CallValue::Bool(true) => words.push(format!("--{key}")),
            CallValue::Bool(false) => {}
            CallValue::Text(text) => {
                words.push(format!("--{key}"));
                words.push(text.clone());
            }
        }
    }
    shell_words::join(words)
}

/// `--dry-run` output for a plan: its `export` lines, then each step. A call is introduced by
/// its label as `#` comment lines; one with its own `env` is wrapped in `( ... )` so pasting the output
/// does not leak those variables into later steps.
pub fn dry_run(plan: &Plan) -> Vec<String> {
    let mut lines: Vec<String> = plan.env.iter().map(export_line).collect();
    for step in &plan.steps {
        match step {
            PlanStep::Cmd(cmd) => lines.push(cmd.clone()),
            PlanStep::Call { label, plan } => {
                // A quoted value may span lines; keep every line of the label a comment.
                lines.extend(label.split('\n').map(|l| format!("# {l}")));
                let wrap = !plan.env.is_empty();
                if wrap {
                    lines.push("(".to_string());
                }
                lines.extend(dry_run(plan));
                if wrap {
                    lines.push(")".to_string());
                }
            }
        }
    }
    lines
}

/// One included `env` line, with its value resolved except for `(cmd)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvLine {
    pub name: String,
    /// Set only when the variable is not already set (absent or empty).
    pub default: bool,
    pub source: EnvSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvSource {
    Text(String),
    /// A command whose standard output is the value; run only when the value is needed.
    Cmd(String),
}

/// The task's `env` lines that apply with these input values, in written order: a line whose
/// `if=`/`unless=` condition does not hold, or whose `(var)` input is `#null`, is dropped.
pub fn render_env(task: &Task, values: &Values) -> Vec<EnvLine> {
    task.envs
        .iter()
        .filter(|env| applies(env.cond.as_ref(), values))
        .filter_map(|env| {
            let source = match &env.value {
                EnvValue::Literal(text) => EnvSource::Text(text.clone()),
                EnvValue::Cmd(cmd) => EnvSource::Cmd(cmd.clone()),
                EnvValue::Var(name) => match values.get(name) {
                    Some(Value::Single(v)) => EnvSource::Text(v.clone()),
                    _ => return None,
                },
            };
            Some(EnvLine {
                name: env.name.clone(),
                default: env.default,
                source,
            })
        })
        .collect()
}

/// `line` as a shell `export` statement that sets the same value when run (for `--dry-run`).
pub fn export_line(line: &EnvLine) -> String {
    let name = &line.name;
    match (&line.source, line.default) {
        (EnvSource::Text(text), false) => format!("export {name}={}", shell_words::quote(text)),
        (EnvSource::Cmd(cmd), false) => format!("export {name}=\"{}\"", subst(cmd)),
        // Inside `"${NAME:-...}"`, shells disagree on quotes and backslashes (bash keeps the
        // backslash of `\}`, and a `'` breaks it), so only plain values use that form.
        (EnvSource::Text(text), true) if !text.chars().all(plain) => format!(
            "[ -n \"${{{name}:-}}\" ] || export {name}={}",
            shell_words::quote(text)
        ),
        (EnvSource::Text(text), true) => format!("export {name}=\"${{{name}:-{text}}}\""),
        (EnvSource::Cmd(cmd), true) => format!("export {name}=\"${{{name}:-{}}}\"", subst(cmd)),
    }
}

/// A character that means itself inside `"${NAME:-...}"` in every POSIX shell.
fn plain(c: char) -> bool {
    c.is_ascii_alphanumeric() || " -_./:@%+,=~".contains(c)
}

/// `$(cmd)`; a command that may end in a `# comment` gets a newline before `)` so the comment
/// cannot swallow it.
fn subst(cmd: &str) -> String {
    if cmd.contains('#') {
        format!("$({cmd}\n)")
    } else {
        format!("$({cmd})")
    }
}
