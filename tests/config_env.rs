use rask::config::{
    EnvValue::{Cmd, Literal, Var},
    EnvVar, parse_str,
};

fn err(src: &str) -> rask::diagnostic::Diagnostic {
    parse_str(src, "rask.kdl").unwrap_err().remove(0)
}

fn env(name: &str, default: bool, value: rask::config::EnvValue, cond: Option<&str>) -> EnvVar {
    EnvVar {
        name: name.into(),
        default,
        value,
        cond: cond.map(Into::into),
    }
}

#[test]
fn parses_all_value_kinds() {
    let cfg = parse_str(
        r#"task t {
  option level string default="info"
  flag ci
  env A "x"
  env B (var)level
  env C default=(cmd)"gh auth token"
  env D "1" if=ci
  env E 3
  run "x"
}"#,
        "rask.kdl",
    )
    .unwrap();
    assert_eq!(
        cfg.tasks[0].envs,
        vec![
            env("A", false, Literal("x".into()), None),
            env("B", false, Var("level".into()), None),
            env("C", true, Cmd("gh auth token".into()), None),
            env("D", false, Literal("1".into()), Some("ci")),
            env("E", false, Literal("3".into()), None),
        ]
    );
}

#[test]
fn task_without_env_has_none() {
    let cfg = parse_str("task a { run \"x\" }", "rask.kdl").unwrap();
    assert!(cfg.tasks[0].envs.is_empty());
}

#[test]
fn rejects_env_without_name() {
    assert!(
        err("task a { env; run \"x\" }")
            .message
            .contains("`env` needs a name")
    );
}

#[test]
fn rejects_invalid_name() {
    assert!(
        err("task a { env \"1X\" \"v\"; run \"x\" }")
            .message
            .contains("`1X` is not a valid environment variable name")
    );
    assert!(
        err("task a { env \"A-B\" \"v\"; run \"x\" }")
            .message
            .contains("`A-B` is not a valid environment variable name")
    );
}

#[test]
fn rejects_missing_value() {
    assert!(
        err("task a { env A; run \"x\" }")
            .message
            .contains("`env A` needs a value or `default=`")
    );
}

#[test]
fn rejects_value_and_default() {
    assert!(
        err("task a { env A \"x\" default=\"y\"; run \"x\" }")
            .message
            .contains("`env A` takes a value or `default=`, not both")
    );
}

#[test]
fn rejects_two_values() {
    assert!(
        err("task a { env A \"x\" \"y\"; run \"x\" }")
            .message
            .contains("`env` takes one value")
    );
}

#[test]
fn rejects_unknown_property() {
    assert!(
        err("task a { flag ci; env A \"x\" when=ci; run \"x\" }")
            .message
            .contains("unknown property `when`")
    );
}

#[test]
fn rejects_unknown_annotation() {
    assert!(
        err("task a { env A (sh)\"x\"; run \"x\" }")
            .message
            .contains("unknown annotation `(sh)`; expected `(var)` or `(cmd)`")
    );
}

#[test]
fn rejects_duplicate_name() {
    assert!(
        err("task a { flag ci; env A \"1\"; env A \"2\" if=ci; run \"x\" }")
            .message
            .contains("`env A` is declared more than once")
    );
}

#[test]
fn rejects_undeclared_var_in_env() {
    assert!(
        err("task a { env A (var)nope; run \"x\" }")
            .message
            .contains("`(var)nope` does not refer to a declared option or arg")
    );
}

#[test]
fn rejects_flag_as_env_value() {
    assert!(
        err("task a { flag w; env A (var)w; run \"x\" }")
            .message
            .contains("flag `w` cannot be used as a value; use `if=w` or `unless=w`")
    );
}

#[test]
fn rejects_variadic_var_in_env() {
    assert!(
        err("task a { arg paths string variadic=#true; env P (var)paths; run \"x\" }")
            .message
            .contains("variadic `paths` cannot be used in `env`")
    );
}

#[test]
fn rejects_if_on_non_flag_in_env() {
    assert!(
        err("task a { option c string; env A \"1\" if=c; run \"x\" }")
            .message
            .contains("`if=c` must name a flag")
    );
}

#[test]
fn accepts_input_declared_after_env() {
    let cfg = parse_str(
        "task a { env B (var)level; option level string default=\"info\"; run \"x\" }",
        "rask.kdl",
    )
    .unwrap();
    assert_eq!(cfg.tasks[0].envs[0].value, Var("level".into()));
}

#[test]
fn hints_task_level_for_env_in_run() {
    let e = err("task a { run \"x\" { env A \"1\" } }");
    assert!(e.message.contains("unknown node `env` in `run`"));
    assert_eq!(
        e.help.as_deref(),
        Some("put `env` in the task, before `run`")
    );
}

#[test]
fn unknown_task_node_lists_env() {
    assert!(
        err("task a { nope; run \"x\" }")
            .message
            .contains("expected `flag`, `option`, `arg`, `env`, `run` or `call`")
    );
}

#[test]
fn parses_unless_on_env() {
    let cfg = parse_str(
        "task t { flag ci; env D \"1\" unless=ci; run \"x\" }",
        "rask.kdl",
    )
    .unwrap();
    assert_eq!(
        cfg.task("t").unwrap().envs[0].cond,
        Some(rask::config::Cond {
            flag: "ci".into(),
            negated: true
        })
    );
}

#[test]
fn rejects_unless_naming_non_flag_on_env() {
    let m = err("task t { option o string; env D \"1\" unless=o; run \"x\" }").message;
    assert!(m.contains("`unless=o` must name a flag"), "{m}");
}

#[test]
fn rejects_if_and_unless_together_on_env() {
    let m = err("task t { flag f; env D \"1\" unless=f if=f; run \"x\" }").message;
    assert!(m.contains("use either `if=` or `unless=`, not both"), "{m}");
}
