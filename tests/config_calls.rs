use rask::config::{Step, parse_str};

fn err(src: &str) -> rask::diagnostic::Diagnostic {
    parse_str(src, "rask.kdl").unwrap_err().remove(0)
}

fn ok(src: &str) -> rask::config::Config {
    parse_str(src, "rask.kdl").unwrap()
}

fn shape(step: &Step) -> String {
    match step {
        Step::Run(r) => format!("run {}", r.base),
        Step::Call(c) => format!("task {} {:?} {:?}", c.task, c.args, c.props),
    }
}

#[test]
fn parses_calls_in_order() {
    let cfg = ok(r#"task a { run "x" }
task b { flag f; arg p string default="d"; run "y" }
task c { run "one"; call a; call b "v" f=#true; run "two" }"#);
    let shapes: Vec<_> = cfg.task("c").unwrap().steps.iter().map(shape).collect();
    assert_eq!(
        shapes,
        vec![
            "run one",
            "task a [] []",
            r#"task b ["v"] [("f", Bool(true))]"#,
            "run two",
        ]
    );
}

#[test]
fn accepts_task_with_only_calls() {
    ok("task a { run \"x\" }\ntask c { call a }");
}

#[test]
fn accepts_call_to_task_defined_later() {
    ok("task c { call a }\ntask a { run \"x\" }");
}

#[test]
fn accepts_diamond() {
    ok("task a { call b; call c }\ntask b { call d }\ntask c { call d }\ntask d { run \"x\" }");
}

#[test]
fn rejects_task_without_steps() {
    assert!(
        err("task a { flag f }")
            .message
            .contains("task `a` has no `run` or `call`")
    );
}

#[test]
fn rejects_unknown_called_task() {
    assert!(
        err("task c { call nope }")
            .message
            .contains("task `c` calls unknown task `nope`")
    );
}

#[test]
fn rejects_unknown_input_in_call() {
    assert!(
        err("task b { run \"y\" }\ntask c { call b x=#true }")
            .message
            .contains("task `b` has no flag or option `x`")
    );
}

#[test]
fn rejects_missing_required_arg_in_call() {
    let m = err("task b { arg p string; run \"y\" }\ntask c { call b }").message;
    assert!(m.contains("`call b`"), "{m}");
    assert!(m.contains("missing required input: p"), "{m}");
}

#[test]
fn rejects_bad_value_in_call() {
    assert!(
        err("task b { option n int; run \"y\" }\ntask c { call b n=\"x\" }")
            .message
            .contains("`x` is not an int (for `n`)")
    );
}

#[test]
fn rejects_self_call() {
    assert!(
        err("task a { call a }")
            .message
            .contains("task `a` calls itself: a → a")
    );
}

#[test]
fn rejects_indirect_cycle() {
    assert!(
        err("task a { call b }\ntask b { call c }\ntask c { call a }")
            .message
            .contains("task `a` calls itself: a → b → c → a")
    );
}

#[test]
fn rejects_task_node_as_call_in_task() {
    let m = err("task a { run \"x\" }\ntask c { task a }").message;
    assert!(
        m.contains("unknown node `task` in task; to call a task, write `call`"),
        "{m}"
    );
}

#[test]
fn rejects_task_node_as_call_in_hook() {
    let m = err("task a { run \"x\" }\nhook pre-commit { task a }").message;
    assert!(
        m.contains("unknown node `task` in hook; to call a task, write `call`"),
        "{m}"
    );
}

#[test]
fn rejects_call_without_name() {
    assert!(
        err("task c { call }")
            .message
            .contains("`call` needs a task name")
    );
}
