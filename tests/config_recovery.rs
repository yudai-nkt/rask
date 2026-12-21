use rask::config::{analyze, parse_str};

#[test]
fn errors_in_two_tasks_are_both_reported() {
    let errs = parse_str("task a { run 1 }\ntask b { nope }", "rask.kdl").unwrap_err();
    assert_eq!(errs.len(), 2);
}

#[test]
fn two_bad_children_of_one_task_are_both_reported() {
    let errs = parse_str("task t { option o; env 1 \"x\"; run \"y\" }", "rask.kdl").unwrap_err();
    assert_eq!(errs.len(), 2);
}

#[test]
fn broken_input_does_not_cascade_to_var_reference() {
    // `option o` lacks a type; `(var)o` must not also be reported
    let errs = parse_str("task t { option o; run \"x\" { pos (var)o } }", "rask.kdl").unwrap_err();
    assert_eq!(errs.len(), 1);
}

#[test]
fn call_to_broken_task_does_not_report_unknown_task() {
    let errs = parse_str("task a { run 1 }\ntask b { call a }", "rask.kdl").unwrap_err();
    assert_eq!(errs.len(), 1);
}

#[test]
fn task_whose_run_failed_is_not_also_missing_steps() {
    let errs = parse_str("task t { run 1 }", "rask.kdl").unwrap_err();
    assert_eq!(errs.len(), 1);
}

#[test]
fn analysis_keeps_good_tasks() {
    let a = analyze("task good { run \"x\" }\ntask bad { nope }", "rask.kdl");
    let cfg = a.config.unwrap();
    assert!(cfg.task("good").is_some() && cfg.task("bad").is_none());
}

#[test]
fn syntax_errors_are_all_reported_without_a_model() {
    let a = analyze("task a {\ntask b }}", "rask.kdl");
    assert!(a.config.is_none());
    assert!(a.diagnostics.iter().all(|d| d.code == "rask::syntax"));
}

#[test]
fn analysis_drops_what_calls_a_broken_task() {
    let a = analyze(
        "task a { run 1 }\ntask b { call a }\nhook pre-push { call b }\ntask c { run \"x\" }",
        "rask.kdl",
    );
    assert_eq!(a.diagnostics.len(), 1);
    let cfg = a.config.unwrap();
    let names: Vec<String> = cfg.tasks.iter().map(|t| t.full_name()).collect();
    assert_eq!(names, ["c"]);
    assert!(cfg.hooks.is_empty());
}
