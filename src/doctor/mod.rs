//! `rask doctor`: checks on a config beyond what parsing rejects.

pub mod lints;

use std::path::Path;

use crate::config;
use crate::diagnostic::{self, Severity};

/// Runs every check on the config at `path` and prints the findings.
/// Returns the exit code: 1 if any error was found, 2 if the file cannot be read at all.
pub fn run(path: &Path) -> i32 {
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
