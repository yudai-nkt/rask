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
                r#"[ -n "${A:-}" ] || export A="$(gh auth token)""#,
            ),
            (
                line("A", true, Text("info".into())),
                r#"[ -n "${A:-}" ] || export A=info"#,
            ),
        ];
        for (l, want) in cases {
            assert_eq!(export_line(&l), want);
        }
    }
}

mod calls {
    use rask::config::{Step, parse_str};
    use rask::invocation::{Provided, resolve};
    use rask::render::{
        EnvLine,
        EnvSource::Text,
        Plan,
        PlanStep::{Call, Cmd},
        call_label, plan,
    };

    fn label(src: &str) -> String {
        let c = parse_str(src, "rask.kdl").unwrap();
        match &c.task("c").unwrap().steps[0] {
            Step::Call(call) => call_label(call),
            Step::Run(_) => panic!("expected a call"),
        }
    }

    #[test]
    fn call_label_reads_like_cli() {
        assert_eq!(
            label("task fmt { flag check; run \"x\" }\ntask c { call fmt check=#true }"),
            "fmt --check"
        );
        assert_eq!(
            label(
                "task t { flag w; option n int; arg p string; run \"x\" }\ntask c { call t \"a b\" n=3 w=#false }"
            ),
            "t 'a b' --n 3"
        );
    }

    #[test]
    fn plan_nests_calls_in_order() {
        let c = parse_str(
            "task a { env X \"1\"; run \"x\" }\ntask c { run \"one\"; call a; run \"two\" }",
            "rask.kdl",
        )
        .unwrap();
        let t = c.task("c").unwrap();
        let got = plan(&c, t, &resolve(t, Provided::new()).unwrap()).unwrap();
        let want = Plan {
            env: vec![],
            steps: vec![
                Cmd("one".into()),
                Call {
                    label: "a".into(),
                    plan: Plan {
                        env: vec![EnvLine {
                            name: "X".into(),
                            default: false,
                            source: Text("1".into()),
                        }],
                        steps: vec![Cmd("x".into())],
                    },
                },
                Cmd("two".into()),
            ],
        };
        assert_eq!(got, want);
    }
}

#[test]
fn call_label_uses_cli_words() {
    let cfg = rask::config::parse_str(
        "group fmt { task rust { flag check; run \"cargo fmt\" } }\ntask c { call fmt.rust check=#true }",
        "rask.kdl",
    )
    .unwrap();
    let call = cfg.task("c").unwrap().calls().next().unwrap();
    assert_eq!(rask::render::call_label(call), "fmt rust --check");
}

fn render_src(src: &str, args: &[&str]) -> Vec<String> {
    let c = parse_str(src, "rask.kdl").unwrap();
    let t = &c.tasks[0];
    render(t, &resolve(t, parse_args(t, &s(args)).unwrap()).unwrap())
}

#[test]
fn unless_includes_piece_only_when_flag_is_off() {
    let src = "task sh { flag check; run \"shfmt\" { opt \"-d\" if=check; opt \"-w\" unless=check; pos \"scripts\" } }";
    assert_eq!(render_src(src, &[]), ["shfmt -w scripts"]);
    assert_eq!(render_src(src, &["--check"]), ["shfmt -d scripts"]);
}

#[test]
fn unless_piece_with_null_var_is_dropped() {
    let src = "task t { flag f; option o string default=#null; run \"x\" { pos (var)o unless=f } }";
    assert_eq!(render_src(src, &[]), ["x"]);
    assert_eq!(render_src(src, &["--o", "v"]), ["x v"]);
    assert_eq!(render_src(src, &["--o", "v", "--f"]), ["x"]);
}
