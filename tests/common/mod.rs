#![allow(dead_code)]

use rask::config::{Config, parse_str};

/// The full example from the spec's Configuration section, verbatim.
pub const SPEC_EXAMPLE: &str = r#"task lint desc="run lint command" {
  run "npx oxlint"
}

task fmt desc="format files" {
  flag write desc="overwrite files"
  option config string default=#null desc="path to config file"
  option mode string default="check" desc="run mode" {
    choices check fix
  }
  arg paths string variadic=#true default="src/" desc="files to format"

  run "npx oxfmt" {
    opt "--overwrite" if=write
    opt "--config" (var)config
    pos (var)paths
  }
}

task test desc="run tests" {
  flag release desc="test in release mode"
  flag nocapture desc="show test output"
  arg filter string default=#null desc="test name filter"

  run "cargo test" {
    opt "--release" if=release
    pos (var)filter
    opt "--" "--nocapture" if=nocapture
  }
}

hook pre-commit parallel=#true {
  call lint
  call fmt "src/" write=#true config="oxfmt.json"
  changed "**/*.{js,jsx,ts,tsx}"
}
"#;

pub fn fixture() -> Config {
    parse_str(SPEC_EXAMPLE, "rask.kdl").expect("spec example parses")
}

/// A temp project directory containing `rask.kdl` with the given content.
pub fn project(kdl: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("rask.kdl"), kdl).unwrap();
    dir
}

/// The `rask` binary, run in `dir`.
pub fn rask(dir: &std::path::Path) -> assert_cmd::Command {
    let mut cmd = assert_cmd::Command::cargo_bin("rask").unwrap();
    cmd.current_dir(dir);
    cmd
}

/// Like [`project`], inside a fresh git repository.
pub fn git_project(kdl: &str) -> tempfile::TempDir {
    let dir = project(kdl);
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "test@example.com"],
        &["config", "user.name", "test"],
    ] {
        let ok = std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .status()
            .unwrap();
        assert!(ok.success());
    }
    dir
}
