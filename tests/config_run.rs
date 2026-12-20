mod common;
use rask::config::{
    PieceKind,
    PieceValue::{Literal, Var},
    parse_str,
};

fn err(src: &str) -> rask::config::ConfigError {
    parse_str(src, "rask.kdl").unwrap_err()
}

#[test]
fn parses_spec_run_pieces() {
    let cfg = common::fixture();
    let run = &cfg.task("fmt").unwrap().runs().next().unwrap();
    assert_eq!(run.base, "npx oxfmt");
    assert_eq!(run.pieces[0].kind, PieceKind::Opt);
    assert_eq!(run.pieces[0].values, vec![Literal("--overwrite".into())]);
    assert_eq!(run.pieces[0].cond.as_deref(), Some("write"));
    assert_eq!(
        run.pieces[1].values,
        vec![Literal("--config".into()), Var("config".into())]
    );
    assert_eq!(run.pieces[2].kind, PieceKind::Pos);
    assert_eq!(run.pieces[2].values, vec![Var("paths".into())]);
}

#[test]
fn keeps_multiple_runs_in_order() {
    let cfg = parse_str("task a {\n run \"one\"\n run \"two\"\n}", "rask.kdl").unwrap();
    let bases: Vec<_> = cfg.tasks[0].runs().map(|r| r.base.as_str()).collect();
    assert_eq!(bases, vec!["one", "two"]);
}

#[test]
fn rejects_undeclared_var() {
    assert!(
        err("task a { run \"x\" { pos (var)nope } }")
            .message
            .contains("`(var)nope` does not refer to a declared option or arg")
    );
}
#[test]
fn rejects_var_on_flag() {
    assert!(
        err("task a { flag w; run \"x\" { opt (var)w } }")
            .message
            .contains("flag `w` cannot be used as a value; use `if=w`")
    );
}
#[test]
fn rejects_if_on_non_flag() {
    assert!(
        err("task a { option c string; run \"x\" { opt \"--c\" if=c } }")
            .message
            .contains("`if=c` must name a flag")
    );
}
#[test]
fn hints_opt_for_option_in_run() {
    assert_eq!(
        err("task a { run \"x\" { option \"--y\" } }")
            .help
            .as_deref(),
        Some("did you mean `opt`?")
    );
}
#[test]
fn hints_opt_for_flag_in_run() {
    assert_eq!(
        err("task a { run \"x\" { flag \"--y\" } }").help.as_deref(),
        Some("did you mean `opt`?")
    );
}
#[test]
fn hints_pos_for_arg_in_run() {
    assert_eq!(
        err("task a { run \"x\" { arg \"y\" } }").help.as_deref(),
        Some("did you mean `pos`?")
    );
}
#[test]
fn rejects_unknown_annotation() {
    assert!(
        err("task a { option c string; run \"x\" { opt (val)c } }")
            .message
            .contains("unknown annotation `(val)`; expected `(var)`")
    );
}
