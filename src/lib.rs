//! Internal library of the rask CLI. It is not a stable API; depend on the `rask` binary
//! (crate `rask-cli`) instead.

pub mod cli;
pub mod config;
pub mod exec;
pub mod hooks;
pub mod interactive;
pub mod invocation;
pub mod listing;
pub mod render;
