mod common;
use common::{git_project, rask};
use predicates::prelude::*;

const KDL: &str = "task hooks { run \"echo task-ran\" }\nhook pre-commit { task hooks }";

#[test]
fn builtin_wins_with_warning() {
    let p = git_project(KDL);
    rask(p.path())
        .args(["hooks", "install"])
        .assert()
        .success()
        .stdout(predicate::str::contains("task-ran").not())
        .stderr(predicate::str::contains(
            "is both a task and a built-in command",
        ));
}

#[test]
fn force_task_runs_task() {
    let p = git_project(KDL);
    rask(p.path())
        .args(["--task", "hooks"])
        .assert()
        .success()
        .stdout("task-ran\n");
}

#[test]
fn force_task_passes_following_args_to_task() {
    let p = git_project("task hooks { arg x string; run \"echo\" { pos (var)x } }");
    rask(p.path())
        .args(["--task", "hooks", "install"])
        .assert()
        .success()
        .stdout("install\n");
}

#[test]
fn listing_shows_task_invocation() {
    let p = git_project(KDL);
    let out = rask(p.path()).assert().code(2).get_output().stderr.clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["tasks"][0]["invocation"], "rask --task hooks");
}

#[test]
fn hook_entries_resolve_tasks() {
    let p = git_project(KDL);
    rask(p.path())
        .args(["hook", "run", "pre-commit"])
        .assert()
        .success()
        .stdout("task-ran\n");
}
