mod common;
use rask::config::{DefaultValue, InputKind, ValueType, parse_str};

fn err(src: &str) -> rask::diagnostic::Diagnostic {
    parse_str(src, "rask.kdl").unwrap_err().remove(0)
}

#[test]
fn parses_spec_task_inputs() {
    let cfg = common::fixture();
    let fmt = cfg.task("fmt").unwrap();
    assert_eq!(fmt.desc.as_deref(), Some("format files"));
    let kinds: Vec<_> = fmt
        .inputs
        .iter()
        .map(|i| (i.kind, i.name.as_str()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (InputKind::Flag, "write"),
            (InputKind::Opt, "config"),
            (InputKind::Opt, "mode"),
            (InputKind::Pos, "paths")
        ]
    );
    assert!(fmt.inputs[0].spec.is_none());
    assert_eq!(
        fmt.inputs[1].spec.as_ref().unwrap().default,
        DefaultValue::Null
    );
    let mode = fmt.inputs[2].spec.as_ref().unwrap();
    assert_eq!(mode.default, DefaultValue::Value("check".into()));
    assert_eq!(mode.choices, vec!["check", "fix"]);
    let paths = fmt.inputs[3].spec.as_ref().unwrap();
    assert!(paths.variadic);
    assert_eq!(paths.ty, ValueType::String);
    assert_eq!(paths.default, DefaultValue::Value("src/".into()));
}

#[test]
fn no_default_means_required() {
    let cfg = parse_str("task b { pos target string; run \"x\" }", "rask.kdl").unwrap();
    assert_eq!(
        cfg.tasks[0].inputs[0].spec.as_ref().unwrap().default,
        DefaultValue::Required
    );
}

#[test]
fn rejects_flag_with_type() {
    assert!(
        err("task a { flag w bool; run \"x\" }")
            .message
            .contains("`flag` takes no type or default")
    );
}
#[test]
fn rejects_unknown_type() {
    assert!(
        err("task a { opt o bool; run \"x\" }")
            .message
            .contains("unknown type `bool`; expected `string` or `int`")
    );
}
#[test]
fn rejects_bad_int_default() {
    assert!(
        err("task a { opt j int default=\"x\"; run \"x\" }")
            .message
            .contains("`x` is not an int (for `j`)")
    );
}
#[test]
fn rejects_default_outside_choices() {
    assert!(
        err("task a { opt m string default=\"z\" { choices a b }; run \"x\" }")
            .message
            .contains("default for `m` is not one of its choices")
    );
}
#[test]
fn rejects_duplicate_input() {
    assert!(
        err("task a { flag w; opt w string; run \"x\" }")
            .message
            .contains("`w` is declared more than once")
    );
}
#[test]
fn rejects_required_after_optional_pos() {
    assert!(
        err("task a { pos x string default=\"1\"; pos y string; run \"x\" }")
            .message
            .contains("required pos `y` cannot follow optional pos `x`")
    );
}
#[test]
fn rejects_variadic_not_last() {
    let d = err("task a { pos x string variadic=#true; pos y string default=\"1\"; run \"x\" }");
    assert!(d.message.contains("variadic pos `x` must be the last pos"));
    assert_eq!(d.code, "rask::pos_order");
}
#[test]
fn rejects_variadic_on_opt() {
    assert!(
        err("task a { opt x string variadic=#true; run \"x\" }")
            .message
            .contains("`variadic` is only allowed on `pos`")
    );
}
#[test]
fn rejects_duplicate_task() {
    assert!(
        err("task a { run \"x\" }\ntask a { run \"y\" }")
            .message
            .contains("`a` is defined more than once")
    );
}
#[test]
fn rejects_task_without_run() {
    assert!(
        err("task a { flag w }")
            .message
            .contains("task `a` has no `run`")
    );
}
#[test]
fn rejects_unknown_top_level_node() {
    assert!(
        err("tsk a { run \"x\" }")
            .message
            .contains("unknown node `tsk`; expected `task`, `group` or `hook`")
    );
}
#[test]
fn error_carries_span() {
    assert!(err("task a { opt o bool; run \"x\" }").span.is_some());
}
