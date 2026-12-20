use rask::config::{Step, parse_str};

fn err(src: &str) -> rask::config::ConfigError {
    parse_str(src, "rask.kdl").unwrap_err()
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
task c { run "one"; task a; task b "v" f=#true; run "two" }"#);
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
    ok("task a { run \"x\" }\ntask c { task a }");
}

#[test]
fn accepts_call_to_task_defined_later() {
    ok("task c { task a }\ntask a { run \"x\" }");
}

#[test]
fn accepts_diamond() {
    ok("task a { task b; task c }\ntask b { task d }\ntask c { task d }\ntask d { run \"x\" }");
}

#[test]
fn rejects_task_without_steps() {
    assert!(
        err("task a { flag f }")
            .message
            .contains("task `a` has no `run` or `task`")
    );
}

#[test]
fn rejects_unknown_called_task() {
    assert!(
        err("task c { task nope }")
            .message
            .contains("task `c` calls unknown task `nope`")
    );
}

#[test]
fn rejects_unknown_input_in_call() {
    assert!(
        err("task b { run \"y\" }\ntask c { task b x=#true }")
            .message
            .contains("task `b` has no flag or option `x`")
    );
}

#[test]
fn rejects_missing_required_arg_in_call() {
    let m = err("task b { arg p string; run \"y\" }\ntask c { task b }").message;
    assert!(m.contains("`task b`"), "{m}");
    assert!(m.contains("missing required input: p"), "{m}");
}

#[test]
fn rejects_bad_value_in_call() {
    assert!(
        err("task b { option n int; run \"y\" }\ntask c { task b n=\"x\" }")
            .message
            .contains("`x` is not an int (for `n`)")
    );
}

#[test]
fn rejects_self_call() {
    assert!(
        err("task a { task a }")
            .message
            .contains("task `a` calls itself: a → a")
    );
}

#[test]
fn rejects_indirect_cycle() {
    assert!(
        err("task a { task b }\ntask b { task c }\ntask c { task a }")
            .message
            .contains("task `a` calls itself: a → b → c → a")
    );
}
