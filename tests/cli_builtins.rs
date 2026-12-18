mod common;
use common::rask;
use predicates::prelude::*;

#[test]
fn builtin_help_works_without_config() {
    let d = tempfile::tempdir().unwrap();
    rask(d.path())
        .args(["hook", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("install"));
}

#[test]
fn top_level_help_lists_builtins_as_commands() {
    let d = tempfile::tempdir().unwrap();
    rask(d.path()).arg("--help").assert().success().stdout(
        predicate::str::contains("Commands:")
            .and(predicate::str::contains(
                "Install and run git hooks defined in rask.kdl",
            ))
            .and(predicate::str::contains("rask [OPTIONS] <TASK> [ARGS]...")),
    );
}
