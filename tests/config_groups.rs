use rask::config::parse_str;

fn err(src: &str) -> rask::diagnostic::Diagnostic {
    parse_str(src, "rask.kdl").unwrap_err().remove(0)
}

fn ok(src: &str) -> rask::config::Config {
    parse_str(src, "rask.kdl").unwrap()
}

const FMT: &str = r#"group fmt desc="formatters" {
  task rust desc="format Rust" { flag check; run "cargo fmt" { opt "--check" if=check } }
  task sh { run "shfmt" }
}
"#;

fn first_call(cfg: &rask::config::Config, task: &str) -> String {
    cfg.task(task).unwrap().calls().next().unwrap().task.clone()
}

#[test]
fn parses_group_tasks() {
    let cfg = ok(FMT);
    let rust = cfg.task("fmt.rust").unwrap();
    assert_eq!(rust.group.as_deref(), Some("fmt"));
    assert_eq!(rust.full_name(), "fmt.rust");
    assert_eq!(rust.cli_name(), "fmt rust");
    assert_eq!(
        cfg.group("fmt").unwrap().desc.as_deref(),
        Some("formatters")
    );
    assert_eq!(cfg.tasks_in(Some("fmt")).len(), 2);
    assert_eq!(cfg.tasks_in(None).len(), 0);
    assert!(cfg.task("rust").is_none());
}

#[test]
fn calls_group_task_from_root() {
    let cfg = ok(&format!("{FMT}task check {{ call fmt.rust check=#true }}"));
    assert_eq!(first_call(&cfg, "check"), "fmt.rust");
}

#[test]
fn calls_sibling_by_short_name() {
    let cfg = ok("group g { task a { run \"x\" }\n task b { call a } }");
    assert_eq!(first_call(&cfg, "g.b"), "g.a");
}

// Review Focus 1
#[test]
fn short_name_in_group_prefers_sibling_over_root() {
    let cfg = ok(
        "task lint { run \"root\" }\ngroup g { task lint { run \"g\" }\n task b { call lint } }",
    );
    assert_eq!(first_call(&cfg, "g.b"), "g.lint");
    assert_eq!(cfg.task("lint").unwrap().group, None);
}

#[test]
fn hook_calls_group_task_with_props() {
    ok(&format!(
        "{FMT}hook pre-commit {{ call fmt.rust check=#true }}"
    ));
    assert!(
        err(&format!(
            "{FMT}hook pre-commit {{ call fmt.rust nope=#true }}"
        ))
        .message
        .contains("task `fmt.rust` has no flag or option `nope`")
    );
}

// Review Focus 2
#[test]
fn reports_cycle_with_full_names() {
    let m = err("group g { task a { call b }\n task b { call a } }").message;
    assert!(
        m.contains("task `g.a` calls itself: g.a → g.b → g.a"),
        "{m}"
    );
}

#[test]
fn rejects_errors() {
    let cases: Vec<(String, &str)> = vec![
        ("group g { }".into(), "group `g` has no tasks"),
        (
            "group g { run \"x\" }".into(),
            "unknown node `run` in group; expected `task`",
        ),
        (
            "group g { group h { task a { run \"x\" } } }".into(),
            "groups cannot be nested",
        ),
        (
            "task a.b { run \"x\" }".into(),
            "task names cannot contain `.`",
        ),
        (
            "group a.b { task c { run \"x\" } }".into(),
            "group names cannot contain `.`",
        ),
        (
            "group g { task a.b { run \"x\" } }".into(),
            "task names cannot contain `.`",
        ),
        (
            "task g { run \"x\" }\ngroup g { task a { run \"x\" } }".into(),
            "`g` is defined more than once",
        ),
        (
            "group g { task a { run \"x\" } }\ntask g { run \"x\" }".into(),
            "`g` is defined more than once",
        ),
        (
            "group g { task a { run \"x\" } }\ngroup g { task b { run \"x\" } }".into(),
            "`g` is defined more than once",
        ),
        (
            "group g { task a { run \"x\" }\n task a { run \"y\" } }".into(),
            "task `g.a` is defined more than once",
        ),
        (
            format!("{FMT}task c {{ call fmt }}"),
            "`fmt` is a group; call one of its tasks, e.g. `call fmt.rust`",
        ),
        (
            format!("{FMT}task c {{ call fmt sh }}"),
            "`fmt` is a group; call one of its tasks, e.g. `call fmt.sh`",
        ),
        (
            format!("{FMT}hook pre-commit {{ call fmt }}"),
            "`fmt` is a group; call one of its tasks, e.g. `call fmt.rust`",
        ),
        (
            format!("{FMT}task c {{ call fmt.nope }}"),
            "task `c` calls unknown task `fmt.nope`",
        ),
        (
            format!("{FMT}task c {{ call a.b.c }}"),
            "`a.b.c` is not a task name; write `task` or `group.task`",
        ),
        (
            format!("{FMT}task c {{ call .x }}"),
            "`.x` is not a task name; write `task` or `group.task`",
        ),
        (
            "group g { task a { run \"x\" }\n task b { call g.a } }".into(),
            "inside group `g`, write `call a`",
        ),
        (
            "group h { task z { run \"x\" } }\ngroup g { task b { call h.z } }".into(),
            "a task in group `g` can only call tasks in `g`",
        ),
        (
            "task lint { run \"x\" }\ngroup g { task b { call lint } }".into(),
            "task `g.b` calls unknown task `lint` (a task in group `g` can only call tasks in `g`)",
        ),
        (
            "task lint { run \"x\" }\ntask lint { run \"y\" }".into(),
            "task `lint` is defined more than once",
        ),
    ];
    for (src, want) in cases {
        let m = err(&src).message;
        assert!(m.contains(want), "{src}\n→ {m}");
    }
}

#[test]
fn empty_task_error_uses_full_name() {
    let m = err("group fmt { task a { flag f } }").message;
    assert!(m.contains("task `fmt.a` has no `run` or `call`"), "{m}");
}

#[test]
fn full_name_of_missing_sibling_is_unknown() {
    let m = err("group fmt { task a { run \"x\" }\n task b { call fmt.nope } }").message;
    assert!(
        m.contains("task `fmt.b` calls unknown task `fmt.nope`"),
        "{m}"
    );
}
