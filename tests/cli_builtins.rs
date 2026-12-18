mod common;
use common::rask;
use predicates::prelude::*;

#[test]
fn builtin_help_works_without_config() {
    let d = tempfile::tempdir().unwrap();
    rask(d.path())
        .args(["hooks", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("install"));
}

#[test]
fn top_level_help_lists_builtins_as_commands() {
    let d = tempfile::tempdir().unwrap();
    rask(d.path()).arg("--help").assert().success().stdout(
        predicate::str::contains("Commands:")
            .and(predicate::str::contains("Manage git hook shims"))
            .and(predicate::str::contains("rask [OPTIONS] <TASK> [ARGS]...")),
    );
}
