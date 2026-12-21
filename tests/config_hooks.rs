mod common;
use rask::config::{CallValue, discover, parse_str};

fn err(src: &str) -> rask::diagnostic::Diagnostic {
    parse_str(src, "rask.kdl").unwrap_err().remove(0)
}

#[test]
fn parses_spec_hook() {
    let cfg = common::fixture();
    let h = cfg.hook("pre-commit").unwrap();
    assert!(h.parallel);
    assert_eq!(h.changed.as_deref(), Some("**/*.{js,jsx,ts,tsx}"));
    assert_eq!(h.tasks[0].task, "lint");
    assert_eq!(h.tasks[1].args, vec!["src/"]);
    assert_eq!(
        h.tasks[1].props,
        vec![
            ("write".into(), CallValue::Bool(true)),
            ("config".into(), CallValue::Text("oxfmt.json".into()))
        ]
    );
}

#[test]
fn parallel_defaults_to_false() {
    assert!(
        !parse_str("task a { run \"x\" }\nhook pre-push { call a }", "rask.kdl")
            .unwrap()
            .hooks[0]
            .parallel
    );
}
#[test]
fn rejects_unknown_hook_task() {
    assert!(
        err("hook pre-commit { call nope }")
            .message
            .contains("hook `pre-commit` refers to unknown task `nope`")
    );
}
#[test]
fn rejects_unknown_hook_prop() {
    assert!(
        err("task a { run \"x\" }\nhook pre-commit { call a zz=#true }")
            .message
            .contains("task `a` has no flag or option `zz`")
    );
}
#[test]
fn rejects_non_bool_flag_prop() {
    assert!(
        err("task a { flag w; run \"x\" }\nhook pre-commit { call a w=\"yes\" }")
            .message
            .contains("flag `w` takes #true or #false")
    );
}
#[test]
fn rejects_changed_outside_pre_commit() {
    assert!(
        err("task a { run \"x\" }\nhook pre-push { call a; changed \"*\" }")
            .message
            .contains("`changed` is only supported in `pre-commit`")
    );
}

#[test]
fn discovers_config_upward() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("rask.kdl"), "").unwrap();
    let sub = dir.path().join("a/b");
    std::fs::create_dir_all(&sub).unwrap();
    assert_eq!(discover(&sub).unwrap(), dir.path().join("rask.kdl"));
}

#[test]
fn discover_returns_none_without_config() {
    let dir = tempfile::tempdir().unwrap();
    assert!(discover(dir.path()).is_none());
}

#[test]
fn rejects_unknown_git_hook_name() {
    assert!(
        err("task a { run \"x\" }\nhook pre_commit { call a }")
            .message
            .contains("unknown git hook `pre_commit`")
    );
}
