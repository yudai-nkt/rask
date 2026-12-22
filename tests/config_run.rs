mod common;
use rask::config::{
    PieceValue::{Literal, Var},
    parse_str,
};

fn err(src: &str) -> rask::diagnostic::Diagnostic {
    parse_str(src, "rask.kdl").unwrap_err().remove(0)
}

#[test]
fn parses_spec_run_pieces() {
    let cfg = common::fixture();
    let run = &cfg.task("fmt").unwrap().runs().next().unwrap();
    assert_eq!(run.base, "npx oxfmt");
    assert_eq!(run.pieces[0].values, vec![Literal("--overwrite".into())]);
    assert_eq!(run.pieces[0].cond, Some("write".into()));
    assert_eq!(
        run.pieces[1].values,
        vec![Literal("--config".into()), Var("config".into())]
    );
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
        err("task a { run \"x\" { arg (var)nope } }")
            .message
            .contains("`(var)nope` does not refer to a declared opt or pos")
    );
}
#[test]
fn rejects_var_on_flag() {
    assert!(
        err("task a { flag w; run \"x\" { arg (var)w } }")
            .message
            .contains("flag `w` cannot be used as a value; use `if=w` or `unless=w`")
    );
}
#[test]
fn rejects_if_on_non_flag() {
    assert!(
        err("task a { opt c string; run \"x\" { arg \"--c\" if=c } }")
            .message
            .contains("`if=c` must name a flag")
    );
}
#[test]
fn rejects_unknown_annotation() {
    assert!(
        err("task a { opt c string; run \"x\" { arg (val)c } }")
            .message
            .contains("unknown annotation `(val)`; expected `(var)`")
    );
}

#[test]
fn parses_unless_on_piece() {
    let cfg = parse_str(
        "task a { flag f; run \"x\" { arg \"-w\" unless=f } }",
        "rask.kdl",
    )
    .unwrap();
    let run = cfg.task("a").unwrap().runs().next().unwrap();
    assert_eq!(
        run.pieces[0].cond,
        Some(rask::config::Cond {
            flag: "f".into(),
            negated: true
        })
    );
}

#[test]
fn rejects_unless_naming_non_flag_on_piece() {
    let m = err("task a { opt o string; run \"x\" { arg \"-w\" unless=o } }").message;
    assert!(m.contains("`unless=o` must name a flag"), "{m}");
}

#[test]
fn rejects_if_and_unless_together_on_piece() {
    let m = err("task a { flag f; run \"x\" { arg \"-w\" if=f unless=f } }").message;
    assert!(m.contains("give one `if=` or `unless=`"), "{m}");
}

#[test]
fn rejects_unknown_run_child() {
    let m = err("task a { run \"x\" { nope \"y\" } }").message;
    assert!(
        m.contains("unknown node `nope` in `run`; expected `arg`"),
        "{m}"
    );
}

#[test]
fn rejects_arg_without_values() {
    let m = err("task a { run \"x\" { arg } }").message;
    assert!(m.contains("`arg` needs at least one value"), "{m}");
}
