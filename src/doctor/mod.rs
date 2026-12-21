//! `rask doctor`: checks on a config beyond what parsing rejects.

pub mod lints;

use std::path::Path;

use miette::NamedSource;

use crate::config::Config;
use crate::diagnostic::{Diagnostic, Page, Severity};
use crate::hooks::{self, HookError, ShimState};

const INSTALL_HELP: &str = "run `rask hook install`";

/// Warnings about the git hook files for the hooks in `config`. `hook_names` are all hooks
/// written in `rask.kdl`, including those dropped from `config` for errors, so their shims are
/// not reported as leftovers.
pub fn hook_diagnostics(
    config: &Config,
    hook_names: &[String],
    src: &NamedSource<String>,
    root: &Path,
) -> Vec<Diagnostic> {
    let status = match hooks::install_status(config, root) {
        Ok(status) => status,
        Err(HookError::NotGitRepo) if !config.hooks.is_empty() => {
            return vec![Diagnostic::spanless(
                Severity::Warning,
                Page::CliHooks,
                "rask::hooks_outside_git",
                "rask.kdl declares hooks, but this is not a git repository, so they cannot be \
                 installed",
            )];
        }
        Err(HookError::NotGitRepo) => return Vec::new(),
        Err(e) => {
            return vec![Diagnostic::spanless(
                Severity::Warning,
                Page::CliHooks,
                "rask::hooks_unchecked",
                format!("could not check git hooks: {e}"),
            )];
        }
    };
    let mut out = Vec::new();
    for (name, path, state) in status {
        let warn = |code, message: String, help: String| {
            let span = config.hook(&name).expect("hook in config").span;
            Diagnostic::at(Severity::Warning, Page::CliHooks, code, message, span, src).help(help)
        };
        match state {
            ShimState::Current => {}
            ShimState::Missing => out.push(warn(
                "rask::hook_not_installed",
                format!("hook `{name}` is not installed"),
                INSTALL_HELP.into(),
            )),
            ShimState::Outdated => out.push(warn(
                "rask::hook_outdated",
                format!("the installed `{name}` hook is out of date"),
                INSTALL_HELP.into(),
            )),
            ShimState::Foreign => out.push(warn(
                "rask::hook_foreign",
                format!("`{}` was not installed by rask", path.display()),
                "run `rask hook install --force` to replace it".into(),
            )),
            ShimState::Leftover if hook_names.contains(&name) => {}
            ShimState::Leftover => out.push(
                Diagnostic::spanless(
                    Severity::Warning,
                    Page::CliHooks,
                    "rask::hook_leftover",
                    format!(
                        "`{}` was installed by rask but rask.kdl has no `hook {name}`",
                        path.display()
                    ),
                )
                .help("delete the file"),
            ),
        }
    }
    out
}
