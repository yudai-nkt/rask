mod common;
use common::{SPEC_EXAMPLE, git_project, rask};
use predicates::prelude::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn installs_shim() {
    let p = git_project(SPEC_EXAMPLE);
    rask(p.path()).args(["hooks", "install"]).assert().success();
    let path = p.path().join(".git/hooks/pre-commit");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "#!/bin/sh\n# installed by rask\nexec rask hook run pre-commit \"$@\"\n"
    );
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o755
    );
}

#[test]
fn refuses_foreign_hook_without_force() {
    let p = git_project(SPEC_EXAMPLE);
    let path = p.path().join(".git/hooks/pre-commit");
    std::fs::write(&path, "#!/bin/sh\necho mine\n").unwrap();
    rask(p.path())
        .args(["hooks", "install"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("refusing to overwrite"));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "#!/bin/sh\necho mine\n"
    );
    rask(p.path())
        .args(["hooks", "install", "--force"])
        .assert()
        .success();
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("# installed by rask")
    );
}

#[test]
fn reinstall_over_own_shim_is_fine() {
    let p = git_project(SPEC_EXAMPLE);
    rask(p.path()).args(["hooks", "install"]).assert().success();
    rask(p.path()).args(["hooks", "install"]).assert().success();
}
