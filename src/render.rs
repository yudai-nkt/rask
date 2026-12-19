//! Building the shell command line for each `run` of a task.

use crate::config::{EnvValue, PieceValue, Task};
use crate::invocation::{Value, Values};

/// One command string per `run`: the base as written, then each included `opt`/`pos` value
/// shell-quoted, in written order.
pub fn render(task: &Task, values: &Values) -> Vec<String> {
    task.runs
        .iter()
        .map(|run| {
            let mut line = run.base.clone();
            for piece in &run.pieces {
                if let Some(flag) = &piece.cond
                    && values.get(flag) != Some(&Value::Flag(true))
                {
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
        })
        .collect()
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
/// `if=` flag is not set, or whose `(var)` input is `#null`, is dropped.
pub fn render_env(task: &Task, values: &Values) -> Vec<EnvLine> {
    task.envs
        .iter()
        .filter(|env| {
            env.cond
                .as_ref()
                .is_none_or(|flag| values.get(flag) == Some(&Value::Flag(true)))
        })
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
