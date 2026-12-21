mod common;
use common::{git_project, project, rask};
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

#[test]
fn mixed_summary_and_errors_come_first() {
    let d = project(
        "task a {\n  option x string default=\"a\"\n  option y string default=\"b\"\n  run \"true\"\n}\ntask b { call nope }\n",
    );
    let out = rask(d.path()).arg("doctor").assert().code(1);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.trim_end().ends_with("1 error, 2 warnings"),
        "{stderr}"
    );
    let error = stderr.find("nope").expect("error listed");
    let warning = stderr.find("rask::unused_input").expect("warning listed");
    assert!(error < warning, "{stderr}");
}

#[test]
fn syntax_error_exits_one_without_lints() {
    let d = project("task t {");
    rask(d.path()).arg("doctor").assert().code(1).stderr(
        predicate::str::contains("rask::syntax")
            .and(predicate::str::contains("1 error"))
            .and(predicate::str::contains("rask::unused_input").not()),
    );
}

#[test]
fn uninstalled_hook_warns_and_exits_zero() {
    let d = git_project("task t { run \"true\" }\nhook pre-commit {\n  call t\n}\n");
    rask(d.path())
        .arg("doctor")
        .assert()
        .success()
        .stderr(predicate::str::contains("rask::hook_not_installed"));
}

#[cfg(unix)]
#[test]
fn unreadable_config_exits_two_like_other_commands() {
    use std::os::unix::fs::PermissionsExt;
    let d = project("task t { run \"true\" }\n");
    let path = d.path().join("rask.kdl");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_to_string(&path).is_ok() {
        return; // running as root: permissions do not apply
    }
    rask(d.path())
        .arg("doctor")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("rask::io"));
    rask(d.path())
        .arg("t")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("rask::io"));
}

#[test]
fn invalid_glob_is_reported_with_other_hook_errors() {
    let d =
        project("task a { run \"true\" }\nhook pre-commit { call a; changed \"a/{b\"; nope }\n");
    rask(d.path()).arg("doctor").assert().code(1).stderr(
        predicate::str::contains("rask::unknown_node")
            .and(predicate::str::contains("rask::invalid_glob"))
            .and(predicate::str::contains("2 errors")),
    );
}

#[test]
fn leftover_hook_path_is_relative_and_unwrapped() {
    let both = "task t { run \"true\" }\nhook pre-commit { call t }\nhook pre-push { call t }\n";
    let d = git_project(both);
    let config = rask::config::parse_str(both, "rask.kdl").unwrap();
    rask::hooks::install(&config, d.path(), false).unwrap();
    std::fs::write(
        d.path().join("rask.kdl"),
        "task t { run \"true\" }\nhook pre-commit { call t }\n",
    )
    .unwrap();
    rask(d.path())
        .arg("doctor")
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "`.git/hooks/pre-push` was installed by rask but rask.kdl has no `hook pre-push`",
        ));
}
