//! Running rendered commands with `sh -e -c`.

use std::io::{self, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use crate::render::{EnvLine, EnvSource, Plan, PlanStep};

/// Variables a task sets, in the order they were set.
type Vars = Vec<(String, String)>;

fn shell(cmd: &str, cwd: &Path, vars: &Vars) -> Command {
    let mut command = Command::new("sh");
    command
        .arg("-e")
        .arg("-c")
        .arg(cmd)
        .current_dir(cwd)
        .envs(vars.iter().map(|(k, v)| (k, v)));
    command
}

/// Where commands' output, a `(cmd)`'s stderr and rask's own env error go.
enum Output<'a> {
    Inherit,
    Buffer(&'a mut Vec<u8>),
}

/// Evaluates `env` in written order on top of `inherited` (the caller's variables).
/// `Err(code)` when a `(cmd)` failed (already reported).
fn eval_env(
    env: &[EnvLine],
    cwd: &Path,
    inherited: &Vars,
    errors: &mut Output,
) -> io::Result<Result<Vars, i32>> {
    let mut vars: Vars = inherited.clone();
    for line in env {
        if line.default {
            let current = match vars.iter().rev().find(|(k, _)| *k == line.name) {
                Some((_, v)) => !v.is_empty(),
                None => std::env::var_os(&line.name).is_some_and(|v| !v.is_empty()),
            };
            if current {
                continue;
            }
        }
        let value = match &line.source {
            EnvSource::Text(text) => text.clone(),
            EnvSource::Cmd(cmd) => {
                let mut command = shell(cmd, cwd, &vars);
                command.stdout(Stdio::piped());
                // `output()` would default stdin to null and capture stderr; set both explicitly.
                match errors {
                    Output::Inherit => command.stdin(Stdio::inherit()).stderr(Stdio::inherit()),
                    Output::Buffer(_) => command.stdin(Stdio::null()).stderr(Stdio::piped()),
                };
                let output = command.output()?;
                if let Output::Buffer(buf) = errors {
                    buf.extend(&output.stderr);
                }
                let code = exit_code(output.status);
                if code != 0 {
                    let message = format!(
                        "rask: command for env `{}` failed (exit {code})\n",
                        line.name
                    );
                    match errors {
                        Output::Inherit => eprint!("{message}"),
                        Output::Buffer(buf) => buf.extend(message.as_bytes()),
                    }
                    return Ok(Err(code));
                }
                let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                // Like shell `$(...)`: trailing newlines go, a `\r` before them stays.
                while text.ends_with('\n') {
                    text.pop();
                }
                text
            }
        };
        vars.push((line.name.clone(), value));
    }
    Ok(Ok(vars))
}

/// Exit code of a finished process; a signal-terminated one reports `128 + signal`.
pub fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// Runs a plan with the terminal's stdin/stdout/stderr, stopping at the first non-zero exit
/// code, which is returned.
pub fn run_plan(plan: &Plan, cwd: &Path) -> io::Result<i32> {
    run(plan, cwd, &Vars::new(), &mut Output::Inherit)
}

/// Like [`run_plan`], with the stdout and stderr of everything it runs (including calls and
/// rask's own env errors) merged into one captured buffer.
pub fn run_plan_captured(plan: &Plan, cwd: &Path) -> io::Result<(i32, Vec<u8>)> {
    let mut all = Vec::new();
    let code = run(plan, cwd, &Vars::new(), &mut Output::Buffer(&mut all))?;
    Ok((code, all))
}

/// Applies the plan's `env` on top of `inherited`, then runs its steps; a call gets this
/// plan's variables as its own inherited ones, and what it sets stays inside it.
fn run(plan: &Plan, cwd: &Path, inherited: &Vars, out: &mut Output) -> io::Result<i32> {
    let vars = match eval_env(&plan.env, cwd, inherited, out)? {
        Ok(vars) => vars,
        Err(code) => return Ok(code),
    };
    for step in &plan.steps {
        let code = match step {
            PlanStep::Cmd(cmd) => match out {
                Output::Inherit => shell(cmd, cwd, &vars).status().map(exit_code)?,
                Output::Buffer(buf) => {
                    let (code, output) = run_captured(cmd, cwd, &vars)?;
                    buf.write_all(&output)?;
                    code
                }
            },
            PlanStep::Call { plan, .. } => run(plan, cwd, &vars, out)?,
        };
        if code != 0 {
            return Ok(code);
        }
    }
    Ok(0)
}

/// Runs `cmd` with stdout and stderr merged into one captured buffer.
fn run_captured(cmd: &str, cwd: &Path, vars: &Vars) -> io::Result<(i32, Vec<u8>)> {
    let (mut reader, writer) = io::pipe()?;
    let mut child = {
        let mut command = shell(cmd, cwd, vars);
        command
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        command.spawn()?
        // `command` (holding the write ends) is dropped here, so the read below sees EOF.
    };
    let mut output = Vec::new();
    io::Read::read_to_end(&mut reader, &mut output)?;
    Ok((exit_code(child.wait()?), output))
}
