mod common;
use common::{project, rask};

const PIN: &str = r#"task pin {
  flag check
  env GITHUB_TOKEN default=(cmd)"gh auth token"

  run "pinact run" {
    opt "--check" "--verify-comment" if=check
  }
}"#;

#[test]
fn dry_run_prints_exports_before_commands() {
    let p = project(PIN);
    rask(p.path())
        .args(["--dry-run", "pin", "--check"])
        .assert()
        .success()
        .stdout(
            "export GITHUB_TOKEN=\"${GITHUB_TOKEN:-$(gh auth token)}\"\npinact run --check --verify-comment\n",
        );
}

#[test]
fn dry_run_does_not_run_cmd() {
    let p = project("task t {\n env A (cmd)\"touch marker\"\n run \"true\"\n}");
    rask(p.path()).args(["--dry-run", "t"]).assert().success();
    assert!(!p.path().join("marker").exists());
}

/// A value as a KDL string literal.
fn kdl_string(v: &str) -> String {
    let escaped = v
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

#[test]
fn dry_run_exports_round_trip_through_sh() {
    let values = [
        "info", "a b", "x\"y", "$HOME", "a\\b", "a}b", "a`b", "it's", "end\n",
    ];
    for v in values {
        for form in ["", "default="] {
            let p = project(&format!(
                "task t {{\n env A {form}{}\n run \"true\"\n}}",
                kdl_string(v)
            ));
            let out = rask(p.path()).args(["--dry-run", "t"]).output().unwrap();
            assert!(out.status.success());
            let stdout = String::from_utf8(out.stdout).unwrap();
            let export = stdout.strip_suffix("true\n").unwrap();
            let script = format!("unset A\n{export}printf %s \"$A\"");
            let sh = std::process::Command::new("sh")
                .args(["-c", &script])
                .output()
                .unwrap();
            assert_eq!(
                String::from_utf8(sh.stdout).unwrap(),
                v,
                "value {v:?} with {form:?}: {export}"
            );
        }
    }
}

fn stdout_of(dir: &std::path::Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let mut cmd = rask(dir);
    cmd.args(args).env_remove("A");
    for (k, v) in env {
        cmd.env(k, v);
    }
    String::from_utf8(cmd.assert().success().get_output().stdout.clone()).unwrap()
}

#[test]
fn sets_literal_and_var() {
    let p = project(
        "task t {\n option level string default=\"info\"\n env A \"x\"\n env B (var)level\n run #\"printf '%s %s' \"$A\" \"$B\"\"#\n}",
    );
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "x info");
    assert_eq!(
        stdout_of(p.path(), &["t", "--level", "debug"], &[]),
        "x debug"
    );
}

#[test]
fn env_applies_to_every_run() {
    let p = project(
        "task t {\n env A \"x\"\n run #\"printf '%s' \"$A\"\"#\n run #\"printf '%s' \"$A\"\"#\n}",
    );
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "xx");
}

#[test]
fn overrides_inherited_value() {
    let p = project("task t {\n env A \"x\"\n run #\"printf '%s' \"$A\"\"#\n}");
    assert_eq!(stdout_of(p.path(), &["t"], &[("A", "outer")]), "x");
}

#[test]
fn default_keeps_inherited_value() {
    let p = project("task t {\n env A default=\"x\"\n run #\"printf '%s' \"$A\"\"#\n}");
    assert_eq!(stdout_of(p.path(), &["t"], &[("A", "outer")]), "outer");
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "x");
}

#[test]
fn default_applies_when_inherited_value_is_empty() {
    let p = project("task t {\n env A default=\"x\"\n run #\"printf '%s' \"$A\"\"#\n}");
    assert_eq!(stdout_of(p.path(), &["t"], &[("A", "")]), "x");
}

#[test]
fn default_cmd_runs_only_when_needed() {
    let p = project(
        "task t {\n env A default=(cmd)\"touch ran; echo v\"\n run #\"printf '%s' \"$A\"\"#\n}",
    );
    assert_eq!(stdout_of(p.path(), &["t"], &[("A", "outer")]), "outer");
    assert!(!p.path().join("ran").exists());
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "v");
    assert!(p.path().join("ran").exists());
}

#[test]
fn cmd_strips_only_trailing_newlines() {
    let p = project(
        "task t {\n env A (cmd)#\"printf 'a\\nb\\n\\n'\"#\n run #\"printf '[%s]' \"$A\"\"#\n}",
    );
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "[a\nb]");
}

#[test]
fn cmd_sees_earlier_env() {
    let p = project(
        "task t {\n env A \"1\"\n env B (cmd)#\"echo \"$A$A\"\"#\n run #\"printf '%s' \"$B\"\"#\n}",
    );
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "11");
}

#[test]
fn cmd_runs_in_config_dir() {
    let p =
        project("task t {\n env A (cmd)#\"basename \"$PWD\"\"#\n run #\"printf '%s' \"$A\"\"#\n}");
    let sub = p.path().join("a/b");
    std::fs::create_dir_all(&sub).unwrap();
    let name = p.path().file_name().unwrap().to_str().unwrap().to_string();
    assert_eq!(stdout_of(&sub, &["t"], &[]), name);
}

#[test]
fn failing_cmd_skips_runs_and_names_variable() {
    let p = project("task t {\n env A (cmd)\"exit 4\"\n run \"touch after\"\n}");
    rask(p.path())
        .arg("t")
        .assert()
        .code(4)
        .stderr(predicates::str::contains(
            "rask: command for env `A` failed (exit 4)",
        ));
    assert!(!p.path().join("after").exists());
}

#[test]
fn if_false_does_not_set() {
    let p =
        project("task t {\n flag ci\n env A \"1\" if=ci\n run #\"printf '%s' \"${A-unset}\"\"#\n}");
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "unset");
    assert_eq!(stdout_of(p.path(), &["t", "--ci"], &[]), "1");
}

#[test]
fn cmd_stderr_reaches_terminal() {
    let p =
        project("task t {\n env A (cmd)\"echo 'the real reason' >&2; exit 4\"\n run \"true\"\n}");
    rask(p.path())
        .arg("t")
        .assert()
        .code(4)
        .stderr(predicates::str::contains("the real reason"));
}

#[test]
fn cmd_inherits_stdin() {
    let p = project(
        "task t {\n env A (cmd)#\"read x && echo \"$x\"\"#\n run #\"printf '%s' \"$A\"\"#\n}",
    );
    rask(p.path())
        .arg("t")
        .write_stdin("from-stdin\n")
        .assert()
        .success()
        .stdout("from-stdin");
}

#[test]
fn cmd_keeps_carriage_return() {
    let p =
        project("task t {\n env A (cmd)#\"printf 'a\\r\\n'\"#\n run #\"printf '[%s]' \"$A\"\"#\n}");
    assert_eq!(stdout_of(p.path(), &["t"], &[]), "[a\r]");
}

#[test]
fn dry_run_cmd_with_comment_round_trips() {
    for form in ["", "default="] {
        let p = project(&format!(
            "task t {{\n env A {form}(cmd)\"echo hi # comment\"\n run \"true\"\n}}"
        ));
        let out = rask(p.path()).args(["--dry-run", "t"]).output().unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        let export = stdout.strip_suffix("true\n").unwrap();
        let sh = std::process::Command::new("sh")
            .args(["-c", &format!("unset A\n{export}printf %s \"$A\"")])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(sh.stdout).unwrap(), "hi", "{export}");
    }
}

#[test]
fn dry_run_env_unless() {
    let p = project("task t { flag ci; env CI \"0\" unless=ci; run \"true\" }");
    rask(p.path())
        .args(["--dry-run", "t"])
        .assert()
        .success()
        .stdout("export CI=0\ntrue\n");
    rask(p.path())
        .args(["--dry-run", "t", "--ci"])
        .assert()
        .success()
        .stdout("true\n");
}
