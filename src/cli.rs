//! Command-line entry point: global options, built-in commands, and running tasks.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};

use crate::config::{self, Config, Group, Task};
use crate::invocation::{self, UsageError};
use crate::{diagnostic, doctor, exec, hooks, interactive, listing, render};

/// Names that `rask <name>` resolves to a built-in command rather than a task
/// (`help` is clap's automatic help subcommand).
pub const BUILTINS: &[&str] = &["hook", "help", "doctor"];

/// Whether diagnostics on stderr should be colored.
pub fn stderr_color() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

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
    args_conflicts_with_subcommands = true,
    override_usage = "rask [OPTIONS] <TASK> [ARGS]...\n       rask [OPTIONS] --task <TASK> [ARGS]...\n       rask <COMMAND>"
)]
struct Cli {
    /// Print the commands a task would run instead of running them
    #[arg(long)]
    dry_run: bool,
    /// Never prompt; with no task, print the task list as JSON to stderr
    #[arg(long)]
    no_interactive: bool,
    /// Run TASK (with its arguments) even if its name matches a built-in command (`hook`, `help`, `doctor`); put it last
    #[arg(long, value_name = "TASK", num_args = 1.., allow_hyphen_values = true)]
    task: Option<Vec<String>>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Install and run git hooks defined in rask.kdl
    Hook {
        #[command(subcommand)]
        command: HookCommand,
    },
    /// Check rask.kdl and its environment for problems
    Doctor,
    /// A task from rask.kdl and its arguments
    #[command(external_subcommand)]
    Task(Vec<String>),
}

#[derive(Subcommand)]
enum HookCommand {
    /// Install a shim in .git/hooks for every hook in rask.kdl
    Install {
        /// Overwrite hooks that were not installed by rask
        #[arg(long)]
        force: bool,
    },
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
    // Parsed before reading rask.kdl, so `--help` and built-in help work without a config.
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
    if let Some(Command::Doctor) = cli.command {
        let root = path.parent().unwrap_or(Path::new("."));
        return doctor::run(&path, root);
    }
    let config = match config::load(&path) {
        Ok(config) => config,
        Err(diags) => {
            let color = stderr_color();
            for (i, d) in diags.iter().enumerate() {
                if i > 0 {
                    eprintln!();
                }
                eprint!("{}", diagnostic::render(d, color));
            }
            return 2;
        }
    };
    let root = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let interactive = env.interactive && !cli.no_interactive;

    let words = match (cli.task, cli.command) {
        (Some(words), _) | (None, Some(Command::Task(words))) => words,
        (None, Some(Command::Doctor)) => unreachable!("handled before loading the config"),
        (None, Some(Command::Hook { command })) => {
            warn_if_shadowed(&config, "hook");
            return report(match command {
                HookCommand::Install { force } => {
                    hooks::install(&config, &root, force).map(|paths| {
                        for path in paths {
                            eprintln!("rask: installed {}", path.display());
                        }
                        0
                    })
                }
                HookCommand::Run { name, .. } => hooks::run_hook(&config, &root, &name),
            });
        }
        (None, None) => {
            let all: Vec<&Task> = config.tasks.iter().collect();
            return choose(&config, &root, &all, cli.dry_run, interactive);
        }
    };
    let (first, rest) = words.split_first().expect("clap requires a task name");
    if let Some(group) = config.group(first) {
        return run_in_group(&config, &root, group, rest, cli.dry_run, interactive);
    }
    let Some(task) = config.task(first).filter(|t| t.group.is_none()) else {
        eprintln!("rask: unknown task `{first}`");
        return 2;
    };
    run_task(&config, &root, task, rest, cli.dry_run, interactive)
}

/// `rask <group> ...`: a task of the group, the group's help, or (alone) a choice among its
/// tasks, the same way `rask` alone offers every task.
fn run_in_group(
    config: &Config,
    root: &Path,
    group: &Group,
    words: &[String],
    dry_run: bool,
    interactive: bool,
) -> i32 {
    let members = config.tasks_in(Some(&group.name));
    let Some((name, args)) = words.split_first() else {
        return choose(config, root, &members, dry_run, interactive);
    };
    if name == "-h" || name == "--help" {
        print!("{}", group_help(group, &members));
        return 0;
    }
    let option = name.split('=').next().unwrap_or(name);
    if TASK_GLOBALS.contains(&option) {
        eprintln!("rask: {}", global_hint(option, name, &group.name, words));
        return 2;
    }
    match members.iter().find(|t| &t.name == name) {
        Some(task) => run_task(config, root, task, args, dry_run, interactive),
        None => {
            let names: Vec<&str> = members.iter().map(|t| t.name.as_str()).collect();
            eprintln!(
                "rask: group `{}` has no task `{name}`; its tasks: {}",
                group.name,
                names.join(", ")
            );
            2
        }
    }
}

fn group_help(group: &Group, members: &[&Task]) -> String {
    let mut text = String::new();
    if let Some(desc) = &group.desc {
        text.push_str(&format!("{desc}\n\n"));
    }
    text.push_str(&format!(
        "Usage: rask {} <TASK> [ARGS]...\n\nTasks:\n",
        group.name
    ));
    let width = members.iter().map(|t| t.name.len()).max().unwrap_or(0);
    for task in members {
        let line = match &task.desc {
            Some(desc) => format!("  {:width$}  {desc}", task.name),
            None => format!("  {}", task.name),
        };
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// No task named: the JSON listing of `tasks` for non-interactive callers, otherwise a picker.
fn choose(config: &Config, root: &Path, tasks: &[&Task], dry_run: bool, interactive: bool) -> i32 {
    if !interactive {
        let json = serde_json::to_string_pretty(&listing::listing(tasks)).expect("JSON");
        eprintln!("{json}");
        return 2;
    }
    let mut prompter = interactive::TerminalPrompter;
    let picked = match interactive::choose_task(tasks, &mut prompter) {
        Ok(i) => tasks[i],
        Err(e) => return prompt_failed(e),
    };
    match interactive::fill_inputs(picked, Default::default(), false, &mut prompter) {
        Ok(provided) => execute(config, picked, provided, root, dry_run),
        Err(e) => prompt_failed(e),
    }
}

fn warn_if_shadowed(config: &Config, builtin: &str) {
    if config.task(builtin).is_some() {
        eprintln!(
            "rask: `{builtin}` is both a task and a built-in command; running the built-in (use `rask --task {builtin}` for the task)"
        );
    } else if config.group(builtin).is_some() {
        eprintln!(
            "rask: `{builtin}` is both a group and a built-in command; running the built-in (use `rask --task {builtin} <task>` for the group)"
        );
    }
}

fn report(result: Result<i32, hooks::HookError>) -> i32 {
    result.unwrap_or_else(|e| {
        eprintln!("rask: {e}");
        2
    })
}

fn run_task(
    config: &Config,
    root: &Path,
    task: &Task,
    args: &[String],
    dry_run: bool,
    interactive: bool,
) -> i32 {
    let mut provided = match invocation::parse_args(task, args) {
        Ok(provided) => provided,
        Err(UsageError::Cli(e)) => {
            if let Some(hint) = misplaced_global(&e, &task.cli_name(), args) {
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
    execute(config, task, provided, root, dry_run)
}

/// Resolves defaults, then prints (`--dry-run`) or runs the task's commands.
fn execute(
    config: &Config,
    task: &Task,
    provided: invocation::Provided,
    root: &Path,
    dry_run: bool,
) -> i32 {
    let plan = match invocation::resolve(task, provided)
        .and_then(|values| render::plan(config, task, &values))
    {
        Ok(plan) => plan,
        Err(e) => {
            eprintln!("rask: {e}");
            return 2;
        }
    };
    if dry_run {
        for line in render::dry_run(&plan) {
            println!("{line}");
        }
        return 0;
    }
    match exec::run_plan(&plan, root) {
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
    Some(global_hint(option, arg, task, args))
}

/// The hint for global `option` (written as `arg`) found among `words` after `target` (a task's
/// CLI name or a group name): the same command with the option moved before the target.
fn global_hint(option: &str, arg: &str, target: &str, words: &[String]) -> String {
    let first = target.split(' ').next().unwrap_or(target);
    // `--task` forces a name that matches a built-in; it takes the rest, so it comes last.
    let forced = if BUILTINS.contains(&first) {
        "--task "
    } else {
        ""
    };
    let suggestion = std::iter::once(format!("rask {option} {forced}{target}"))
        .chain(words.iter().filter(|w| *w != arg).cloned())
        .collect::<Vec<_>>()
        .join(" ");
    format!("`{option}` is a rask option and must come before the task name: {suggestion}")
}
