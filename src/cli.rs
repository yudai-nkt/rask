//! Command-line entry point: global options, built-in commands, and running tasks.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

use crate::config::{self, Config, Task};
use crate::invocation::{self, UsageError};
use crate::{exec, hooks, interactive, listing, render};

/// Names that `rask <name>` resolves to a built-in command rather than a task.
pub const BUILTINS: &[&str] = &["hooks", "hook"];

/// What the binary knows about its surroundings.
pub struct Env {
    pub cwd: PathBuf,
    /// stdin and stderr are both terminals.
    pub interactive: bool,
}

#[derive(Parser)]
#[command(
    name = "rask",
    version,
    about = "A task runner configured in KDL",
    after_help = "Built-in commands:\n  hooks install [--force]  Install git hook shims for hooks in rask.kdl\n  hook run <name>          Run a hook (used by the shims)"
)]
struct Cli {
    /// Treat the next word as a task name even if it matches a built-in command
    #[arg(long)]
    task: bool,
    /// Print the commands a task would run instead of running them
    #[arg(long)]
    dry_run: bool,
    /// Never prompt; with no task, print the task list as JSON to stderr
    #[arg(long)]
    no_interactive: bool,
    /// Task (or built-in command) and its arguments
    #[arg(
        trailing_var_arg = true,
        allow_hyphen_values = true,
        value_name = "TASK"
    )]
    rest: Vec<String>,
}

/// Built-in commands, parsed from the words after the global options.
#[derive(Parser)]
#[command(name = "rask", no_binary_name = true)]
struct Builtin {
    #[command(subcommand)]
    command: BuiltinCommand,
}

#[derive(Subcommand)]
enum BuiltinCommand {
    /// Manage git hook shims
    Hooks {
        #[command(subcommand)]
        command: HooksCommand,
    },
    /// Run a hook defined in rask.kdl
    Hook {
        #[command(subcommand)]
        command: HookCommand,
    },
}

#[derive(Subcommand)]
enum HooksCommand {
    /// Install a shim in .git/hooks for every hook in rask.kdl
    Install {
        /// Overwrite hooks that were not installed by rask
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum HookCommand {
    /// Run the named hook
    Run {
        name: String,
        /// Arguments git passes to the hook (accepted and ignored)
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
        git_args: Vec<String>,
    },
}

/// Runs rask with `args` (excluding the program name) and returns the process exit code.
pub fn main_with(args: Vec<String>, env: &Env) -> i32 {
    let cli = match Cli::try_parse_from(std::iter::once("rask".to_string()).chain(args)) {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return e.exit_code();
        }
    };
    let Some(path) = config::discover(&env.cwd) else {
        eprintln!("rask: no rask.kdl found in this directory or any parent");
        return 2;
    };
    let config = match config::load(&path) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("{:?}", miette::Report::new(e));
            return 2;
        }
    };
    let root = path.parent().unwrap_or(Path::new(".")).to_path_buf();

    let Some((name, task_args)) = cli.rest.split_first() else {
        if cli.no_interactive || !env.interactive {
            let json = serde_json::to_string_pretty(&listing::listing(&config)).expect("JSON");
            eprintln!("{json}");
            return 2;
        }
        let mut prompter = interactive::TerminalPrompter;
        let picked = match interactive::choose_task(&config, &mut prompter) {
            Ok(i) => &config.tasks[i],
            Err(e) => return prompt_failed(e),
        };
        let provided =
            match interactive::fill_inputs(picked, Default::default(), false, &mut prompter) {
                Ok(provided) => provided,
                Err(e) => return prompt_failed(e),
            };
        return execute(picked, provided, &root, cli.dry_run);
    };
    if !cli.task && BUILTINS.contains(&name.as_str()) {
        if config.task(name).is_some() {
            eprintln!(
                "rask: `{name}` is both a task and a built-in command; running the built-in (use `rask --task {name}` for the task)"
            );
        }
        return run_builtin(&config, &root, &cli.rest);
    }
    let interactive = env.interactive && !cli.no_interactive;
    run_task(&config, &root, name, task_args, cli.dry_run, interactive)
}

fn run_builtin(config: &Config, root: &Path, words: &[String]) -> i32 {
    let builtin = match Builtin::try_parse_from(words) {
        Ok(builtin) => builtin,
        Err(e) => {
            let _ = e.print();
            return e.exit_code();
        }
    };
    let result = match builtin.command {
        BuiltinCommand::Hooks {
            command: HooksCommand::Install { force },
        } => hooks::install(config, root, force).map(|paths| {
            for path in paths {
                eprintln!("rask: installed {}", path.display());
            }
            0
        }),
        BuiltinCommand::Hook {
            command: HookCommand::Run { name, .. },
        } => hooks::run_hook(config, root, &name),
    };
    result.unwrap_or_else(|e| {
        eprintln!("rask: {e}");
        2
    })
}

fn run_task(
    config: &Config,
    root: &Path,
    name: &str,
    args: &[String],
    dry_run: bool,
    interactive: bool,
) -> i32 {
    let Some(task) = config.task(name) else {
        eprintln!("rask: unknown task `{name}`");
        return 2;
    };
    let mut provided = match invocation::parse_args(task, args) {
        Ok(provided) => provided,
        Err(UsageError::Cli(e)) => {
            if let Some(hint) = misplaced_global(&e, name, args) {
                eprintln!("rask: {hint}");
                return 2;
            }
            let _ = e.print();
            return e.exit_code();
        }
        Err(e) => {
            eprintln!("rask: {e}");
            return 2;
        }
    };
    if interactive && !invocation::missing_required(task, &provided).is_empty() {
        let mut prompter = interactive::TerminalPrompter;
        provided = match interactive::fill_inputs(task, provided, true, &mut prompter) {
            Ok(provided) => provided,
            Err(e) => return prompt_failed(e),
        };
    }
    execute(task, provided, root, dry_run)
}

/// Resolves defaults, then prints (`--dry-run`) or runs the task's commands.
fn execute(task: &Task, provided: invocation::Provided, root: &Path, dry_run: bool) -> i32 {
    let values = match invocation::resolve(task, provided) {
        Ok(values) => values,
        Err(e) => {
            eprintln!("rask: {e}");
            return 2;
        }
    };
    let cmds = render::render(task, &values);
    if dry_run {
        for cmd in &cmds {
            println!("{cmd}");
        }
        return 0;
    }
    match exec::run_sequence(&cmds, root) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("rask: cannot run `sh`: {e}");
            2
        }
    }
}

/// Esc / Ctrl-C ends rask quietly with 130; other prompt failures are reported.
fn prompt_failed(e: interactive::PromptError) -> i32 {
    match e {
        interactive::PromptError::Cancelled => 130,
        interactive::PromptError::Io(msg) => {
            eprintln!("rask: {msg}");
            2
        }
    }
}

/// Global options that change how a task runs, and so are easy to type after the task name.
const TASK_GLOBALS: &[&str] = &["--dry-run", "--no-interactive", "--task"];

/// When a task rejects an argument that is one of rask's own global options (the task has no
/// input by that name, or clap would have accepted it), explain that it goes before the task.
fn misplaced_global(error: &clap::Error, task: &str, args: &[String]) -> Option<String> {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    if error.kind() != ErrorKind::UnknownArgument {
        return None;
    }
    let Some(ContextValue::String(arg)) = error.get(ContextKind::InvalidArg) else {
        return None;
    };
    let option = arg.split('=').next().unwrap_or(arg);
    if !TASK_GLOBALS.contains(&option) {
        return None;
    }
    let rest: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| a != arg)
        .collect();
    let suggestion = std::iter::once(format!("rask {option} {task}"))
        .chain(rest.iter().map(|a| a.to_string()))
        .collect::<Vec<_>>()
        .join(" ");
    Some(format!(
        "`{option}` is a rask option and must come before the task name: {suggestion}"
    ))
}
