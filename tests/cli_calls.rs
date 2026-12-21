mod common;
use common::{project, rask};

#[test]
fn dry_run_expands_calls() {
    let p = project(
        r#"task fmt { flag check; run "cargo fmt" { opt "--check" if=check } }
task pin { env T default=(cmd)"gh auth token"; run "pinact run" }
task check { env CI "1"; call fmt check=#true; call pin; run "echo done" }"#,
    );
    rask(p.path())
        .args(["--dry-run", "check"])
        .assert()
        .success()
        .stdout(
            "export CI=1\n# fmt --check\ncargo fmt --check\n# pin\n(\n[ -n \"${T:-}\" ] || export T=\"$(gh auth token)\"\npinact run\n)\necho done\n",
        );
}

#[test]
fn dry_run_call_env_does_not_leak() {
    let p = project(
        r##"task inner { env A "in"; run "true" }
task outer { call inner; run #"printf %s "${A-unset}""# }"##,
    );
    let out = rask(p.path())
        .args(["--dry-run", "outer"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let script = format!("unset A\n{}", String::from_utf8(out.stdout).unwrap());
    let sh = std::process::Command::new("sh")
        .args(["-c", &script])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(sh.stdout).unwrap(), "unset");
}

fn stdout_of(kdl: &str, args: &[&str]) -> String {
    let p = project(kdl);
    let out = rask(p.path()).args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn runs_steps_in_written_order() {
    assert_eq!(
        stdout_of(
            "task a { run \"echo a\" }\ntask c { run \"echo one\"; call a; run \"echo two\" }",
            &["c"]
        ),
        "one\na\ntwo\n"
    );
}

#[test]
fn runs_task_twice_when_called_twice() {
    assert_eq!(
        stdout_of(
            "task a { run \"echo a\" }\ntask c { call a; call a }",
            &["c"]
        ),
        "a\na\n"
    );
}

#[test]
fn callee_failure_stops_caller() {
    let p = project("task a { run \"exit 3\" }\ntask c { call a; run \"touch after\" }");
    rask(p.path()).arg("c").assert().code(3);
    assert!(!p.path().join("after").exists());
}

#[test]
fn caller_env_reaches_callee() {
    assert_eq!(
        stdout_of(
            r##"task a { run #"printf %s "$A""# }
task c { env A "c"; call a }"##,
            &["c"]
        ),
        "c"
    );
}

#[test]
fn callee_default_sees_caller_value() {
    let p = project(
        r##"task a { env A default=(cmd)"touch ran; echo a"; run #"printf %s "$A""# }
task c { env A "c"; call a }"##,
    );
    let out = rask(p.path()).arg("c").env_remove("A").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "c");
    assert!(!p.path().join("ran").exists());
}

#[test]
fn callee_env_does_not_leak() {
    assert_eq!(
        stdout_of(
            r##"task a { env A "a"; run "true" }
task c { call a; run #"printf %s "${A-unset}""# }"##,
            &["c"]
        ),
        "unset"
    );
}

#[test]
fn callee_uses_its_own_defaults() {
    let kdl = r#"task a { option m string default="d"; run "echo" { pos (var)m } }
task c { call a }
task c2 { call a m="x" }"#;
    assert_eq!(stdout_of(kdl, &["c"]), "d\n");
    assert_eq!(stdout_of(kdl, &["c2"]), "x\n");
}

#[test]
fn calls_task_named_like_builtin() {
    assert_eq!(
        stdout_of("task hook { run \"echo h\" }\ntask c { call hook }", &["c"]),
        "h\n"
    );
}

#[test]
fn dry_run_label_with_newline_stays_a_comment() {
    let p = project(
        "task t { arg p string; run \"echo\" { pos (var)p } }\ntask c { call t \"a\\necho INJECTED\" }",
    );
    let real = rask(p.path()).arg("c").output().unwrap();
    assert!(real.status.success());
    let dry = rask(p.path()).args(["--dry-run", "c"]).output().unwrap();
    let sh = std::process::Command::new("sh")
        .args(["-c", &String::from_utf8(dry.stdout).unwrap()])
        .output()
        .unwrap();
    assert_eq!(sh.stdout, real.stdout);
}
