mod common;
use common::{project, rask};
use predicates::prelude::*;

#[test]
fn global_option_after_task_suggests_moving_it() {
    let p = project("task t { flag w; run \"touch ran\" }");
    rask(p.path())
        .args(["t", "--w", "--dry-run"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "rask: `--dry-run` is a rask option and must come before the task name: rask --dry-run t --w",
        ));
    assert!(!p.path().join("ran").exists());
}

#[test]
fn task_input_with_same_name_wins() {
    let p = project("task t { flag dry-run; run \"echo task\" { opt \"--dry\" if=dry-run } }");
    rask(p.path())
        .args(["t", "--dry-run"])
        .assert()
        .success()
        .stdout("task --dry\n");
}

#[test]
fn other_unknown_options_keep_clap_error() {
    let p = project("task t { run \"true\" }");
    rask(p.path()).args(["t", "--zz"]).assert().code(2).stderr(
        predicate::str::contains("--zz").and(predicate::str::contains("rask option").not()),
    );
}
