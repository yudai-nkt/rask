//! Asking for a task and its inputs in the terminal.
//!
//! Everything goes through [`Prompter`], so the choose/fill logic is testable and the terminal
//! library is confined to [`TerminalPrompter`].

use crate::config::{Config, DefaultValue, Task};
use crate::invocation::{Provided, Value, missing_required};

#[derive(Debug, thiserror::Error)]
pub enum PromptError {
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Io(String),
}

pub trait Prompter {
    /// Index of the chosen option.
    fn select(&mut self, message: &str, options: &[String]) -> Result<usize, PromptError>;
    /// Yes/no, defaulting to no.
    fn confirm(&mut self, message: &str) -> Result<bool, PromptError>;
    /// Free text; `required` rejects an empty answer.
    fn text(
        &mut self,
        message: &str,
        placeholder: Option<&str>,
        required: bool,
    ) -> Result<String, PromptError>;
}

/// Index into `config.tasks` of the task the user picks.
pub fn choose_task(config: &Config, p: &mut dyn Prompter) -> Result<usize, PromptError> {
    let labels: Vec<String> = config
        .tasks
        .iter()
        .map(|t| match &t.desc {
            Some(desc) => format!("{} — {desc}", t.name),
            None => t.name.clone(),
        })
        .collect();
    p.select("Task", &labels)
}

/// Asks for the task's inputs not already in `provided` (with `only_missing`, just the required
/// ones). An empty answer leaves the input out, so its default applies.
pub fn fill_inputs(
    task: &Task,
    mut provided: Provided,
    only_missing: bool,
    p: &mut dyn Prompter,
) -> Result<Provided, PromptError> {
    let wanted = if only_missing {
        missing_required(task, &provided)
    } else {
        Vec::new()
    };
    for input in &task.inputs {
        if provided.contains_key(&input.name) || (only_missing && !wanted.contains(&input.name)) {
            continue;
        }
        let message = match &input.desc {
            Some(desc) => format!("{} ({desc})", input.name),
            None => input.name.clone(),
        };
        let Some(spec) = &input.spec else {
            if p.confirm(&message)? {
                provided.insert(input.name.clone(), Value::Flag(true));
            }
            continue;
        };
        if !spec.choices.is_empty() {
            let mut choices = spec.choices.clone();
            if let DefaultValue::Value(default) = &spec.default
                && let Some(i) = choices.iter().position(|c| c == default)
            {
                let d = choices.remove(i);
                choices.insert(0, d);
            }
            let picked = choices[p.select(&message, &choices)?].clone();
            let value = if spec.variadic {
                Value::Many(vec![picked])
            } else {
                Value::Single(picked)
            };
            provided.insert(input.name.clone(), value);
            continue;
        }
        let placeholder = match &spec.default {
            DefaultValue::Value(v) => Some(v.as_str()),
            DefaultValue::Null | DefaultValue::Required => None,
        };
        let required = spec.default == DefaultValue::Required;
        let answer = p.text(&message, placeholder, required)?;
        if answer.trim().is_empty() {
            continue;
        }
        let value = if spec.variadic {
            let words = shell_words::split(&answer)
                .unwrap_or_else(|_| answer.split_whitespace().map(str::to_string).collect());
            Value::Many(words)
        } else {
            Value::Single(answer)
        };
        provided.insert(input.name.clone(), value);
    }
    Ok(provided)
}

/// Prompts in the terminal with demand.
pub struct TerminalPrompter;

fn prompt_error(e: std::io::Error) -> PromptError {
    if e.kind() == std::io::ErrorKind::Interrupted {
        PromptError::Cancelled
    } else {
        PromptError::Io(e.to_string())
    }
}

impl Prompter for TerminalPrompter {
    fn select(&mut self, message: &str, options: &[String]) -> Result<usize, PromptError> {
        let options = options
            .iter()
            .enumerate()
            .map(|(i, label)| demand::DemandOption::new(i).label(label))
            .collect();
        demand::Select::new(message)
            .options(options)
            .filterable(true)
            .run()
            .map_err(prompt_error)
    }

    fn confirm(&mut self, message: &str) -> Result<bool, PromptError> {
        demand::Confirm::new(message)
            .selected(false)
            .run()
            .map_err(prompt_error)
    }

    fn text(
        &mut self,
        message: &str,
        placeholder: Option<&str>,
        required: bool,
    ) -> Result<String, PromptError> {
        let mut input = demand::Input::new(message);
        if let Some(placeholder) = placeholder {
            input = input.placeholder(placeholder);
        }
        if required {
            input = input.validation(|s| {
                if s.trim().is_empty() {
                    Err("required")
                } else {
                    Ok(())
                }
            });
        }
        input.run().map_err(prompt_error)
    }
}
