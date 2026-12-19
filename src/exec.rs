//! Running rendered commands with `sh -e -c`.

use std::io::{self, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use crate::render::{EnvLine, EnvSource};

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

/// Where a `(cmd)`'s stderr and rask's own env error go.
enum Errors<'a> {
    Inherit,
    Buffer(&'a mut Vec<u8>),
}

/// Evaluates `env` in written order. `Err(code)` when a `(cmd)` failed (already reported).
fn eval_env(env: &[EnvLine], cwd: &Path, mut errors: Errors) -> io::Result<Result<Vars, i32>> {
    let mut vars: Vars = Vec::new();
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
                    Errors::Inherit => command.stdin(Stdio::inherit()).stderr(Stdio::inherit()),
                    Errors::Buffer(_) => command.stdin(Stdio::null()).stderr(Stdio::piped()),
                };
                let output = command.output()?;
                if let Errors::Buffer(buf) = &mut errors {
                    buf.extend(&output.stderr);
                }
                let code = exit_code(output.status);
                if code != 0 {
                    let message = format!(
                        "rask: command for env `{}` failed (exit {code})\n",
                        line.name
                    );
                    match &mut errors {
                        Errors::Inherit => eprint!("{message}"),
                        Errors::Buffer(buf) => buf.extend(message.as_bytes()),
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

/// Evaluates `env`, then runs `cmds` in order with the terminal's stdin/stdout/stderr,
/// stopping at the first non-zero exit code, which is returned.
pub fn run_task(env: &[EnvLine], cmds: &[String], cwd: &Path) -> io::Result<i32> {
    let vars = match eval_env(env, cwd, Errors::Inherit)? {
        Ok(vars) => vars,
        Err(code) => return Ok(code),
    };
    for cmd in cmds {
        let code = shell(cmd, cwd, &vars).status().map(exit_code)?;
        if code != 0 {
            return Ok(code);
        }
    }
    Ok(0)
}

/// Like [`run_task`], with the stdout and stderr of everything it runs (and its own env error)
/// merged into one captured buffer.
pub fn run_task_captured(
    env: &[EnvLine],
    cmds: &[String],
    cwd: &Path,
) -> io::Result<(i32, Vec<u8>)> {
    let mut all = Vec::new();
    let vars = match eval_env(env, cwd, Errors::Buffer(&mut all))? {
        Ok(vars) => vars,
        Err(code) => return Ok((code, all)),
    };
    for cmd in cmds {
        let (code, output) = run_captured(cmd, cwd, &vars)?;
        all.write_all(&output)?;
        if code != 0 {
            return Ok((code, all));
        }
    }
    Ok((0, all))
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
