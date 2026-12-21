mod common;
use rask::config::analyze;
use rask::diagnostic::{Diagnostic, Page, Severity};
use rask::doctor::lints::lint;

fn lint_src(s: &str) -> Vec<Diagnostic> {
    let a = analyze(s, "rask.kdl");
    assert!(a.diagnostics.is_empty(), "{:?}", a.diagnostics);
    lint(&a)
}

fn codes(d: &[Diagnostic]) -> Vec<&'static str> {
    d.iter().map(|d| d.code).collect()
}

#[test]
fn unused_option_is_warned() {
    let d = lint_src("task t { option o string default=#null; run \"x\" }");
    assert_eq!(codes(&d), ["rask::unused_input"]);
    assert_eq!(d[0].severity, Severity::Warning);
    assert_eq!(d[0].label, "never used");
    assert_eq!(d[0].url, Some(Page::Inputs.url()));
}

#[test]
fn flag_used_by_unless_is_not_warned() {
    assert!(lint_src("task t { flag f; run \"x\" { opt \"-y\" unless=f } }").is_empty());
}

#[test]
fn unused_flag_help_omits_var() {
    let d = lint_src("task t { flag f; run \"x\" }");
    assert_eq!(
        d[0].help.as_deref(),
        Some("refer to it with if=f or unless=f, or remove it")
    );
}

#[test]
fn unused_option_help_offers_only_var() {
    // `if=`/`unless=` must name a flag, so they are no way to use an option or arg.
    let d =
        lint_src("task t { option o string default=#null; arg a string default=#null; run \"x\" }");
    let helps: Vec<_> = d.iter().map(|d| d.help.as_deref()).collect();
    assert_eq!(
        helps,
        [
            Some("refer to it with (var)o, or remove it"),
            Some("refer to it with (var)a, or remove it"),
        ]
    );
}

#[test]
fn var_in_env_counts_as_use() {
    assert!(lint_src("task t { option o string; env O (var)o; run \"x\" }").is_empty());
}

#[test]
fn task_named_doctor_is_shadowed() {
    let d = lint_src("task doctor { run \"x\" }");
    assert_eq!(codes(&d), ["rask::shadowed_builtin"]);
    assert_eq!(d[0].url, Some(Page::Task.url()));
    assert_eq!(
        d[0].help.as_deref(),
        Some("run it with `rask --task doctor`")
    );
}

#[test]
fn group_named_hook_is_shadowed() {
    let d = lint_src("group hook { task a { run \"x\" } }");
    assert_eq!(codes(&d), ["rask::shadowed_builtin"]);
    assert_eq!(d[0].url, Some(Page::Group.url()));
}

#[test]
fn task_in_group_named_help_is_not_shadowed() {
    assert!(lint_src("group g { task help { run \"x\" } }").is_empty());
}

#[test]
fn hook_call_missing_required_is_error() {
    let src = "task t { arg p string; run \"x\" { pos (var)p } }\nhook pre-commit { call t }";
    let d = lint_src(src);
    assert_eq!(codes(&d), ["rask::call_value"]);
    assert_eq!(d[0].severity, Severity::Error);
    let span = d[0].span.unwrap();
    assert_eq!(span.offset(), src.find("call t").unwrap());
    assert_eq!(
        src[span.offset()..span.offset() + span.len()].trim_end(),
        "call t"
    );
}

#[test]
fn hook_call_value_outside_choices_is_error() {
    let d = lint_src(
        "task t { option m string { choices a b }; run \"x\" { opt \"-m\" (var)m } }\nhook pre-commit { call t m=\"c\" }",
    );
    assert_eq!(codes(&d), ["rask::call_value"]);
}

#[test]
fn invalid_changed_glob_is_error() {
    let src = "task t { run \"x\" }\nhook pre-commit { call t; changed \"a/{b\" }";
    let d = lint_src(src);
    assert_eq!(codes(&d), ["rask::invalid_glob"]);
    assert_eq!(d[0].severity, Severity::Error);
    let span = d[0].span.unwrap();
    assert_eq!(&src[span.offset()..span.offset() + span.len()], "\"a/{b\"");
}

#[test]
fn spec_example_warns_only_about_mode() {
    let d = lint_src(common::SPEC_EXAMPLE);
    assert_eq!(codes(&d), ["rask::unused_input"]);
    let span = d[0].span.unwrap();
    assert!(common::SPEC_EXAMPLE[span.offset()..].starts_with("option mode"));
}

#[test]
fn invalid_glob_in_hook_with_other_errors_is_still_linted() {
    let src = "task a { run \"x\" }\nhook pre-commit { call a; changed \"a/{b\"; nope }";
    let a = analyze(src, "rask.kdl");
    assert_eq!(codes(&a.diagnostics), ["rask::unknown_node"]);
    assert!(a.config.as_ref().unwrap().hooks.is_empty());
    assert_eq!(codes(&lint(&a)), ["rask::invalid_glob"]);
}
