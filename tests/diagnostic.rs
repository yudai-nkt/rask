use rask::config::parse_str;
use rask::diagnostic::{Diagnostic, Severity, render, sort};

fn first_err(src: &str) -> Diagnostic {
    parse_str(src, "rask.kdl").unwrap_err().remove(0)
}

fn diag(severity: Severity, offset: Option<usize>) -> Diagnostic {
    Diagnostic {
        severity,
        code: "rask::test",
        message: format!("{severity:?} at {offset:?}"),
        span: offset.map(|o| (o, 1).into()),
        label: String::new(),
        related: vec![],
        help: None,
        url: None,
        src: None,
    }
}

#[test]
fn duplicate_task_points_at_both_definitions() {
    let d = first_err("task a { run \"x\" }\ntask a { run \"y\" }");
    assert_eq!(d.code, "rask::duplicate");
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.related.len(), 1);
    assert_eq!(d.related[0].1, "first defined here");
    assert_eq!(d.related[0].0.offset(), 0);
    assert_eq!(d.span.unwrap().offset(), 19);
    assert_eq!(
        d.url.as_deref(),
        Some("https://yudai-nkt.github.io/rask/config/task/")
    );
}

#[test]
fn undeclared_var_links_to_run_page() {
    let d = first_err("task a { run \"x\" { pos (var)p } }");
    assert_eq!(d.code, "rask::unknown_input");
    assert_eq!(
        d.url.as_deref(),
        Some("https://yudai-nkt.github.io/rask/config/run/")
    );
    assert_ne!(d.label, "here");
}

#[test]
fn kdl_syntax_error_is_a_diagnostic() {
    let d = first_err("task a {");
    assert_eq!(d.code, "rask::syntax");
    assert_ne!(d.label, "here");
    assert!(!d.label.is_empty());
    assert_eq!(
        d.url.as_deref(),
        Some("https://yudai-nkt.github.io/rask/config/")
    );
}

#[test]
fn render_shows_code_label_and_url_without_color() {
    let text = render(
        &first_err("task a { run \"x\" }\ntask a { run \"y\" }"),
        false,
    );
    assert!(text.contains("rask::duplicate"));
    assert!(text.contains("first defined here"));
    assert!(text.contains("defined again here"));
    assert!(text.contains("https://yudai-nkt.github.io/rask/config/task/"));
    assert!(!text.contains('\u{1b}'));
}

#[test]
fn spanless_diagnostic_renders() {
    let d = Diagnostic {
        severity: Severity::Warning,
        code: "rask::hook_leftover",
        message: "`.git/hooks/pre-push` was installed by rask but rask.kdl has no `hook pre-push`"
            .into(),
        span: None,
        label: String::new(),
        related: vec![],
        help: None,
        url: None,
        src: None,
    };
    assert!(render(&d, false).contains(".git/hooks/pre-push"));
}

#[test]
fn sort_puts_errors_first_then_source_order() {
    let mut diags = vec![
        diag(Severity::Warning, Some(0)),
        diag(Severity::Warning, None),
        diag(Severity::Error, Some(10)),
        diag(Severity::Error, None),
        diag(Severity::Error, Some(2)),
    ];
    sort(&mut diags);
    let order: Vec<_> = diags.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        order,
        vec![
            "Error at Some(2)",
            "Error at Some(10)",
            "Error at None",
            "Warning at Some(0)",
            "Warning at None",
        ]
    );
}

#[test]
fn other_duplicates_point_at_the_first_definition() {
    for (src, first) in [
        ("task a { run \"x\" }\ngroup a { task b { run \"y\" } }", 0),
        ("task a { flag f; flag f; run \"x\" }", 9),
        ("task a { env A \"1\"; env A \"2\"; run \"x\" }", 9),
        (
            "task a { run \"x\" }\nhook pre-push { call a }\nhook pre-push { call a }",
            19,
        ),
    ] {
        let d = first_err(src);
        assert_eq!(d.code, "rask::duplicate", "{src}");
        assert_eq!(d.related[0].0.offset(), first, "{src}");
        assert_eq!(d.label, "defined again here", "{src}");
    }
}

#[test]
fn repeated_condition_points_at_the_first_one() {
    for (src, first) in [
        ("task a { flag f; run \"x\" { pos \"p\" if=f if=f } }", 35),
        (
            "task a { flag f; env A \"1\" unless=f unless=f; run \"x\" }",
            27,
        ),
    ] {
        let d = first_err(src);
        assert_eq!(d.code, "rask::duplicate", "{src}");
        assert_eq!(d.label, "given again here", "{src}");
        assert_eq!(d.related.len(), 1, "{src}");
        assert_eq!(d.related[0].0.offset(), first, "{src}");
        assert_eq!(d.related[0].1, "first defined here", "{src}");
    }
}

#[test]
fn render_does_not_wrap_long_messages() {
    // Longer than miette's default width (200 columns), which would split it.
    let path = format!(
        "/{}.git/hooks/pre-push",
        "deeply/nested/project/".repeat(10)
    );
    let d = Diagnostic {
        severity: Severity::Warning,
        code: "rask::hook_leftover",
        message: format!("`{path}` was installed by rask but rask.kdl has no `hook pre-push`"),
        span: None,
        label: String::new(),
        related: vec![],
        help: None,
        url: None,
        src: None,
    };
    let text = render(&d, false);
    assert!(text.contains(&path), "{text}");
    assert!(text.contains("`hook pre-push`"), "{text}");
}
