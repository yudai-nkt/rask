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
