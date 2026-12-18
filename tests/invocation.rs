mod common;
use rask::config::parse_str;
use rask::invocation::{UsageError, Value::*, from_hook, missing_required, parse_args, resolve};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn resolves_spec_example() {
    let cfg = common::fixture();
    let fmt = cfg.task("fmt").unwrap();
    let v = resolve(
        fmt,
        parse_args(
            fmt,
            &s(&["--write", "--config", "oxfmt.json", "a.ts", "b.ts"]),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(v["write"], Flag(true));
    assert_eq!(v["config"], Single("oxfmt.json".into()));
    assert_eq!(v["mode"], Single("check".into()));
    assert_eq!(v["paths"], Many(s(&["a.ts", "b.ts"])));
}

#[test]
fn applies_defaults() {
    let cfg = common::fixture();
    let fmt = cfg.task("fmt").unwrap();
    let v = resolve(fmt, parse_args(fmt, &[]).unwrap()).unwrap();
    assert_eq!(v["write"], Flag(false));
    assert_eq!(v["config"], Null);
    assert_eq!(v["paths"], Many(s(&["src/"])));
}

#[test]
fn accepts_equals_form() {
    let c = common::fixture();
    let t = c.task("fmt").unwrap();
    assert_eq!(
        parse_args(t, &s(&["--config=x.json"])).unwrap()["config"],
        Single("x.json".into())
    );
}

#[test]
fn double_dash_makes_rest_positional() {
    let c = common::fixture();
    let t = c.task("fmt").unwrap();
    assert_eq!(
        parse_args(t, &s(&["--", "-weird.ts"])).unwrap()["paths"],
        Many(s(&["-weird.ts"]))
    );
}

#[test]
fn reports_missing_required() {
    let c = parse_str(
        "task b { arg target string; arg extra string default=#null; run \"x\" }",
        "rask.kdl",
    )
    .unwrap();
    let t = &c.tasks[0];
    assert_eq!(missing_required(t, &Default::default()), s(&["target"]));
    assert!(
        matches!(resolve(t, Default::default()).unwrap_err(), UsageError::MissingRequired(n) if n == s(&["target"]))
    );
}

#[test]
fn usage_errors() {
    use clap::error::ErrorKind as K;
    let c = parse_str(
        "task a { flag w; option j int default=#null; option m string default=\"a\" { choices a b }; arg x string default=#null; run \"x\" }",
        "rask.kdl",
    )
    .unwrap();
    let t = &c.tasks[0];
    let kind = |args: &[&str]| match parse_args(t, &s(args)).unwrap_err() {
        UsageError::Cli(e) => e.kind(),
        other => panic!("{other:?}"),
    };
    assert_eq!(kind(&["--nope"]), K::UnknownArgument);
    assert_eq!(kind(&["--w=yes"]), K::TooManyValues);
    assert_eq!(kind(&["--j"]), K::InvalidValue);
    assert_eq!(kind(&["--j", "1", "--j", "2"]), K::ArgumentConflict);
    assert_eq!(kind(&["p", "q"]), K::UnknownArgument);
    assert_eq!(kind(&["--help"]), K::DisplayHelp);
    assert_eq!(
        resolve(t, parse_args(t, &s(&["--j", "x"])).unwrap())
            .unwrap_err()
            .to_string(),
        "`x` is not an int (for `j`)"
    );
    assert_eq!(
        resolve(t, parse_args(t, &s(&["--m", "z"])).unwrap())
            .unwrap_err()
            .to_string(),
        "`z` is not allowed for `m` (choices: a, b)"
    );
}

#[test]
fn converts_hook_entry() {
    let c = common::fixture();
    let fmt = c.task("fmt").unwrap();
    let entry = &c.hook("pre-commit").unwrap().tasks[1];
    let v = resolve(fmt, from_hook(fmt, entry).unwrap()).unwrap();
    assert_eq!(v["write"], Flag(true));
    assert_eq!(v["config"], Single("oxfmt.json".into()));
    assert_eq!(v["paths"], Many(s(&["src/"])));
}
