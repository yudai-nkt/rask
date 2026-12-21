//! `rask doctor`: checks on a config beyond what parsing rejects.

pub mod lints;

use std::path::Path;

use miette::NamedSource;

use crate::config::{self, Config};
use crate::diagnostic::{self, Diagnostic, Page, Severity};
use crate::hooks::{self, HookError, ShimState};

const INSTALL_HELP: &str = "run `rask hook install`";

/// Warnings about the git hook files for the hooks in `config`. `hook_names` are all hooks
/// written in `rask.kdl`, including those dropped from `config` for errors: their shims are
/// not reported as leftovers, and they count as declared hooks outside a git repository.
pub fn hook_diagnostics(
    config: &Config,
    hook_names: &[String],
    src: &NamedSource<String>,
    root: &Path,
) -> Vec<Diagnostic> {
    let status = match hooks::install_status(config, root) {
        Ok(status) => status,
        Err(HookError::NotGitRepo) if !hook_names.is_empty() => {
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
        let warn = |code, message: String, label: &str, help: String| {
            let span = config.hook(&name).expect("hook in config").span;
            Diagnostic::at(Severity::Warning, Page::CliHooks, code, message, span, src)
                .label(label)
                .help(help)
        };
        let shown = shown(&path, root);
        match state {
            ShimState::Current => {}
            ShimState::Missing => out.push(warn(
                "rask::hook_not_installed",
                format!("hook `{name}` is not installed"),
                "not installed",
                INSTALL_HELP.into(),
            )),
            ShimState::Outdated => out.push(warn(
                "rask::hook_outdated",
                format!("the installed `{name}` hook is out of date"),
                "out of date",
                INSTALL_HELP.into(),
            )),
            ShimState::Foreign => out.push(warn(
                "rask::hook_foreign",
                format!("`{shown}` was not installed by rask"),
                "another script is installed",
                "run `rask hook install --force` to replace it".into(),
            )),
            ShimState::Leftover if hook_names.contains(&name) => {}
            ShimState::Leftover => out.push(
                Diagnostic::spanless(
                    Severity::Warning,
                    Page::CliHooks,
                    "rask::hook_leftover",
                    format!("`{shown}` was installed by rask but rask.kdl has no `hook {name}`"),
                )
                .help("delete the file"),
            ),
        }
    }
    out
}

/// `path` relative to the project `root` when it is under it (`.git/hooks/pre-push`).
fn shown(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// Runs every check on the config at `path` (in project `root`) and prints the findings.
/// Returns the exit code: 1 if any error was found, 2 if the file cannot be read at all.
pub fn run(path: &Path, root: &Path) -> i32 {
    let color = diagnostic::stderr_color();
    let analysis = match config::load_analysis(path) {
        Ok(analysis) => analysis,
        Err(d) => {
            eprint!("{}", diagnostic::render(&d, color));
            return 2;
        }
    };
    let lints = lints::lint(&analysis);
    let mut diags = analysis.diagnostics;
    diags.extend(lints);
    if let Some(config) = &analysis.config {
        diags.extend(hook_diagnostics(
            config,
            &analysis.hook_names,
            &analysis.src,
            root,
        ));
    }
    diagnostic::sort(&mut diags);
    for (i, d) in diags.iter().enumerate() {
        if i > 0 {
            eprintln!();
        }
        eprint!("{}", diagnostic::render(d, color));
    }
    let count = |severity| diags.iter().filter(|d| d.severity == severity).count();
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let parts: Vec<String> = [(errors, "error"), (warnings, "warning")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, word)| plural(n, word))
        .collect();
    if parts.is_empty() {
        println!("no problems found");
    } else {
        eprintln!("\n{}", parts.join(", "));
    }
    i32::from(errors > 0)
}
