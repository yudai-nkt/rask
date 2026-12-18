//! Git hooks: installing shims that call back into rask, and running hooks.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use std::io::Write;

use crate::config::Config;
use crate::{exec, invocation, render};

const MARKER: &str = "# installed by rask";

#[derive(Debug, thiserror::Error)]
pub enum HookError {
    #[error("not inside a git repository")]
    NotGitRepo,
    #[error("refusing to overwrite {} (not installed by rask); use --force", .0.display())]
    Refused(PathBuf),
    #[error("unknown hook `{0}`")]
    UnknownHook(String),
    #[error("{0}")]
    Io(String),
}

fn shim(name: &str) -> String {
    format!("#!/bin/sh\n{MARKER}\nexec rask hook run {name} \"$@\"\n")
}

/// Path git uses for hook `name`, honoring `core.hooksPath` and worktrees.
fn hook_path(root: &Path, name: &str) -> Result<PathBuf, HookError> {
    let out = Command::new("git")
        .args(["rev-parse", "--git-path", &format!("hooks/{name}")])
        .current_dir(root)
        .output()
        .map_err(|e| HookError::Io(format!("cannot run git: {e}")))?;
    if !out.status.success() {
        return Err(HookError::NotGitRepo);
    }
    let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    Ok(if path.is_absolute() {
        path
    } else {
        root.join(path)
    })
}

/// Writes a shim for every hook in `config`; returns the paths written.
pub fn install(config: &Config, root: &Path, force: bool) -> Result<Vec<PathBuf>, HookError> {
    let io = |e: std::io::Error| HookError::Io(e.to_string());
    let mut targets = Vec::new();
    for hook in &config.hooks {
        let path = hook_path(root, &hook.name)?;
        if let Ok(existing) = std::fs::read_to_string(&path)
            && !force
            && !existing.lines().any(|l| l == MARKER)
        {
            return Err(HookError::Refused(path));
        }
        targets.push((path, shim(&hook.name)));
    }
    let mut written = Vec::new();
    for (path, content) in targets {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        std::fs::write(&path, content).map_err(io)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).map_err(io)?;
        written.push(path);
    }
    Ok(written)
}

/// Whether any staged file matches `glob`.
pub fn staged_matches(root: &Path, glob: &str) -> Result<bool, HookError> {
    let matcher = globset::Glob::new(glob)
        .map_err(|e| HookError::Io(format!("invalid glob `{glob}`: {e}")))?
        .compile_matcher();
    let out = Command::new("git")
        .args(["diff", "--cached", "--name-only"])
        .current_dir(root)
        .output()
        .map_err(|e| HookError::Io(format!("cannot run git: {e}")))?;
    if !out.status.success() {
        return Err(HookError::NotGitRepo);
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|f| matcher.is_match(f)))
}

/// Runs every task of hook `name`; returns 1 if any failed, else 0.
pub fn run_hook(config: &Config, root: &Path, name: &str) -> Result<i32, HookError> {
    let hook = config
        .hook(name)
        .ok_or_else(|| HookError::UnknownHook(name.to_string()))?;
    if let Some(glob) = &hook.changed
        && !staged_matches(root, glob)?
    {
        eprintln!("rask: skipping {name} (no staged files match {glob})");
        return Ok(0);
    }
    // Hook entries were validated against existing tasks when the config was parsed.
    let jobs: Vec<(&str, Result<Vec<String>, String>)> = hook
        .tasks
        .iter()
        .map(|entry| {
            let task = config.task(&entry.task).expect("validated at parse time");
            let cmds = invocation::from_hook(task, entry)
                .and_then(|p| invocation::resolve(task, p))
                .map(|values| render::render(task, &values))
                .map_err(|e| e.to_string());
            (entry.task.as_str(), cmds)
        })
        .collect();

    let mut failed = false;
    if hook.parallel {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            for (task, cmds) in &jobs {
                let tx = tx.clone();
                scope.spawn(move || {
                    let result = match cmds {
                        Ok(cmds) => exec::run_sequence_captured(cmds, root).unwrap_or_else(|e| {
                            (2, format!("rask: cannot run `sh`: {e}\n").into_bytes())
                        }),
                        Err(e) => (2, format!("rask: {task}: {e}\n").into_bytes()),
                    };
                    let _ = tx.send((*task, result));
                });
            }
            drop(tx);
            for (task, (code, output)) in rx {
                failed |= code != 0;
                let mut out = std::io::stdout().lock();
                let header = if code == 0 {
                    format!("==> {task}\n")
                } else {
                    format!("==> {task} (failed: exit {code})\n")
                };
                let _ = out.write_all(header.as_bytes());
                let _ = out.write_all(&output);
                let _ = out.flush();
            }
        });
    } else {
        for (task, cmds) in &jobs {
            let code = match cmds {
                Ok(cmds) => exec::run_sequence(cmds, root).unwrap_or_else(|e| {
                    eprintln!("rask: cannot run `sh`: {e}");
                    2
                }),
                Err(e) => {
                    eprintln!("rask: {task}: {e}");
                    2
                }
            };
            failed |= code != 0;
        }
    }
    Ok(if failed { 1 } else { 0 })
}
