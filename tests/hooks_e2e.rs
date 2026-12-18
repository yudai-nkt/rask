mod common;
use common::{git_project, rask};

/// Runs an installed hook script the way git does: from the repository root, with `rask` on PATH.
fn run_shim(repo: &std::path::Path, hook: &str, args: &[&str]) -> std::process::Output {
    let bin_dir = assert_cmd::cargo::cargo_bin("rask")
        .parent()
        .unwrap()
        .to_path_buf();
    let path = format!("{}:{}", bin_dir.display(), std::env::var("PATH").unwrap());
    std::process::Command::new(repo.join(".git/hooks").join(hook))
        .args(args)
        .current_dir(repo)
        .env("PATH", path)
        .output()
        .unwrap()
}

#[test]
fn shim_accepts_arguments_git_passes() {
    let p = git_project("task a { run \"touch ran\" }\nhook pre-push { task a }");
    rask(p.path()).args(["hooks", "install"]).assert().success();
    let out = run_shim(
        p.path(),
        "pre-push",
        &["origin", "https://example.com/r.git"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(p.path().join("ran").exists());
}

#[test]
fn hooks_work_when_config_is_in_a_subdirectory() {
    let p = git_project("");
    let web = p.path().join("web");
    std::fs::create_dir_all(web.join("src")).unwrap();
    std::fs::remove_file(p.path().join("rask.kdl")).unwrap();
    std::fs::write(
        web.join("rask.kdl"),
        "task a { run \"touch ran\" }\nhook pre-commit { task a; changed \"src/**/*.ts\" }",
    )
    .unwrap();
    rask(&web).args(["hooks", "install"]).assert().success();
    std::fs::write(web.join("src/a.ts"), "x").unwrap();
    let ok = std::process::Command::new("git")
        .args(["add", "web/src/a.ts"])
        .current_dir(p.path())
        .status()
        .unwrap();
    assert!(ok.success());
    let out = run_shim(p.path(), "pre-commit", &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        web.join("ran").exists(),
        "task did not run: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
