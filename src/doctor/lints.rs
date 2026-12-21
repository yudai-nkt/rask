//! Checks that need only the parsed config: unused inputs, shadowed built-ins, and hook
//! entries and globs that would fail when the hook runs.

use miette::{NamedSource, SourceSpan};

use crate::cli::BUILTINS;
use crate::config::{Analysis, Cond, EnvValue, Input, InputKind, PieceValue, Step, Task};
use crate::diagnostic::{Diagnostic, Page, Severity};
use crate::invocation;

/// Every problem that parsing accepts in the analyzed config. `changed` globs are checked in
/// every hook, including those dropped from `analysis.config` for other errors.
pub fn lint(analysis: &Analysis) -> Vec<Diagnostic> {
    let src = &analysis.src;
    let mut out = Vec::new();
    for (glob, span) in &analysis.changed_globs {
        if let Err(e) = globset::Glob::new(glob) {
            out.push(
                Diagnostic::at(
                    Severity::Error,
                    Page::Hook,
                    "rask::invalid_glob",
                    format!("invalid glob `{glob}`"),
                    *span,
                    src,
                )
                .label(e.kind().to_string()),
            );
        }
    }
    let Some(config) = &analysis.config else {
        return out;
    };
    for task in &config.tasks {
        for input in &task.inputs {
            if !is_used(task, input) {
                out.push(unused_input(input, src));
            }
        }
        if task.group.is_none() && BUILTINS.contains(&task.name.as_str()) {
            out.push(shadowed(Page::Task, "task", &task.name, task.span, src));
        }
    }
    for group in &config.groups {
        if BUILTINS.contains(&group.name.as_str()) {
            out.push(shadowed(Page::Group, "group", &group.name, group.span, src));
        }
    }
    for hook in &config.hooks {
        for entry in &hook.tasks {
            let Some(task) = config.task(&entry.task) else {
                continue;
            };
            if let Err(e) =
                invocation::from_call(task, entry).and_then(|p| invocation::resolve(task, p))
            {
                out.push(
                    Diagnostic::at(
                        Severity::Error,
                        Page::Hook,
                        "rask::call_value",
                        format!("hook `{}` cannot run `{}`", hook.name, task.cli_name()),
                        entry.span,
                        src,
                    )
                    .label(e.to_string()),
                );
            }
        }
    }
    out
}

/// Whether an `opt`, `pos` or `env` of `task` refers to `input`, by `(var)` or `if=`/`unless=`.
fn is_used(task: &Task, input: &Input) -> bool {
    let name = input.name.as_str();
    let cond = |c: &Option<Cond>| c.as_ref().is_some_and(|c| c.flag == name);
    task.envs
        .iter()
        .any(|e| cond(&e.cond) || matches!(&e.value, EnvValue::Var(v) if v == name))
        || task.steps.iter().any(|s| match s {
            Step::Run(run) => run.pieces.iter().any(|p| {
                cond(&p.cond)
                    || p.values
                        .iter()
                        .any(|v| matches!(v, PieceValue::Var(v) if v == name))
            }),
            Step::Call(_) => false,
        })
}

fn unused_input(input: &Input, src: &NamedSource<String>) -> Diagnostic {
    let name = &input.name;
    // A flag is never a value, and `if=`/`unless=` only name flags.
    let how = if input.kind == InputKind::Flag {
        format!("if={name} or unless={name}")
    } else {
        format!("(var){name}")
    };
    Diagnostic::at(
        Severity::Warning,
        Page::Inputs,
        "rask::unused_input",
        format!("`{name}` is declared but never used"),
        input.span,
        src,
    )
    .label("never used")
    .help(format!("refer to it with {how}, or remove it"))
}

fn shadowed(
    page: Page,
    kind: &str,
    name: &str,
    span: SourceSpan,
    src: &NamedSource<String>,
) -> Diagnostic {
    Diagnostic::at(
        Severity::Warning,
        page,
        "rask::shadowed_builtin",
        format!("{kind} `{name}` is shadowed by a built-in command"),
        span,
        src,
    )
    .label("hidden by the built-in command")
    .help(format!("run it with `rask --task {name}`"))
}
