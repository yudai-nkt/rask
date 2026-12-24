mod common;
use common::{project, rask};
use predicates::prelude::*;

#[test]
fn runs_task() {
    let p = project("task hello { run \"echo hello\" }");
    rask(p.path())
        .arg("hello")
        .assert()
        .success()
        .stdout("hello\n");
}

#[test]
fn runs_in_config_dir_from_subdirectory() {
    let p = project("task where { run #\"basename \"$PWD\"\"# }");
    let sub = p.path().join("a/b");
    std::fs::create_dir_all(&sub).unwrap();
    let name = p.path().file_name().unwrap().to_str().unwrap().to_string();
    rask(&sub)
        .arg("where")
        .assert()
        .success()
        .stdout(format!("{name}\n"));
}

#[test]
fn dry_run_prints_without_executing() {
    let p = project("task t { flag w; run \"touch marker\" { arg \"--w\" if=w } }");
    rask(p.path())
        .args(["--dry-run", "t", "--w"])
        .assert()
        .success()
        .stdout("touch marker --w\n");
    assert!(!p.path().join("marker").exists());
}

#[test]
fn stops_at_first_failing_run_and_passes_exit_code() {
    let p = project("task t {\n run \"exit 3\"\n run \"touch after\"\n}");
    rask(p.path()).arg("t").assert().code(3);
    assert!(!p.path().join("after").exists());
}

#[test]
fn multiline_run_is_fail_fast() {
    let p = project("task t {\n run \"\"\"\n  false\n  touch after\n  \"\"\"\n}");
    rask(p.path()).arg("t").assert().failure();
    assert!(!p.path().join("after").exists());
}

#[test]
fn unknown_task_exits_2() {
    let p = project("task a { run \"true\" }");
    rask(p.path())
        .arg("nope")
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "rask: unknown task or group `nope`",
        ));
}

#[test]
fn usage_error_exits_2() {
    let p = project("task a { run \"true\" }");
    rask(p.path())
        .args(["a", "--zz"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--zz"));
}

#[test]
fn task_help_lists_inputs() {
    let p = project(common::SPEC_EXAMPLE);
    rask(p.path())
        .args(["fmt", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("--write").and(predicate::str::contains("overwrite files")),
        );
}

#[test]
fn config_error_exits_2() {
    let p = project("task a { opt o bool; run \"true\" }");
    rask(p.path())
        .arg("a")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unknown type `bool`"));
}

#[test]
fn config_errors_are_all_printed() {
    let p = project("task a { opt o bool; run \"true\" }\ntask b { nope }");
    rask(p.path()).arg("a").assert().code(2).stderr(
        predicate::str::contains("unknown type `bool`")
            .and(predicate::str::contains("unknown node `nope` in task")),
    );
}

#[test]
fn missing_config_exits_2() {
    let d = tempfile::tempdir().unwrap();
    rask(d.path())
        .arg("a")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no rask.kdl found"));
}
