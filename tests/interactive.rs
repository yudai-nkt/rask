mod common;
use rask::interactive::{PromptError, Prompter, choose_task, fill_inputs};
use rask::invocation::Value::*;
use std::collections::VecDeque;

enum A {
    Sel(usize),
    Yes(bool),
    Txt(&'static str),
}

struct Fake {
    answers: VecDeque<A>,
    asked: Vec<String>,
    offered: Vec<Vec<String>>,
}

impl Prompter for Fake {
    fn select(&mut self, m: &str, options: &[String]) -> Result<usize, PromptError> {
        self.asked.push(m.into());
        self.offered.push(options.to_vec());
        match self.answers.pop_front() {
            Some(A::Sel(i)) => Ok(i),
            _ => panic!("unexpected select {m}"),
        }
    }
    fn confirm(&mut self, m: &str) -> Result<bool, PromptError> {
        self.asked.push(m.into());
        match self.answers.pop_front() {
            Some(A::Yes(b)) => Ok(b),
            _ => panic!("unexpected confirm {m}"),
        }
    }
    fn text(&mut self, m: &str, _: Option<&str>, _: bool) -> Result<String, PromptError> {
        self.asked.push(m.into());
        match self.answers.pop_front() {
            Some(A::Txt(t)) => Ok(t.into()),
            _ => panic!("unexpected text {m}"),
        }
    }
}

fn fake(a: Vec<A>) -> Fake {
    Fake {
        answers: a.into(),
        asked: vec![],
        offered: vec![],
    }
}

#[test]
fn chooses_task_by_index() {
    let c = common::fixture();
    let mut p = fake(vec![A::Sel(1)]);
    assert_eq!(
        choose_task(&c.tasks.iter().collect::<Vec<_>>(), &mut p).unwrap(),
        1
    );
}

#[test]
fn chooses_among_group_tasks_with_cli_names() {
    let c = rask::config::parse_str(
        "group fmt { task rust desc=\"format Rust\" { run \"x\" }\n task sh { run \"y\" } }",
        "rask.kdl",
    )
    .unwrap();
    let mut p = fake(vec![A::Sel(1)]);
    assert_eq!(choose_task(&c.tasks_in(Some("fmt")), &mut p).unwrap(), 1);
    assert_eq!(p.offered[0], ["fmt rust — format Rust", "fmt sh"]);
}

#[test]
fn fills_all_inputs() {
    let c = common::fixture();
    let fmt = c.task("fmt").unwrap();
    let mut p = fake(vec![
        A::Yes(true),
        A::Txt(""),
        A::Sel(1),
        A::Txt("a.ts 'b c.ts'"),
    ]);
    let got = fill_inputs(fmt, Default::default(), false, &mut p).unwrap();
    assert_eq!(got["write"], Flag(true));
    assert!(!got.contains_key("config"));
    assert_eq!(got["mode"], Single("fix".into()));
    assert_eq!(got["paths"], Many(vec!["a.ts".into(), "b c.ts".into()]));
}

#[test]
fn only_missing_prompts_required_only() {
    let c = rask::config::parse_str(
        "task b { flag w; pos target string; run \"x\" }",
        "rask.kdl",
    )
    .unwrap();
    let mut p = fake(vec![A::Txt("x86")]);
    let got = fill_inputs(&c.tasks[0], Default::default(), true, &mut p).unwrap();
    assert_eq!(got["target"], Single("x86".into()));
    assert_eq!(p.asked.len(), 1);
}
