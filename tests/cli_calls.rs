mod common;
use common::{project, rask};

#[test]
fn dry_run_expands_calls() {
    let p = project(
        r#"task fmt { flag check; run "cargo fmt" { opt "--check" if=check } }
task pin { env T default=(cmd)"gh auth token"; run "pinact run" }
task check { env CI "1"; task fmt check=#true; task pin; run "echo done" }"#,
    );
    rask(p.path())
        .args(["--dry-run", "check"])
        .assert()
        .success()
        .stdout(
            "export CI=1\n# fmt --check\ncargo fmt --check\n# pin\n(\nexport T=\"${T:-$(gh auth token)}\"\npinact run\n)\necho done\n",
        );
}

#[test]
fn dry_run_call_env_does_not_leak() {
    let p = project(
        r##"task inner { env A "in"; run "true" }
task outer { task inner; run #"printf %s "${A-unset}""# }"##,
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
