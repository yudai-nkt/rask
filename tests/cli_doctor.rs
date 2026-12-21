mod common;
use common::{project, rask};
use predicates::prelude::*;

const UNUSED_OPTION: &str = "task t {\n  option x string default=\"a\"\n  run \"true\"\n}\n";

#[test]
fn clean_config_says_no_problems_on_stdout() {
    let d = project("task t { run \"true\" }\n");
    rask(d.path())
        .arg("doctor")
        .assert()
        .success()
        .stdout("no problems found\n")
        .stderr("");
}

#[test]
fn warnings_only_exit_zero() {
    let d = project(UNUSED_OPTION);
    rask(d.path())
        .arg("doctor")
        .assert()
        .success()
        .stdout("")
        .stderr(
            predicate::str::contains("rask::unused_input")
                .and(predicate::str::contains("1 warning")),
        );
}

#[test]
fn errors_exit_one_and_are_all_listed() {
    let d = project("task a { call nope1 }\ntask b { call nope2 }\n");
    rask(d.path()).arg("doctor").assert().code(1).stderr(
        predicate::str::contains("nope1")
            .and(predicate::str::contains("nope2"))
            .and(predicate::str::contains("2 errors")),
    );
}

#[test]
fn hook_value_error_is_reported_by_doctor_only() {
    let d = project(
        "task ok { run \"true\" }\ntask t {\n  arg a string\n  run \"true\"\n}\nhook pre-commit {\n  call t\n}\n",
    );
    rask(d.path()).arg("ok").assert().success();
    rask(d.path())
        .arg("doctor")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("rask::call_value"));
}

#[test]
fn no_config_exits_two() {
    let d = tempfile::tempdir().unwrap();
    rask(d.path())
        .arg("doctor")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no rask.kdl found"));
}

#[test]
fn piped_output_has_no_ansi() {
    let d = project(UNUSED_OPTION);
    rask(d.path())
        .arg("doctor")
        .assert()
        .success()
        .stderr(predicate::str::contains('\u{1b}').not());
}

#[test]
fn task_named_doctor_runs_with_task_flag() {
    let d = project("task doctor { run \"echo hi\" }\n");
    rask(d.path())
        .arg("doctor")
        .assert()
        .success()
        .stderr(predicate::str::contains("rask::shadowed_builtin"));
    rask(d.path())
        .args(["--task", "doctor"])
        .assert()
        .success()
        .stdout(predicate::str::contains("hi"));
}

#[test]
fn help_lists_doctor() {
    let d = tempfile::tempdir().unwrap();
    rask(d.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Check rask.kdl and its environment for problems",
        ));
}
