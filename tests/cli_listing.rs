mod common;
use common::{SPEC_EXAMPLE, project, rask};
use predicates::prelude::*;

#[test]
fn lists_tasks_as_json_on_stderr() {
    let p = project(SPEC_EXAMPLE);
    let out = rask(p.path())
        .assert()
        .code(2)
        .stdout("")
        .get_output()
        .stderr
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let fmt = &v["tasks"][1];
    assert_eq!(fmt["name"], "fmt");
    assert_eq!(fmt["invocation"], "rask fmt");
    assert_eq!(
        fmt["inputs"][0],
        serde_json::json!({"kind":"flag","name":"write","cli":"--write","type":null,"required":false,"default":false,"variadic":false,"choices":[],"desc":"overwrite files"})
    );
    assert_eq!(
        fmt["inputs"][2]["choices"],
        serde_json::json!(["check", "fix"])
    );
    assert_eq!(
        fmt["inputs"][3],
        serde_json::json!({"kind":"arg","name":"paths","cli":"<paths>...","type":"string","required":false,"default":["src/"],"variadic":true,"choices":[],"desc":"files to format"})
    );
}

#[test]
fn no_interactive_flag_lists_too() {
    let p = project(SPEC_EXAMPLE);
    rask(p.path())
        .arg("--no-interactive")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"tasks\""));
}

#[test]
fn missing_required_non_tty_errors_without_prompting() {
    let p = project("task b { arg target string; run \"echo built\" }");
    rask(p.path())
        .arg("b")
        .timeout(std::time::Duration::from_secs(5))
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "rask: missing required input: target",
        ));
}
