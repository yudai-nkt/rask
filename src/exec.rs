//! Running rendered commands with `sh -e -c`.

use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus};

fn shell(cmd: &str, cwd: &Path) -> Command {
    let mut command = Command::new("sh");
    command.arg("-e").arg("-c").arg(cmd).current_dir(cwd);
    command
}

/// Exit code of a finished process; a signal-terminated one reports `128 + signal`.
pub fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// Runs `cmd` with the terminal's stdin/stdout/stderr and returns its exit code.
pub fn run_inherit(cmd: &str, cwd: &Path) -> io::Result<i32> {
    shell(cmd, cwd).status().map(exit_code)
}

/// Runs `cmds` in order, stopping at the first non-zero exit code, which is returned.
pub fn run_sequence(cmds: &[String], cwd: &Path) -> io::Result<i32> {
    for cmd in cmds {
        let code = run_inherit(cmd, cwd)?;
        if code != 0 {
            return Ok(code);
        }
    }
    Ok(0)
}

/// Runs `cmd` with stdout and stderr merged into one captured buffer.
pub fn run_captured(cmd: &str, cwd: &Path) -> io::Result<(i32, Vec<u8>)> {
    let (mut reader, writer) = io::pipe()?;
    let mut child = {
        let mut command = shell(cmd, cwd);
        command
            .stdin(std::process::Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        command.spawn()?
        // `command` (holding the write ends) is dropped here, so the read below sees EOF.
    };
    let mut output = Vec::new();
    io::Read::read_to_end(&mut reader, &mut output)?;
    Ok((exit_code(child.wait()?), output))
}

/// Like [`run_sequence`], capturing the combined output of every command that ran.
pub fn run_sequence_captured(cmds: &[String], cwd: &Path) -> io::Result<(i32, Vec<u8>)> {
    let mut all = Vec::new();
    for cmd in cmds {
        let (code, output) = run_captured(cmd, cwd)?;
        all.extend(output);
        if code != 0 {
            return Ok((code, all));
        }
    }
    Ok((0, all))
}
