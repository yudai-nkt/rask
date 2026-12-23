//! Asking for a task and its inputs in the terminal.
//!
//! Everything goes through [`Prompter`], so the choose/fill logic is testable and the terminal
//! library is confined to [`TerminalPrompter`].

use std::sync::LazyLock;

use demand::Theme;
use termcolor::{Color, ColorSpec};

use crate::config::{DefaultValue, Task};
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

/// Index into `tasks` of the task the user picks.
pub fn choose_task(tasks: &[&Task], p: &mut dyn Prompter) -> Result<usize, PromptError> {
    let labels: Vec<String> = tasks
        .iter()
        .map(|t| match &t.desc {
            Some(desc) => format!("{} — {desc}", t.cli_name()),
            None => t.cli_name(),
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

/// The prompts' colours, or none when colours are off (as demand's default decides).
static THEME: LazyLock<Theme> = LazyLock::new(|| {
    if console::colors_enabled_stderr() {
        terminal_theme()
    } else {
        Theme::new()
    }
});

/// Colours from the terminal's own 16-colour palette, so the prompts follow its theme.
/// demand's base16 theme does, but for the help line's fixed greys, which become bright
/// black like the other muted text, and the input cursor's white block, which vanishes on a
/// light background; it takes the yellow of the `❯` cursor.
fn terminal_theme() -> Theme {
    let mut muted = ColorSpec::new();
    muted.set_fg(Some(Color::Black)).set_intense(true);
    let mut theme = Theme::base16();
    theme.help_key = muted.clone();
    theme.help_desc = muted.clone();
    theme.help_sep = muted;
    // A block cursor is painted in this style's foreground.
    theme.cursor_style = ColorSpec::new();
    theme.cursor_style.set_fg(Some(Color::Yellow));
    theme
}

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
            .theme(&THEME)
            .run()
            .map_err(prompt_error)
    }

    fn confirm(&mut self, message: &str) -> Result<bool, PromptError> {
        demand::Confirm::new(message)
            .selected(false)
            .theme(&THEME)
            .run()
            .map_err(prompt_error)
    }

    fn text(
        &mut self,
        message: &str,
        placeholder: Option<&str>,
        required: bool,
    ) -> Result<String, PromptError> {
        let mut input = demand::Input::new(message).theme(&THEME);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `spec` uses only the terminal's palette: no RGB or 256-colour index, which
    /// would ignore the terminal's theme.
    fn follows_terminal(spec: &ColorSpec) -> bool {
        [spec.fg(), spec.bg()]
            .into_iter()
            .flatten()
            .all(|c| !matches!(c, Color::Rgb(..) | Color::Ansi256(_)))
    }

    #[test]
    fn the_terminal_theme_uses_only_the_terminals_palette() {
        let t = terminal_theme();
        let specs = [
            ("title", &t.title),
            ("description", &t.description),
            ("cursor", &t.cursor),
            ("selected_option", &t.selected_option),
            ("selected_prefix_fg", &t.selected_prefix_fg),
            ("unselected_option", &t.unselected_option),
            ("unselected_prefix_fg", &t.unselected_prefix_fg),
            ("cursor_style", &t.cursor_style),
            ("input_cursor", &t.input_cursor),
            ("input_placeholder", &t.input_placeholder),
            ("input_prompt", &t.input_prompt),
            ("help_key", &t.help_key),
            ("help_desc", &t.help_desc),
            ("help_sep", &t.help_sep),
            ("focused_button", &t.focused_button),
            ("blurred_button", &t.blurred_button),
            ("error_indicator", &t.error_indicator),
            ("breadcrumb_active", &t.breadcrumb_active),
            ("breadcrumb_clickable", &t.breadcrumb_clickable),
            ("breadcrumb_future", &t.breadcrumb_future),
        ];
        let fixed: Vec<_> = specs
            .iter()
            .filter(|(_, spec)| !follows_terminal(spec))
            .map(|(name, _)| *name)
            .collect();
        assert!(fixed.is_empty(), "fixed colours in {fixed:?}");
    }

    /// White or black is the ground on one kind of theme or the other, so a cursor block in
    /// either vanishes there.
    #[test]
    fn the_input_cursor_shows_on_light_and_dark_themes() {
        let block = terminal_theme().real_cursor_color(None);
        assert!(
            !matches!(block.bg(), None | Some(Color::White | Color::Black)),
            "cursor block {:?}",
            block.bg()
        );
    }
}
