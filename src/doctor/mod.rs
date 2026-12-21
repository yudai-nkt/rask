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
            return vec![Diagnostic {
                severity: Severity::Warning,
                code: "rask::hooks_outside_git",
                message: "rask.kdl declares hooks, but this is not a git repository, so they \
                          cannot be installed"
                    .into(),
                span: None,
                label: String::new(),
                related: Vec::new(),
                help: None,
                url: Some(Page::CliHooks.url()),
                src: None,
            }];
        }
        Err(_) => return Vec::new(),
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
            ShimState::Leftover => out.push(Diagnostic {
                severity: Severity::Warning,
                code: "rask::hook_leftover",
                message: format!(
                    "`{}` was installed by rask but rask.kdl has no `hook {name}`",
                    path.display()
                ),
                span: None,
                label: String::new(),
                related: Vec::new(),
                help: Some("delete the file".into()),
                url: Some(Page::CliHooks.url()),
                src: None,
            }),
        }
    }
    out
}
