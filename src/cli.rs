//! Command-line entry point: global options, built-in commands, and running tasks.

use std::path::{Path, PathBuf};

use clap::Parser;

use crate::config::{self, Config};
use crate::invocation::{self, UsageError};
use crate::{exec, listing, render};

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
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, value_name = "TASK")]
    rest: Vec<String>,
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
        eprintln!("rask: no task given");
        return 2;
    };
    run_task(&config, &root, name, task_args, cli.dry_run)
}

fn run_task(config: &Config, root: &Path, name: &str, args: &[String], dry_run: bool) -> i32 {
    let Some(task) = config.task(name) else {
        eprintln!("rask: unknown task `{name}`");
        return 2;
    };
    let values = match invocation::parse_args(task, args).and_then(|p| invocation::resolve(task, p)) {
        Ok(values) => values,
        Err(UsageError::Cli(e)) => {
            let _ = e.print();
            return e.exit_code();
        }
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
