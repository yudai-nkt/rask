use rask::config::{analyze, parse_str};
use rask::diagnostic::Diagnostic;

fn errors(src: &str) -> Vec<Diagnostic> {
    parse_str(src, "rask.kdl").unwrap_err()
}

fn codes(errs: &[Diagnostic]) -> Vec<&str> {
    errs.iter().map(|d| d.code).collect()
}

#[test]
fn errors_in_two_tasks_are_both_reported() {
    let errs = errors("task a { run 1 }\ntask b { nope }");
    assert_eq!(codes(&errs), ["rask::missing_value", "rask::unknown_node"]);
    assert!(errs[0].message.contains("`run` needs a command string"));
    assert!(errs[1].message.contains("unknown node `nope`"));
}

#[test]
fn two_bad_children_of_one_task_are_both_reported() {
    let errs = errors("task t { option o; env 1 \"x\"; run \"y\" }");
    assert_eq!(errs.len(), 2);
    assert!(errs[0].message.contains("`option` needs a type"));
    assert!(errs[1].message.contains("`env` needs a name"));
}

#[test]
fn broken_input_does_not_cascade_to_var_reference() {
    // `option o` lacks a type; `(var)o` must not also be reported
    let errs = errors("task t { option o; run \"x\" { pos (var)o } }");
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("`option` needs a type"));
}

#[test]
fn call_to_broken_task_does_not_report_unknown_task() {
    let errs = errors("task a { run 1 }\ntask b { call a }");
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("`run` needs a command string"));
}

#[test]
fn task_whose_run_failed_is_not_also_missing_steps() {
    let errs = errors("task t { run 1 }");
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("`run` needs a command string"));
}

#[test]
fn task_with_only_a_bad_env_is_also_missing_steps() {
    let errs = errors("task t { env 1 \"x\" }");
    assert_eq!(errs.len(), 2);
    assert!(
        errs.iter()
            .any(|d| d.message.contains("`env` needs a name"))
    );
    assert!(
        errs.iter()
            .any(|d| d.message.contains("has no `run` or `call`"))
    );
}

#[test]
fn call_to_task_with_invalid_name_does_not_report_unknown_task() {
    let errs = errors("task \"a.b\" { run \"x\" }\ntask c { call a.b }");
    assert_eq!(codes(&errs), ["rask::invalid_name"]);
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
    assert!(!a.diagnostics.is_empty());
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

#[test]
fn bad_group_member_does_not_hide_its_siblings() {
    let a = analyze(
        "group g {\n task a { run 1 }\n task b { run \"x\" }\n task c { nope }\n}",
        "rask.kdl",
    );
    assert_eq!(
        codes(&a.diagnostics),
        ["rask::missing_value", "rask::unknown_node"]
    );
    let cfg = a.config.unwrap();
    assert!(cfg.group("g").is_some());
    assert!(cfg.task("g.b").is_some() && cfg.task("g.a").is_none());
}

#[test]
fn error_on_group_node_drops_the_group_but_checks_its_tasks() {
    let a = analyze(
        "group g desc=1 {\n task a { run \"x\" }\n task b { run 1 }\n}",
        "rask.kdl",
    );
    assert_eq!(
        codes(&a.diagnostics),
        ["rask::invalid_value", "rask::missing_value"]
    );
    assert!(a.diagnostics[0].message.contains("`desc` must be a string"));
    let cfg = a.config.unwrap();
    assert!(cfg.group("g").is_none() && cfg.task("g.a").is_none());
}

#[test]
fn bad_hook_children_are_all_reported() {
    let errs = errors("task t { run \"x\" }\nhook pre-push {\n changed \"*.rs\"\n call nope\n}");
    assert_eq!(errs.len(), 2);
    assert!(
        errs[0]
            .message
            .contains("`changed` is only supported in `pre-commit`")
    );
    assert!(errs[1].message.contains("unknown task `nope`"));
}

#[test]
fn duplicate_task_is_still_checked() {
    let errs = errors("task a { run \"x\" }\ntask a { call nope }\ntask b { run 1 }");
    assert_eq!(
        codes(&errs),
        [
            "rask::duplicate",
            "rask::unknown_task",
            "rask::missing_value"
        ]
    );
}

#[test]
fn calls_resolve_to_the_first_of_duplicate_tasks() {
    let a = analyze(
        "task a { run \"x\" }\ntask a { run 1 }\ntask b { call a }",
        "rask.kdl",
    );
    assert_eq!(
        codes(&a.diagnostics),
        ["rask::duplicate", "rask::missing_value"]
    );
    let cfg = a.config.unwrap();
    assert!(cfg.task("a").is_some() && cfg.task("b").is_some());
}

#[test]
fn duplicate_hook_is_still_checked() {
    let errs =
        errors("task t { run \"x\" }\nhook pre-push { call t }\nhook pre-push { call nope }");
    assert_eq!(codes(&errs), ["rask::duplicate", "rask::unknown_task"]);
}

#[test]
fn dotted_group_member_name_does_not_cascade_to_calls() {
    let errs = errors("group g { task \"a.b\" { run \"x\" }; task c { call a.b } }");
    assert_eq!(codes(&errs), ["rask::invalid_name"]);
}
