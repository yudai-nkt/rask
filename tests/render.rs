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

mod env {
    use rask::{
        config::parse_str,
        invocation::{parse_args, resolve},
        render::{
            EnvLine,
            EnvSource::{Cmd, Text},
            export_line, render_env,
        },
    };

    fn line(name: &str, default: bool, source: rask::render::EnvSource) -> EnvLine {
        EnvLine {
            name: name.into(),
            default,
            source,
        }
    }

    fn lines(args: &[&str]) -> Vec<EnvLine> {
        let c = parse_str(
            r#"task t {
  flag ci
  option level string default=#null
  env A "x"
  env B (var)level
  env C "1" if=ci
  env D default=(cmd)"echo hi"
  run "true"
}"#,
            "rask.kdl",
        )
        .unwrap();
        let t = &c.tasks[0];
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        render_env(t, &resolve(t, parse_args(t, &args).unwrap()).unwrap())
    }

    #[test]
    fn render_env_resolves_and_drops() {
        assert_eq!(
            lines(&[]),
            vec![
                line("A", false, Text("x".into())),
                line("D", true, Cmd("echo hi".into())),
            ]
        );
        assert_eq!(
            lines(&["--ci", "--level", "debug"]),
            vec![
                line("A", false, Text("x".into())),
                line("B", false, Text("debug".into())),
                line("C", false, Text("1".into())),
                line("D", true, Cmd("echo hi".into())),
            ]
        );
    }

    #[test]
    fn export_line_forms() {
        let cases = [
            (line("A", false, Text("debug".into())), "export A=debug"),
            (line("A", false, Text("a b".into())), "export A='a b'"),
            (
                line("A", false, Cmd("gh auth token".into())),
                r#"export A="$(gh auth token)""#,
            ),
            (
                line("A", true, Cmd("gh auth token".into())),
                r#"export A="${A:-$(gh auth token)}""#,
            ),
            (
                line("A", true, Text("info".into())),
                r#"export A="${A:-info}""#,
            ),
        ];
        for (l, want) in cases {
            assert_eq!(export_line(&l), want);
        }
    }
}
