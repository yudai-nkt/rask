mod common;
use common::{git_project, rask};
use predicates::prelude::*;

fn stage(dir: &std::path::Path, file: &str) {
    std::fs::write(dir.join(file), "x").unwrap();
    assert!(
        std::process::Command::new("git")
            .args(["add", file])
            .current_dir(dir)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn changed_skips_when_nothing_matches() {
    let p = git_project(
        "task a { run \"touch ran\" }\nhook pre-commit { call a; changed \"**/*.ts\" }",
    );
    rask(p.path())
        .args(["hook", "run", "pre-commit"])
        .assert()
        .success()
        .stderr(predicate::str::contains("skipping pre-commit"));
    assert!(!p.path().join("ran").exists());
    stage(p.path(), "notes.md");
    rask(p.path())
        .args(["hook", "run", "pre-commit"])
        .assert()
        .success();
    assert!(!p.path().join("ran").exists());
}

#[test]
fn runs_when_staged_file_matches() {
    let p = git_project(
        "task a { run \"touch ran\" }\nhook pre-commit { call a; changed \"**/*.ts\" }",
    );
    stage(p.path(), "x.ts");
    rask(p.path())
        .args(["hook", "run", "pre-commit"])
        .assert()
        .success();
    assert!(p.path().join("ran").exists());
}

#[test]
fn passes_hook_inputs_to_task() {
    let p = git_project(
        "task f { flag w; pos path string; run \"echo f\" { arg \"--w\" if=w; arg (var)path } }\nhook pre-push { call f \"src\" w=#true }",
    );
    rask(p.path())
        .args(["hook", "run", "pre-push"])
        .assert()
        .success()
        .stdout("f --w src\n");
}

#[test]
fn parallel_output_is_grouped_and_failures_do_not_stop_others() {
    let p = git_project(
        r#"
task a { run "echo a1; sleep 0.2; echo a2; exit 1" }
task b { run "echo b1; sleep 0.1; echo b2" }
hook pre-push parallel=#true { call a; call b }
"#,
    );
    let out = rask(p.path())
        .args(["hook", "run", "pre-push"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("==> b\nb1\nb2\n"), "{out}");
    assert!(out.contains("==> a (failed: exit 1)\na1\na2\n"), "{out}");
}

#[test]
fn unknown_hook_exits_2() {
    let p = git_project("task a { run \"true\" }");
    rask(p.path())
        .args(["hook", "run", "nope"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("rask: unknown hook `nope`"));
}

#[test]
fn parallel_hook_tasks_get_their_own_env() {
    let p = git_project(
        r##"
task a {
  env X "a"
  env Y (cmd)"echo warn >&2; echo y"
  run #"echo "a:$X:$Y""#
}
task b {
  env X "b"
  run #"echo "b:$X:${Y-none}""#
}
hook pre-push parallel=#true { call a; call b }
"##,
    );
    let out = rask(p.path())
        .args(["hook", "run", "pre-push"])
        .env_remove("X")
        .env_remove("Y")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("==> a\nwarn\na:a:y\n"), "{out}");
    assert!(out.contains("==> b\nb:b:none\n"), "{out}");
}

#[test]
fn parallel_hook_captures_called_tasks_output() {
    let p = git_project(
        "task a { run \"echo a\" }\ntask b { call a; run \"echo b\" }\ntask x { run \"echo x\" }\nhook pre-push parallel=#true { call b; call x }",
    );
    rask(p.path())
        .args(["hook", "run", "pre-push"])
        .assert()
        .success()
        .stdout(predicate::str::contains("==> b\na\nb\n"));
}
