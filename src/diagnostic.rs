//! Problems found in `rask.kdl` (and around it), and how they are shown.

use std::fmt;
use std::io::IsTerminal;

use miette::{
    GraphicalReportHandler, GraphicalTheme, LabeledSpan, NamedSource, SourceCode, SourceSpan,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A page of the rask documentation that a diagnostic links to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The configuration overview: top-level nodes and KDL syntax.
    Overview,
    Task,
    Inputs,
    Run,
    Env,
    Call,
    Group,
    Hook,
    /// The `rask hook` commands on the CLI page.
    CliHooks,
}

const DOCS: &str = "https://yudai-nkt.github.io/rask/";

impl Page {
    pub fn url(self) -> String {
        let path = match self {
            Page::Overview => "config/",
            Page::Task => "config/task/",
            Page::Inputs => "config/inputs/",
            Page::Run => "config/run/",
            Page::Env => "config/env/",
            Page::Call => "config/call/",
            Page::Group => "config/group/",
            Page::Hook => "config/hook/",
            Page::CliHooks => "cli/#git-hooks",
        };
        format!("{DOCS}{path}")
    }
}

/// One problem, with where it is and where to read more.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    /// `rask::duplicate`, `rask::unknown_input`, ...
    pub code: &'static str,
    pub message: String,
    /// The primary location; `None` for problems outside `rask.kdl`, named in the message.
    pub span: Option<SourceSpan>,
    /// Text of the primary label.
    pub label: String,
    /// Other places that explain the problem (e.g. `first defined here`).
    pub related: Vec<(SourceSpan, String)>,
    pub help: Option<String>,
    pub url: Option<String>,
    pub src: Option<NamedSource<String>>,
}

impl Diagnostic {
    /// A problem at `span` in `src`, linking to `page`.
    pub fn at(
        severity: Severity,
        page: Page,
        code: &'static str,
        message: impl Into<String>,
        span: SourceSpan,
        src: &NamedSource<String>,
    ) -> Self {
        Diagnostic {
            severity,
            code,
            message: message.into(),
            span: Some(span),
            label: String::new(),
            related: Vec::new(),
            help: None,
            url: Some(page.url()),
            src: Some(src.clone()),
        }
    }

    /// A problem outside `rask.kdl`, linking to `page`; the message names where it is.
    pub fn spanless(
        severity: Severity,
        page: Page,
        code: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Diagnostic {
            severity,
            code,
            message: message.into(),
            span: None,
            label: String::new(),
            related: Vec::new(),
            help: None,
            url: Some(page.url()),
            src: None,
        }
    }

    /// Sets the text of the primary label.
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = text.into();
        self
    }

    /// Adds a secondary label.
    pub fn related(mut self, span: SourceSpan, text: impl Into<String>) -> Self {
        self.related.push((span, text.into()));
        self
    }

    pub fn help(mut self, text: impl Into<String>) -> Self {
        self.help = Some(text.into());
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Diagnostic {}

impl miette::Diagnostic for Diagnostic {
    fn code<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        Some(Box::new(self.code))
    }

    fn severity(&self) -> Option<miette::Severity> {
        Some(match self.severity {
            Severity::Error => miette::Severity::Error,
            Severity::Warning => miette::Severity::Warning,
        })
    }

    fn help<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        self.help
            .as_ref()
            .map(|h| Box::new(h) as Box<dyn fmt::Display>)
    }

    fn url<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        self.url
            .as_ref()
            .map(|u| Box::new(u) as Box<dyn fmt::Display>)
    }

    fn source_code(&self) -> Option<&dyn SourceCode> {
        self.src.as_ref().map(|s| s as &dyn SourceCode)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        let primary = self.span.map(|span| {
            let text = (!self.label.is_empty()).then(|| self.label.clone());
            LabeledSpan::new_primary_with_span(text, span)
        });
        let related = self
            .related
            .iter()
            .map(|(span, text)| LabeledSpan::new_with_span(Some(text.clone()), *span));
        let labels: Vec<LabeledSpan> = primary.into_iter().chain(related).collect();
        (!labels.is_empty()).then(|| Box::new(labels.into_iter()) as Box<dyn Iterator<Item = _>>)
    }
}

/// Orders diagnostics for display: errors before warnings, each in source order, and those
/// without a location last.
pub fn sort(diags: &mut [Diagnostic]) {
    diags.sort_by_key(|d| {
        (
            d.severity != Severity::Error,
            d.span.is_none(),
            d.span.map(|s| s.offset()),
        )
    });
}

/// The diagnostic as miette's graphical report, with ANSI colors only if `color`.
/// The docs URL is printed as text so it can be copied from any terminal.
pub fn render(d: &Diagnostic, color: bool) -> String {
    let theme = if color {
        GraphicalTheme::unicode()
    } else {
        GraphicalTheme::unicode_nocolor()
    };
    let mut out = String::new();
    GraphicalReportHandler::new_themed(theme)
        .with_links(false)
        // Wrapping splits paths and words such as `pre-push` across lines.
        .with_wrap_lines(false)
        .render_report(&mut out, d)
        .expect("writing to a String does not fail");
    out
}

/// Whether diagnostics on stderr should be colored.
pub fn stderr_color() -> bool {
    use_color(
        std::io::stderr().is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    )
}

/// Whether to color output to a terminal (or not), given the value of `NO_COLOR`.
fn use_color(terminal: bool, no_color: Option<&std::ffi::OsStr>) -> bool {
    // no-color.org: an empty `NO_COLOR` does not disable color.
    terminal && no_color.is_none_or(|v| v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::use_color;
    use std::ffi::OsStr;

    #[test]
    fn no_color_counts_only_when_non_empty() {
        assert!(use_color(true, None));
        assert!(use_color(true, Some(OsStr::new(""))));
        assert!(!use_color(true, Some(OsStr::new("1"))));
        assert!(!use_color(false, None));
    }
}
