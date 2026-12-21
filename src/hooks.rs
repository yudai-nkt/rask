//! Git hooks: installing shims that call back into rask, and running hooks.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use std::io::Write;

use crate::config::{Config, GIT_HOOKS};
use crate::render::Plan;
use crate::{exec, invocation, render};

/// A hook entry's plan, or why it could not be built.
type Job = Result<Plan, String>;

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

/// The hook script. Git runs hooks from the repository root, so when `rask.kdl` lives in a
/// subdirectory the script first changes into it (`config_dir` is relative to the root).
fn shim(name: &str, config_dir: &Path) -> String {
    let cd = if config_dir.as_os_str().is_empty() {
        String::new()
    } else {
        format!(
            "cd {} || exit 1\n",
            shell_words::quote(&config_dir.to_string_lossy())
        )
    };
    format!("#!/bin/sh\n{MARKER}\n{cd}exec rask hook run {name} \"$@\"\n")
}

/// `root` relative to the top of the git working tree.
fn dir_in_repo(root: &Path) -> Result<PathBuf, HookError> {
    let out = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(root)
        .output()
        .map_err(|e| HookError::Io(format!("cannot run git: {e}")))?;
    if !out.status.success() {
        return Err(HookError::NotGitRepo);
    }
    let top = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let canon = |p: &Path| p.canonicalize().map_err(|e| HookError::Io(e.to_string()));
    Ok(canon(root)?
        .strip_prefix(canon(&top)?)
        .map(Path::to_path_buf)
        .unwrap_or_default())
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

/// Directory git keeps hooks in, honoring `core.hooksPath` and worktrees.
fn hooks_dir(root: &Path) -> Result<PathBuf, HookError> {
    hook_path(root, "").map(|p| p.components().collect())
}

/// Writes a shim for every hook in `config`; returns the paths written.
pub fn install(config: &Config, root: &Path, force: bool) -> Result<Vec<PathBuf>, HookError> {
    let io = |e: std::io::Error| HookError::Io(e.to_string());
    let config_dir = dir_in_repo(root)?;
    let mut targets = Vec::new();
    for hook in &config.hooks {
        let path = hook_path(root, &hook.name)?;
        if let Ok(existing) = std::fs::read_to_string(&path)
            && !force
            && !existing.lines().any(|l| l == MARKER)
        {
            return Err(HookError::Refused(path));
        }
        targets.push((path, shim(&hook.name, &config_dir)));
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

/// How an installed hook file relates to what `install` would write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShimState {
    Missing,
    Current,
    /// Installed by rask, but different from what `install` would write now.
    Outdated,
    /// Not installed by rask.
    Foreign,
    /// Installed by rask for a hook the config no longer declares.
    Leftover,
}

/// The state of each hook's file: every hook in `config`, then every other git hook that has a
/// shim installed by rask.
pub fn install_status(
    config: &Config,
    root: &Path,
) -> Result<Vec<(String, PathBuf, ShimState)>, HookError> {
    let config_dir = dir_in_repo(root)?;
    let mut out = Vec::new();
    for hook in &config.hooks {
        let path = hook_path(root, &hook.name)?;
        let state = match std::fs::read_to_string(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => ShimState::Missing,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => ShimState::Foreign,
            Err(e) => return Err(HookError::Io(format!("{}: {e}", path.display()))),
            Ok(text) if !text.lines().any(|l| l == MARKER) => ShimState::Foreign,
            Ok(text) if text != shim(&hook.name, &config_dir) => ShimState::Outdated,
            Ok(_) => ShimState::Current,
        };
        out.push((hook.name.clone(), path, state));
    }
    let dir = hooks_dir(root)?;
    for name in GIT_HOOKS.iter().filter(|n| config.hook(n).is_none()) {
        let path = dir.join(name);
        match std::fs::read_to_string(&path) {
            // Missing, or not UTF-8 and so not a shim rask wrote.
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData
                ) => {}
            Err(e) => return Err(HookError::Io(format!("{}: {e}", path.display()))),
            Ok(text) if text.lines().any(|l| l == MARKER) => {
                out.push((name.to_string(), path, ShimState::Leftover));
            }
            Ok(_) => {}
        }
    }
    Ok(out)
}

/// Whether any staged file matches `glob`.
pub fn staged_matches(root: &Path, glob: &str) -> Result<bool, HookError> {
    let matcher = globset::Glob::new(glob)
        .map_err(|e| HookError::Io(format!("invalid glob `{glob}`: {e}")))?
        .compile_matcher();
    let out = Command::new("git")
        // `--relative`: paths relative to the config's directory, limited to files under it.
        .args(["diff", "--cached", "--name-only", "--relative"])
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
    let jobs: Vec<(String, Job)> = hook
        .tasks
        .iter()
        .map(|entry| {
            let task = config.task(&entry.task).expect("validated at parse time");
            let job = invocation::from_call(task, entry)
                .and_then(|p| invocation::resolve(task, p))
                .and_then(|values| render::plan(config, task, &values))
                .map_err(|e| e.to_string());
            (task.cli_name(), job)
        })
        .collect();

    let mut failed = false;
    if hook.parallel {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            for (task, job) in &jobs {
                let tx = tx.clone();
                scope.spawn(move || {
                    let result = match job {
                        Ok(plan) => exec::run_plan_captured(plan, root).unwrap_or_else(|e| {
                            (2, format!("rask: cannot run `sh`: {e}\n").into_bytes())
                        }),
                        Err(e) => (2, format!("rask: {task}: {e}\n").into_bytes()),
                    };
                    let _ = tx.send((task.as_str(), result));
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
        for (task, job) in &jobs {
            let code = match job {
                Ok(plan) => exec::run_plan(plan, root).unwrap_or_else(|e| {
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
