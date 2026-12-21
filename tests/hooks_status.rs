mod common;
use common::{git_project, project};
use rask::config::analyze;
use rask::doctor::hook_diagnostics;
use rask::hooks::{self, ShimState};

const KDL: &str = "task t { run \"x\" }\nhook pre-commit { call t }\n";

fn config(src: &str) -> rask::config::Analysis {
    let a = analyze(src, "rask.kdl");
    assert!(a.diagnostics.is_empty(), "{:?}", a.diagnostics);
    a
}

#[test]
fn fresh_repo_reports_missing() {
    let p = git_project(KDL);
    let a = config(KDL);
    let s = hooks::install_status(a.config.as_ref().unwrap(), p.path()).unwrap();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].0, "pre-commit");
    assert_eq!(s[0].2, ShimState::Missing);
}

#[test]
fn after_install_is_current() {
    let p = git_project(KDL);
    let c = config(KDL).config.unwrap();
    hooks::install(&c, p.path(), false).unwrap();
    let s = hooks::install_status(&c, p.path()).unwrap();
    assert_eq!(s[0].2, ShimState::Current);
}

#[test]
fn edited_shim_is_outdated() {
    let p = git_project(KDL);
    let c = config(KDL).config.unwrap();
    let path = hooks::install(&c, p.path(), false).unwrap().remove(0);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("echo extra\n");
    std::fs::write(&path, text).unwrap();
    let s = hooks::install_status(&c, p.path()).unwrap();
    assert_eq!(s[0].2, ShimState::Outdated);
}

#[test]
fn foreign_script_is_foreign() {
    let p = git_project(KDL);
    let c = config(KDL).config.unwrap();
    std::fs::write(
        p.path().join(".git/hooks/pre-commit"),
        "#!/bin/sh\necho mine\n",
    )
    .unwrap();
    let s = hooks::install_status(&c, p.path()).unwrap();
    assert_eq!(s[0].2, ShimState::Foreign);
}

#[test]
fn removed_hook_leaves_leftover() {
    let both = "task t { run \"x\" }\nhook pre-commit { call t }\nhook pre-push { call t }\n";
    let p = git_project(both);
    hooks::install(&config(both).config.unwrap(), p.path(), false).unwrap();
    let c = config(KDL).config.unwrap();
    let s = hooks::install_status(&c, p.path()).unwrap();
    assert!(
        s.iter()
            .any(|(n, _, st)| n == "pre-push" && *st == ShimState::Leftover)
    );
    let a = config(KDL);
    let d = hook_diagnostics(a.config.as_ref().unwrap(), &a.hook_names, &a.src, p.path());
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "rask::hook_leftover");
    assert!(d[0].span.is_none());
}

#[test]
fn hook_dropped_for_errors_is_not_leftover() {
    let good = "task t { run \"x\" }\nhook pre-push { call t }\n";
    let p = git_project(good);
    hooks::install(&config(good).config.unwrap(), p.path(), false).unwrap();
    let broken = "task t { run \"x\" }\nhook pre-push { call nope }\n";
    let a = analyze(broken, "rask.kdl");
    assert!(!a.diagnostics.is_empty());
    let d = hook_diagnostics(a.config.as_ref().unwrap(), &a.hook_names, &a.src, p.path());
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn outside_git_with_hooks_is_one_warning() {
    let p = project(KDL);
    let a = config(KDL);
    let d = hook_diagnostics(a.config.as_ref().unwrap(), &a.hook_names, &a.src, p.path());
    let codes: Vec<_> = d.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["rask::hooks_outside_git"]);
}

#[test]
fn outside_git_without_hooks_is_silent() {
    let src = "task t { run \"x\" }\n";
    let p = project(src);
    let a = config(src);
    assert!(
        hook_diagnostics(a.config.as_ref().unwrap(), &a.hook_names, &a.src, p.path()).is_empty()
    );
}

#[test]
fn missing_outdated_and_foreign_are_warnings_on_the_hook() {
    let p = git_project(KDL);
    let a = config(KDL);
    let c = a.config.as_ref().unwrap();
    let d = hook_diagnostics(c, &a.hook_names, &a.src, p.path());
    assert_eq!(d[0].code, "rask::hook_not_installed");
    assert_eq!(d[0].message, "hook `pre-commit` is not installed");
    assert_eq!(d[0].span, Some(c.hooks[0].span));
    assert_eq!(d[0].help.as_deref(), Some("run `rask hook install`"));
    std::fs::write(
        p.path().join(".git/hooks/pre-commit"),
        "#!/bin/sh\necho mine\n",
    )
    .unwrap();
    let d = hook_diagnostics(c, &a.hook_names, &a.src, p.path());
    assert_eq!(d[0].code, "rask::hook_foreign");
    hooks::install(c, p.path(), true).unwrap();
    let path = p.path().join(".git/hooks/pre-commit");
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("echo extra\n");
    std::fs::write(&path, text).unwrap();
    let d = hook_diagnostics(c, &a.hook_names, &a.src, p.path());
    assert_eq!(d[0].code, "rask::hook_outdated");
    assert_eq!(
        d[0].message,
        "the installed `pre-commit` hook is out of date"
    );
}

#[test]
fn unreadable_hook_is_unchecked_not_clean() {
    let p = git_project(KDL);
    let a = config(KDL);
    // A directory where the hook file should be: reading it is an IO error, not "missing".
    std::fs::create_dir(p.path().join(".git/hooks/pre-commit")).unwrap();
    let d = hook_diagnostics(a.config.as_ref().unwrap(), &a.hook_names, &a.src, p.path());
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "rask::hooks_unchecked");
    assert!(d[0].message.starts_with("could not check git hooks: "));
    assert!(d[0].span.is_none());
}

#[test]
fn non_utf8_hook_is_foreign() {
    let p = git_project(KDL);
    let c = config(KDL).config.unwrap();
    std::fs::write(p.path().join(".git/hooks/pre-commit"), [0xff, 0xfe, 0x00]).unwrap();
    let s = hooks::install_status(&c, p.path()).unwrap();
    assert_eq!(s[0].2, ShimState::Foreign);
}

#[test]
fn status_follows_core_hooks_path() {
    let p = git_project(KDL);
    let c = config(KDL).config.unwrap();
    let ok = std::process::Command::new("git")
        .args(["config", "core.hooksPath", "custom-hooks"])
        .current_dir(p.path())
        .status()
        .unwrap();
    assert!(ok.success());
    hooks::install(&c, p.path(), false).unwrap();
    assert!(p.path().join("custom-hooks/pre-commit").exists());
    assert_eq!(
        hooks::install_status(&c, p.path()).unwrap()[0].2,
        ShimState::Current
    );
    // Leftover scan uses the same directory.
    std::fs::write(
        p.path().join("custom-hooks/pre-push"),
        "#!/bin/sh\n# installed by rask\nexec rask hook run pre-push \"$@\"\n",
    )
    .unwrap();
    let s = hooks::install_status(&c, p.path()).unwrap();
    assert!(
        s.iter()
            .any(|(n, _, st)| n == "pre-push" && *st == ShimState::Leftover)
    );
}

#[test]
fn subdirectory_config_shim_is_current_then_outdated() {
    let p = git_project("");
    let sub = p.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("rask.kdl"), KDL).unwrap();
    let c = config(KDL).config.unwrap();
    let path = hooks::install(&c, &sub, false).unwrap().remove(0);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("cd sub || exit 1\n"), "{text}");
    assert_eq!(
        hooks::install_status(&c, &sub).unwrap()[0].2,
        ShimState::Current
    );
    std::fs::write(&path, text.replace("cd sub || exit 1\n", "")).unwrap();
    assert_eq!(
        hooks::install_status(&c, &sub).unwrap()[0].2,
        ShimState::Outdated
    );
}

#[test]
fn outside_git_with_only_broken_hook_still_warns() {
    let src = "task t { run \"x\" }\nhook pre-commit { call nope }\n";
    let p = project(src);
    let a = analyze(src, "rask.kdl");
    assert!(a.config.as_ref().unwrap().hooks.is_empty());
    let d = hook_diagnostics(a.config.as_ref().unwrap(), &a.hook_names, &a.src, p.path());
    let codes: Vec<_> = d.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["rask::hooks_outside_git"]);
}

#[test]
fn hook_warnings_have_labels() {
    let p = git_project(KDL);
    let a = config(KDL);
    let c = a.config.as_ref().unwrap();
    let d = hook_diagnostics(c, &a.hook_names, &a.src, p.path());
    assert_eq!(d[0].label, "not installed");
    let path = p.path().join(".git/hooks/pre-commit");
    std::fs::write(&path, "#!/bin/sh\necho mine\n").unwrap();
    let d = hook_diagnostics(c, &a.hook_names, &a.src, p.path());
    assert_eq!(d[0].label, "another script is installed");
    hooks::install(c, p.path(), true).unwrap();
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("echo extra\n");
    std::fs::write(&path, text).unwrap();
    let d = hook_diagnostics(c, &a.hook_names, &a.src, p.path());
    assert_eq!(d[0].label, "out of date");
}

#[test]
fn unreadable_leftover_candidate_is_unchecked() {
    let p = git_project(KDL);
    let a = config(KDL);
    let c = a.config.as_ref().unwrap();
    hooks::install(c, p.path(), false).unwrap();
    // A directory at a hook name the config does not declare: it cannot be read.
    std::fs::create_dir(p.path().join(".git/hooks/pre-push")).unwrap();
    let d = hook_diagnostics(c, &a.hook_names, &a.src, p.path());
    let codes: Vec<_> = d.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["rask::hooks_unchecked"]);
}

#[test]
fn non_utf8_leftover_candidate_is_skipped() {
    let p = git_project(KDL);
    let a = config(KDL);
    let c = a.config.as_ref().unwrap();
    hooks::install(c, p.path(), false).unwrap();
    std::fs::write(p.path().join(".git/hooks/pre-push"), [0xff, 0xfe, 0x00]).unwrap();
    assert!(hook_diagnostics(c, &a.hook_names, &a.src, p.path()).is_empty());
}
