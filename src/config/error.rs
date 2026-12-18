use miette::{NamedSource, SourceSpan};

/// An error in `rask.kdl`, rendered by miette with the offending source location.
#[derive(Debug, thiserror::Error, miette::Diagnostic)]
#[error("{message}")]
pub struct ConfigError {
    pub message: String,
    #[help]
    pub help: Option<String>,
    #[label("here")]
    pub span: Option<SourceSpan>,
    #[source_code]
    pub src: NamedSource<String>,
}
