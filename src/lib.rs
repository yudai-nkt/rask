//! Internal library of the rask CLI.
//!
//! rask is a binary; this library exists so the integration tests under `tests/` can
//! exercise its parts directly (config parsing, argument resolution, rendering, ...),
//! while `src/main.rs` stays a thin entry point. It is not a stable API; depend on the
//! `rask` binary (crate `rask-cli`) instead.

pub mod cli;
pub mod config;
pub mod diagnostic;
pub mod doctor;
pub mod exec;
pub mod hooks;
pub mod interactive;
pub mod invocation;
pub mod listing;
pub mod render;
