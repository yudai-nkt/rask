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
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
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
