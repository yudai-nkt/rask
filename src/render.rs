//! Building the shell command line for each `run` of a task.

use crate::config::{PieceValue, Task};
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
