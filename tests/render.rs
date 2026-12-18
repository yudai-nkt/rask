mod common;
use rask::{
    config::parse_str,
    invocation::{parse_args, resolve},
    render::render,
};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}
fn run(task: &str, args: &[&str]) -> Vec<String> {
    let c = common::fixture();
    let t = c.task(task).unwrap();
    render(t, &resolve(t, parse_args(t, &s(args)).unwrap()).unwrap())
}

#[test]
fn renders_spec_full() {
    assert_eq!(
        run(
            "fmt",
            &["--write", "--config", "oxfmt.json", "a.ts", "b.ts"]
        ),
        s(&["npx oxfmt --overwrite --config oxfmt.json a.ts b.ts"])
    );
}
#[test]
fn renders_spec_defaults() {
    assert_eq!(run("fmt", &[]), s(&["npx oxfmt src/"]));
}
#[test]
fn renders_test_task_order() {
    assert_eq!(
        run("test", &["--release", "--nocapture", "foo"]),
        s(&["cargo test --release foo -- --nocapture"])
    );
}
#[test]
fn drops_null_and_false_pieces() {
    assert_eq!(run("test", &[]), s(&["cargo test"]));
}

#[test]
fn quotes_values_with_shell_metacharacters() {
    let out = run("fmt", &["my file.ts", "it's.ts", "$(rm -rf x).ts"]);
    assert_eq!(
        shell_words::split(&out[0]).unwrap(),
        s(&["npx", "oxfmt", "my file.ts", "it's.ts", "$(rm -rf x).ts"])
    );
}

#[test]
fn leaves_base_untouched() {
    let c = parse_str("task a { run \"echo hi | tr a-z A-Z\" }", "rask.kdl").unwrap();
    assert_eq!(
        render(&c.tasks[0], &Default::default()),
        s(&["echo hi | tr a-z A-Z"])
    );
}
