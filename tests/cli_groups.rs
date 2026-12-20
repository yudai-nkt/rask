mod common;
use common::{git_project, project, rask};
use predicates::prelude::*;

const KDL: &str = r#"group fmt desc="formatters" {
  task rust desc="format Rust" { flag check; run "echo rust" { opt "--check" if=check } }
  task sh { run "echo sh" }
}
task check { call fmt.rust check=#true }
hook pre-commit parallel=#true { call fmt.sh }
"#;

fn listing(args: &[&str]) -> serde_json::Value {
    let p = project(KDL);
    let out = rask(p.path())
        .args(args)
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();
    serde_json::from_slice(&out).unwrap()
}

fn names(v: &serde_json::Value) -> Vec<String> {
    v["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn runs_group_task() {
    let p = project(KDL);
    rask(p.path())
        .args(["fmt", "rust", "--check"])
        .assert()
        .success()
        .stdout("rust --check\n");
}

#[test]
fn dry_run_group_task() {
    let p = project(KDL);
    rask(p.path())
        .args(["--dry-run", "fmt", "rust", "--check"])
        .assert()
        .success()
        .stdout("echo rust --check\n");
}

#[test]
fn dry_run_call_comment_uses_cli_words() {
    let p = project(KDL);
    rask(p.path())
        .args(["--dry-run", "check"])
        .assert()
        .success()
        .stdout(predicate::str::contains("# fmt rust --check\n"));
}

#[test]
fn group_alone_lists_its_tasks_as_json() {
    let v = listing(&["fmt"]);
    assert_eq!(names(&v), ["fmt rust", "fmt sh"]);
    assert_eq!(v["tasks"][0]["invocation"], "rask fmt rust");
}

#[test]
fn root_listing_includes_group_tasks() {
    let v = listing(&[]);
    assert_eq!(names(&v), ["fmt rust", "fmt sh", "check"]);
}

#[test]
fn group_help_lists_tasks() {
    let p = project(KDL);
    rask(p.path())
        .args(["fmt", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("formatters")
                .and(predicate::str::contains("rust"))
                .and(predicate::str::contains("format Rust"))
                .and(predicate::str::contains("sh")),
        );
}

#[test]
fn unknown_task_in_group() {
    let p = project(KDL);
    rask(p.path())
        .args(["fmt", "nope"])
        .assert()
        .code(2)
        .stderr("rask: group `fmt` has no task `nope`; its tasks: rust, sh\n");
}

#[test]
fn dotted_name_is_not_a_cli_name() {
    let p = project(KDL);
    rask(p.path())
        .args(["fmt.rust"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unknown task `fmt.rust`"));
}

#[test]
fn group_task_name_alone_is_unknown() {
    let p = project(KDL);
    rask(p.path())
        .args(["rust"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unknown task `rust`"));
}

const HOOK_GROUP: &str = "group hook { task x { run \"echo x\" } }";

#[test]
fn group_named_like_builtin_warns() {
    let p = git_project(HOOK_GROUP);
    rask(p.path())
        .args(["hook", "install"])
        .assert()
        .stderr(predicate::str::contains(
            "`hook` is both a group and a built-in command",
        ));
}

// Review Focus 3
#[test]
fn forced_group_task_runs() {
    let p = project(HOOK_GROUP);
    rask(p.path())
        .args(["--task", "hook", "x"])
        .assert()
        .success()
        .stdout("x\n");
}

#[test]
fn listing_forces_builtin_named_group() {
    let p = project(HOOK_GROUP);
    let out = rask(p.path()).assert().code(2).get_output().stderr.clone();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["tasks"][0]["invocation"], "rask --task hook x");
}

// Review Focus 5
#[test]
fn misplaced_global_after_group_task() {
    let p = project(KDL);
    rask(p.path())
        .args(["fmt", "rust", "--dry-run"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("rask --dry-run fmt rust"));
}

#[test]
fn group_task_help_shows_cli_name() {
    let p = project(KDL);
    rask(p.path())
        .args(["fmt", "rust", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("rask fmt rust"));
}

// Review Focus 4
#[test]
fn parallel_hook_captures_group_task_output() {
    let p = git_project(KDL);
    rask(p.path())
        .args(["hook", "run", "pre-commit"])
        .assert()
        .success()
        .stdout(predicate::str::contains("==> fmt sh\nsh\n"));
}

#[test]
fn misplaced_global_after_group_name() {
    let p = project(KDL);
    rask(p.path())
        .args(["fmt", "--dry-run", "rust", "--check"])
        .assert()
        .code(2)
        .stderr("rask: `--dry-run` is a rask option and must come before the task name: rask --dry-run fmt rust --check\n");
    rask(p.path())
        .args(["fmt", "--dry-run"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "before the task name: rask --dry-run fmt\n",
        ));
}

#[test]
fn misplaced_global_keeps_task_for_builtin_named_group() {
    let p = project(HOOK_GROUP);
    rask(p.path())
        .args(["--task", "hook", "x", "--dry-run"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "before the task name: rask --dry-run --task hook x\n",
        ));
}

#[test]
fn misplaced_global_keeps_task_for_builtin_named_task() {
    let p = project("task hook { arg p string default=\"d\"; run \"echo\" { pos (var)p } }");
    rask(p.path())
        .args(["--task", "hook", "--dry-run", "hi"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "before the task name: rask --dry-run --task hook hi\n",
        ));
}
