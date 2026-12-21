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
