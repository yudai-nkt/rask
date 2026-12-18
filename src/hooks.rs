//! Git hooks: installing shims that call back into rask, and running hooks.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::Config;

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
    Ok(if path.is_absolute() { path } else { root.join(path) })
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
