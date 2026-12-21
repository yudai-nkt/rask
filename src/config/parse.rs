//! KDL document → [`Config`], with every validation rask applies to `rask.kdl`.

// `Diagnostic` carries the whole source for miette; it is built once per failed load, so its
// size on the error path does not matter.
#![allow(clippy::result_large_err)]

use kdl::{KdlDocument, KdlEntry, KdlNode, KdlValue};
use miette::{NamedSource, SourceSpan};

use crate::diagnostic::{Diagnostic, Page, Severity};
use crate::invocation;

use super::{
    CallValue, Cond, Config, DefaultValue, EnvValue, EnvVar, Group, Hook, Input, InputKind, Piece,
    PieceKind, PieceValue, Run, Step, Task, TaskCall, ValueSpec, ValueType,
};

type Result<T> = std::result::Result<T, Diagnostic>;

const DEFINED_AGAIN: &str = "defined again here";
const FIRST_DEFINED: &str = "first defined here";
const NOT_BOOL: &str = "not #true or #false";
const NOT_STRING_OR_INT: &str = "not a string or int";
const UNEXPECTED_VALUE: &str = "unexpected value";
const UNKNOWN_NODE: &str = "unknown node";
const UNKNOWN_PROPERTY: &str = "unknown property";
const UNKNOWN_ANNOTATION: &str = "unknown annotation";
const NO_SUCH_TASK: &str = "no such task";

pub fn parse_str(source: &str, file_name: &str) -> std::result::Result<Config, Vec<Diagnostic>> {
    let cx = Cx {
        src: NamedSource::new(file_name, source.to_string()),
    };
    let doc: KdlDocument = source
        .parse()
        .map_err(|e: kdl::KdlError| vec![cx.syntax_error(&e)])?;
    cx.document(&doc).map_err(|e| vec![e])
}

struct Cx {
    src: NamedSource<String>,
}

impl Cx {
    /// A KDL syntax error, with kdl's own message, label and help where it gives them.
    fn syntax_error(&self, e: &kdl::KdlError) -> Diagnostic {
        let first = e.diagnostics.first();
        Diagnostic {
            severity: Severity::Error,
            code: "rask::syntax",
            message: first
                .and_then(|d| d.message.clone())
                .unwrap_or_else(|| "invalid KDL".to_string()),
            span: first.map(|d| d.span),
            label: first
                .and_then(|d| d.label.clone())
                .unwrap_or_else(|| "invalid KDL".to_string()),
            related: Vec::new(),
            help: first.and_then(|d| d.help.clone()),
            url: Some(Page::Overview.url()),
            src: Some(self.src.clone()),
        }
    }

    fn err(
        &self,
        page: Page,
        code: &'static str,
        message: impl Into<String>,
        span: SourceSpan,
    ) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            code,
            message: message.into(),
            span: Some(span),
            label: String::new(),
            related: Vec::new(),
            help: None,
            url: Some(page.url()),
            src: Some(self.src.clone()),
        }
    }

    fn document(&self, doc: &KdlDocument) -> Result<Config> {
        let mut tasks: Vec<Task> = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        let mut hooks: Vec<Hook> = Vec::new();
        let mut hook_nodes: Vec<&KdlNode> = Vec::new();
        let mut task_nodes: Vec<&KdlNode> = Vec::new();
        // Names of top-level tasks and groups, which share one namespace, with their nodes.
        let mut top_level: Vec<(String, &KdlNode)> = Vec::new();
        for node in doc.nodes() {
            match node.name().value() {
                "task" => {
                    let task = self.task(node, None)?;
                    if let Some((_, first)) = top_level.iter().find(|(n, _)| *n == task.name) {
                        let message = if groups.iter().any(|g| g.name == task.name) {
                            format!("`{}` is defined more than once", task.name)
                        } else {
                            format!("task `{}` is defined more than once", task.name)
                        };
                        return Err(self
                            .err(Page::Task, "rask::duplicate", message, node.span())
                            .label(DEFINED_AGAIN)
                            .related(first.span(), FIRST_DEFINED));
                    }
                    top_level.push((task.name.clone(), node));
                    task_nodes.push(node);
                    tasks.push(task);
                }
                "group" => {
                    let (group, members) = self.group(node)?;
                    if let Some((_, first)) = top_level.iter().find(|(n, _)| *n == group.name) {
                        return Err(self
                            .err(
                                Page::Group,
                                "rask::duplicate",
                                format!("`{}` is defined more than once", group.name),
                                node.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(first.span(), FIRST_DEFINED));
                    }
                    top_level.push((group.name.clone(), node));
                    groups.push(group);
                    for (task, child) in members {
                        tasks.push(task);
                        task_nodes.push(child);
                    }
                }
                "hook" => {
                    let hook = self.hook(node)?;
                    if let Some(i) = hooks.iter().position(|h| h.name == hook.name) {
                        return Err(self
                            .err(
                                Page::Hook,
                                "rask::duplicate",
                                format!("hook `{}` is defined more than once", hook.name),
                                node.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(hook_nodes[i].span(), FIRST_DEFINED));
                    }
                    hooks.push(hook);
                    hook_nodes.push(node);
                }
                other => {
                    return Err(self
                        .err(
                            Page::Overview,
                            "rask::unknown_node",
                            format!("unknown node `{other}`; expected `task`, `group` or `hook`"),
                            node.span(),
                        )
                        .label(UNKNOWN_NODE));
                }
            }
        }
        let mut config = Config {
            tasks,
            groups,
            hooks,
        };
        self.resolve_calls(&mut config, &task_nodes, &hook_nodes)?;
        for (hook, node) in config.hooks.iter().zip(hook_nodes) {
            self.check_hook(&config, hook, node)?;
        }
        for (task, node) in config.tasks.iter().zip(&task_nodes) {
            self.check_task_calls(&config, task, node)?;
        }
        self.check_cycles(&config, &task_nodes)?;
        Ok(config)
    }

    /// `group <name> { task ... }`: its tasks, each with the node it was parsed from.
    fn group<'a>(&self, node: &'a KdlNode) -> Result<(Group, Vec<(Task, &'a KdlNode)>)> {
        let name = self.name_arg(node, Page::Group)?;
        if name.contains('.') {
            return Err(self
                .err(
                    Page::Group,
                    "rask::invalid_name",
                    "group names cannot contain `.`",
                    node.span(),
                )
                .label("name contains `.`"));
        }
        let group = Group {
            desc: self.desc(node, Page::Group)?,
            name,
        };
        let mut members: Vec<(Task, &KdlNode)> = Vec::new();
        for child in children(node) {
            match child.name().value() {
                "task" => {
                    let task = self.task(child, Some(&group.name))?;
                    if let Some((_, first)) = members.iter().find(|(t, _)| t.name == task.name) {
                        return Err(self
                            .err(
                                Page::Task,
                                "rask::duplicate",
                                format!("task `{}` is defined more than once", task.full_name()),
                                child.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(first.span(), FIRST_DEFINED));
                    }
                    members.push((task, child));
                }
                "group" => {
                    return Err(self
                        .err(
                            Page::Group,
                            "rask::unknown_node",
                            "groups cannot be nested",
                            child.span(),
                        )
                        .label("group inside a group"));
                }
                other => {
                    return Err(self
                        .err(
                            Page::Group,
                            "rask::unknown_node",
                            format!("unknown node `{other}` in group; expected `task`"),
                            child.span(),
                        )
                        .label(UNKNOWN_NODE));
                }
            }
        }
        if members.is_empty() {
            return Err(self
                .err(
                    Page::Group,
                    "rask::missing_value",
                    format!("group `{}` has no tasks", group.name),
                    node.span(),
                )
                .label("no `task` in this group"));
        }
        Ok((group, members))
    }

    /// Rewrites every call's name to the callee's full name, resolved from the caller's group.
    fn resolve_calls(
        &self,
        config: &mut Config,
        task_nodes: &[&KdlNode],
        hook_nodes: &[&KdlNode],
    ) -> Result<()> {
        let lookup = config.clone();
        for (hook, node) in config.hooks.iter_mut().zip(hook_nodes) {
            let caller = format!("hook `{}` refers to", hook.name);
            for (call, child) in hook.tasks.iter_mut().zip(call_nodes(node)) {
                call.task = self.resolve(&lookup, None, &caller, call, child)?;
            }
        }
        for (task, node) in config.tasks.iter_mut().zip(task_nodes) {
            let caller = format!("task `{}` calls", task.full_name());
            let group = task.group.clone();
            let calls = task.steps.iter_mut().filter_map(|s| match s {
                Step::Call(call) => Some(call),
                Step::Run(_) => None,
            });
            for (call, child) in calls.zip(call_nodes(node)) {
                call.task = self.resolve(&lookup, group.as_deref(), &caller, call, child)?;
            }
        }
        Ok(())
    }

    /// The full name a call refers to. `caller` starts the unknown-task message
    /// ("task `c` calls", "hook `pre-commit` refers to").
    fn resolve(
        &self,
        config: &Config,
        group: Option<&str>,
        caller: &str,
        call: &TaskCall,
        node: &KdlNode,
    ) -> Result<String> {
        let name = call.task.as_str();
        let parts: Vec<&str> = name.split('.').collect();
        if parts.len() > 2 || parts.iter().any(|p| p.is_empty()) {
            return Err(self
                .err(
                    Page::Call,
                    "rask::invalid_name",
                    format!("`{name}` is not a task name; write `task` or `group.task`"),
                    node.span(),
                )
                .label("not a task name"));
        }
        let unknown = |shown: &str, note: &str| {
            self.err(
                Page::Call,
                "rask::unknown_task",
                format!("{caller} unknown task `{shown}`{note}"),
                node.span(),
            )
            .label(NO_SUCH_TASK)
        };
        match (group, parts.as_slice()) {
            (Some(g), [prefix, task]) if *prefix == g => match config.task(name) {
                Some(_) => Err(self
                    .err(
                        Page::Group,
                        "rask::call_scope",
                        format!("inside group `{g}`, write `call {task}`"),
                        node.span(),
                    )
                    .label("group name not needed here")),
                None => Err(unknown(name, "")),
            },
            (Some(g), [_, _]) => Err(self
                .err(
                    Page::Group,
                    "rask::call_scope",
                    format!("a task in group `{g}` can only call tasks in `{g}`"),
                    node.span(),
                )
                .label(format!("a task outside group `{g}`"))),
            (Some(g), _) => {
                let full = format!("{g}.{name}");
                match config.task(&full) {
                    Some(_) => Ok(full),
                    None => Err(unknown(
                        name,
                        &format!(" (a task in group `{g}` can only call tasks in `{g}`)"),
                    )),
                }
            }
            (None, _) if config.task(name).is_some() => Ok(name.to_string()),
            (None, [single]) if config.group(single).is_some() => {
                let members = config.tasks_in(Some(single));
                let example = call
                    .args
                    .first()
                    .filter(|a| members.iter().any(|t| &t.name == *a))
                    .unwrap_or(&members[0].name);
                Err(self
                    .err(
                        Page::Call,
                        "rask::unknown_task",
                        format!(
                            "`{single}` is a group; call one of its tasks, e.g. `call {single}.{example}`"
                        ),
                        node.span(),
                    )
                    .label("a group, not a task"))
            }
            (None, _) => Err(unknown(name, "")),
        }
    }

    fn hook(&self, node: &KdlNode) -> Result<Hook> {
        let name = self.name_arg(node, Page::Hook)?;
        if !GIT_HOOKS.contains(&name.as_str()) {
            return Err(self
                .err(
                    Page::Hook,
                    "rask::invalid_name",
                    format!("unknown git hook `{name}`"),
                    node.span(),
                )
                .label("not a git hook"));
        }
        let mut parallel = false;
        for entry in node.entries() {
            match entry.name().map(|n| n.value()) {
                None if entry.value().as_string() == Some(&name) => {}
                Some("parallel") => {
                    parallel = entry.value().as_bool().ok_or_else(|| {
                        self.err(
                            Page::Hook,
                            "rask::invalid_value",
                            "`parallel` takes #true or #false",
                            entry.span(),
                        )
                        .label(NOT_BOOL)
                    })?;
                }
                Some(other) => {
                    return Err(self
                        .err(
                            Page::Hook,
                            "rask::unknown_property",
                            format!("unknown property `{other}`"),
                            entry.span(),
                        )
                        .label(UNKNOWN_PROPERTY));
                }
                None => {
                    return Err(self
                        .err(
                            Page::Hook,
                            "rask::invalid_value",
                            "`hook` takes one name",
                            entry.span(),
                        )
                        .label(UNEXPECTED_VALUE));
                }
            }
        }
        let mut tasks = Vec::new();
        let mut changed = None;
        for child in children(node) {
            match child.name().value() {
                "call" => tasks.push(self.call(child)?),
                "task" => return Err(self.task_as_call(child, "hook")),
                "changed" => {
                    if name != "pre-commit" {
                        return Err(self
                            .err(
                                Page::Hook,
                                "rask::unknown_node",
                                "`changed` is only supported in `pre-commit`",
                                child.span(),
                            )
                            .label("not in `pre-commit`"));
                    }
                    changed = Some(self.name_arg(child, Page::Hook)?);
                }
                other => {
                    return Err(self
                        .err(
                            Page::Hook,
                            "rask::unknown_node",
                            format!("unknown node `{other}` in hook; expected `call` or `changed`"),
                            child.span(),
                        )
                        .label(UNKNOWN_NODE));
                }
            }
        }
        Ok(Hook {
            name,
            parallel,
            tasks,
            changed,
        })
    }

    /// `task` where a call belongs: calls are written `call` since task groups.
    fn task_as_call(&self, node: &KdlNode, parent: &str) -> Diagnostic {
        self.err(
            Page::Call,
            "rask::unknown_node",
            format!("unknown node `task` in {parent}; to call a task, write `call`"),
            node.span(),
        )
        .label("write `call` here")
    }

    fn call(&self, node: &KdlNode) -> Result<TaskCall> {
        let mut entries = node.entries().iter();
        let task = entries
            .next()
            .filter(|e| e.name().is_none())
            .and_then(|e| e.value().as_string())
            .ok_or_else(|| {
                self.err(
                    Page::Call,
                    "rask::missing_value",
                    "`call` needs a task name",
                    node.span(),
                )
                .label("no task name")
            })?
            .to_string();
        let mut args = Vec::new();
        let mut props = Vec::new();
        for entry in entries {
            let value = match entry.value() {
                KdlValue::Bool(b) => CallValue::Bool(*b),
                KdlValue::String(s) => CallValue::Text(s.clone()),
                KdlValue::Integer(i) => CallValue::Text(i.to_string()),
                _ => {
                    return Err(self
                        .err(
                            Page::Call,
                            "rask::invalid_value",
                            "expected a string, int or boolean",
                            entry.span(),
                        )
                        .label("not a string, int or boolean"));
                }
            };
            match (entry.name(), value) {
                (Some(key), value) => props.push((key.value().to_string(), value)),
                (None, CallValue::Text(text)) => args.push(text),
                (None, CallValue::Bool(_)) => {
                    return Err(self
                        .err(
                            Page::Call,
                            "rask::invalid_value",
                            "arg values must be strings or ints",
                            entry.span(),
                        )
                        .label("a boolean arg value"));
                }
            }
        }
        Ok(TaskCall { task, args, props })
    }

    /// Hook entries must name existing tasks, and their properties must match the task's inputs.
    fn check_hook(&self, config: &Config, hook: &Hook, node: &KdlNode) -> Result<()> {
        for (entry, child) in hook.tasks.iter().zip(call_nodes(node)) {
            let Some(task) = config.task(&entry.task) else {
                return Err(self
                    .err(
                        Page::Call,
                        "rask::unknown_task",
                        format!(
                            "hook `{}` refers to unknown task `{}`",
                            hook.name, entry.task
                        ),
                        child.span(),
                    )
                    .label(NO_SUCH_TASK));
            };
            self.check_props(task, entry, child)?;
        }
        Ok(())
    }

    /// Calls inside `task` must name existing tasks and resolve to valid inputs.
    fn check_task_calls(&self, config: &Config, task: &Task, node: &KdlNode) -> Result<()> {
        for (call, child) in task.calls().zip(call_nodes(node)) {
            let Some(callee) = config.task(&call.task) else {
                return Err(self
                    .err(
                        Page::Call,
                        "rask::unknown_task",
                        format!(
                            "task `{}` calls unknown task `{}`",
                            task.full_name(),
                            call.task
                        ),
                        child.span(),
                    )
                    .label(NO_SUCH_TASK));
            };
            self.check_props(callee, call, child)?;
            invocation::from_call(callee, call)
                .and_then(|provided| invocation::resolve(callee, provided))
                .map_err(|e| {
                    self.err(
                        Page::Call,
                        "rask::call_value",
                        format!("`call {}`: {e}", call.task),
                        child.span(),
                    )
                    .label(format!("does not fit the inputs of `{}`", call.task))
                })?;
        }
        Ok(())
    }

    /// A call's properties must name the task's flags (with booleans) or options (with values).
    fn check_props(&self, task: &Task, entry: &TaskCall, child: &KdlNode) -> Result<()> {
        for (key, value) in &entry.props {
            let span = child
                .entries()
                .iter()
                .find(|e| e.name().is_some_and(|n| n.value() == key))
                .map_or(child.span(), |e| e.span());
            match task.input(key).map(|i| i.kind) {
                Some(InputKind::Flag) => {
                    if !matches!(value, CallValue::Bool(_)) {
                        return Err(self
                            .err(
                                Page::Call,
                                "rask::call_value",
                                format!("flag `{key}` takes #true or #false"),
                                span,
                            )
                            .label(NOT_BOOL));
                    }
                }
                Some(InputKind::Option) => {
                    if matches!(value, CallValue::Bool(_)) {
                        return Err(self
                            .err(
                                Page::Call,
                                "rask::call_value",
                                format!("option `{key}` takes a string or int"),
                                span,
                            )
                            .label(NOT_STRING_OR_INT));
                    }
                }
                _ => {
                    return Err(self
                        .err(
                            Page::Call,
                            "rask::unknown_input",
                            format!("task `{}` has no flag or option `{key}`", task.full_name()),
                            span,
                        )
                        .label(format!("not a flag or option of `{}`", task.full_name())));
                }
            }
        }
        Ok(())
    }

    /// Calls must not form a cycle: three-color depth-first search over the call graph.
    fn check_cycles(&self, config: &Config, nodes: &[&KdlNode]) -> Result<()> {
        #[derive(Clone, Copy, PartialEq)]
        enum Color {
            Unvisited,
            OnStack,
            Done,
        }
        let index = |name: &str| config.tasks.iter().position(|t| t.full_name() == name);
        let mut color = vec![Color::Unvisited; config.tasks.len()];
        for start in 0..config.tasks.len() {
            if color[start] != Color::Unvisited {
                continue;
            }
            // Each frame: a task and how many of its calls have been followed.
            let mut stack = vec![(start, 0usize)];
            color[start] = Color::OnStack;
            while let Some(&(task, i)) = stack.last() {
                let call = config.tasks[task].calls().nth(i);
                stack.last_mut().expect("non-empty").1 += 1;
                let Some(call) = call else {
                    color[task] = Color::Done;
                    stack.pop();
                    continue;
                };
                let callee = index(&call.task).expect("calls checked before cycles");
                match color[callee] {
                    Color::Done => {}
                    Color::Unvisited => {
                        color[callee] = Color::OnStack;
                        stack.push((callee, 0));
                    }
                    Color::OnStack => {
                        let from = stack.iter().position(|&(t, _)| t == callee).unwrap();
                        let path: Vec<String> = stack[from..]
                            .iter()
                            .map(|&(t, _)| config.tasks[t].full_name())
                            .chain([config.tasks[callee].full_name()])
                            .collect();
                        let child = call_nodes(nodes[task]).nth(i).unwrap();
                        return Err(self
                            .err(
                                Page::Call,
                                "rask::call_cycle",
                                format!(
                                    "task `{}` calls itself: {}",
                                    config.tasks[callee].full_name(),
                                    path.join(" → ")
                                ),
                                child.span(),
                            )
                            .label("closes the cycle"));
                    }
                }
            }
        }
        Ok(())
    }

    fn task(&self, node: &KdlNode, group: Option<&str>) -> Result<Task> {
        let name = self.name_arg(node, Page::Task)?;
        if name.contains('.') {
            return Err(self
                .err(
                    Page::Task,
                    "rask::invalid_name",
                    "task names cannot contain `.`",
                    node.span(),
                )
                .label("name contains `.`"));
        }
        let mut task = Task {
            name,
            group: group.map(str::to_string),
            desc: self.desc(node, Page::Task)?,
            inputs: Vec::new(),
            envs: Vec::new(),
            steps: Vec::new(),
        };
        let mut runs = Vec::new();
        // Parallel to `task.inputs` and `task.envs`.
        let mut inputs: Vec<&KdlNode> = Vec::new();
        let mut envs: Vec<&KdlNode> = Vec::new();
        for child in children(node) {
            match child.name().value() {
                "flag" | "option" | "arg" => {
                    let input = self.input(child)?;
                    if let Some(i) = task.inputs.iter().position(|i| i.name == input.name) {
                        return Err(self
                            .err(
                                Page::Inputs,
                                "rask::duplicate",
                                format!("`{}` is declared more than once", input.name),
                                child.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(inputs[i].span(), FIRST_DEFINED));
                    }
                    if input.kind == InputKind::Arg {
                        self.check_arg_order(&task, &input, child)?;
                    }
                    task.inputs.push(input);
                    inputs.push(child);
                }
                "env" => {
                    let env = self.env(child)?;
                    if let Some(i) = task.envs.iter().position(|e| e.name == env.name) {
                        return Err(self
                            .err(
                                Page::Env,
                                "rask::duplicate",
                                format!("`env {}` is declared more than once", env.name),
                                child.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(envs[i].span(), FIRST_DEFINED));
                    }
                    task.envs.push(env);
                    envs.push(child);
                }
                "run" => {
                    runs.push(child);
                    task.steps.push(Step::Run(self.run(child)?));
                }
                "call" => task.steps.push(Step::Call(self.call(child)?)),
                "task" => return Err(self.task_as_call(child, "task")),
                other => {
                    return Err(self
                        .err(
                            Page::Task,
                            "rask::unknown_node",
                            format!(
                                "unknown node `{other}` in task; expected `flag`, `option`, `arg`, `env`, `run` or `call`"
                            ),
                            child.span(),
                        )
                        .label(UNKNOWN_NODE));
                }
            }
        }
        if task.steps.is_empty() {
            return Err(self
                .err(
                    Page::Task,
                    "rask::missing_value",
                    format!("task `{}` has no `run` or `call`", task.full_name()),
                    node.span(),
                )
                .label("no `run` or `call` in this task"));
        }
        for run in runs {
            for piece in children(run) {
                self.check_references(&task, piece, false)?;
            }
        }
        for env in envs {
            self.check_references(&task, env, true)?;
        }
        Ok(task)
    }

    fn check_arg_order(&self, task: &Task, input: &Input, node: &KdlNode) -> Result<()> {
        let Some(prev) = task.inputs.iter().rev().find(|i| i.kind == InputKind::Arg) else {
            return Ok(());
        };
        let prev_spec = prev.spec.as_ref().expect("args have a spec");
        if prev_spec.variadic {
            return Err(self
                .err(
                    Page::Inputs,
                    "rask::arg_order",
                    format!("variadic arg `{}` must be the last arg", prev.name),
                    node.span(),
                )
                .label(format!("arg after variadic `{}`", prev.name)));
        }
        let required = input
            .spec
            .as_ref()
            .is_some_and(|s| s.default == DefaultValue::Required);
        if required && prev_spec.default != DefaultValue::Required {
            return Err(self
                .err(
                    Page::Inputs,
                    "rask::arg_order",
                    format!(
                        "required arg `{}` cannot follow optional arg `{}`",
                        input.name, prev.name
                    ),
                    node.span(),
                )
                .label(format!("required arg after optional `{}`", prev.name)));
        }
        Ok(())
    }

    fn input(&self, node: &KdlNode) -> Result<Input> {
        let kind = match node.name().value() {
            "flag" => InputKind::Flag,
            "option" => InputKind::Option,
            _ => InputKind::Arg,
        };
        let name = self.name_arg(node, Page::Inputs)?;
        let args: Vec<&KdlEntry> = node
            .entries()
            .iter()
            .filter(|e| e.name().is_none())
            .collect();
        let prop = |key: &str| {
            node.entries()
                .iter()
                .find(|e| e.name().is_some_and(|n| n.value() == key))
        };

        for entry in node.entries() {
            let Some(key) = entry.name() else { continue };
            let allowed = match key.value() {
                "desc" => true,
                "default" => kind != InputKind::Flag,
                "variadic" => kind == InputKind::Arg,
                _ => false,
            };
            if !allowed {
                let (message, label) = match (kind, key.value()) {
                    (InputKind::Flag, "default") => (
                        "`flag` takes no type or default".to_string(),
                        "a default on a flag",
                    ),
                    (_, "variadic") => (
                        "`variadic` is only allowed on `arg`".to_string(),
                        "only allowed on `arg`",
                    ),
                    (_, other) => (format!("unknown property `{other}`"), UNKNOWN_PROPERTY),
                };
                return Err(self
                    .err(
                        Page::Inputs,
                        "rask::unknown_property",
                        message,
                        entry.span(),
                    )
                    .label(label));
            }
        }

        let desc = self.desc(node, Page::Inputs)?;
        if kind == InputKind::Flag {
            if let Some(extra) = args.get(1) {
                return Err(self
                    .err(
                        Page::Inputs,
                        "rask::invalid_value",
                        "`flag` takes no type or default",
                        extra.span(),
                    )
                    .label("a type on a flag"));
            }
            if children(node).next().is_some() {
                return Err(self
                    .err(
                        Page::Inputs,
                        "rask::unknown_node",
                        "`flag` takes no children",
                        node.span(),
                    )
                    .label("a flag with children"));
            }
            return Ok(Input {
                kind,
                name,
                desc,
                spec: None,
            });
        }

        let ty_entry = args.get(1).ok_or_else(|| {
            self.err(
                Page::Inputs,
                "rask::missing_value",
                format!("`{}` needs a type (`string` or `int`)", node.name().value()),
                node.span(),
            )
            .label("no type")
        })?;
        let ty = match ty_entry.value().as_string() {
            Some("string") => ValueType::String,
            Some("int") => ValueType::Int,
            _ => {
                return Err(self
                    .err(
                        Page::Inputs,
                        "rask::invalid_value",
                        format!(
                            "unknown type `{}`; expected `string` or `int`",
                            literal_text(ty_entry.value())
                        ),
                        ty_entry.span(),
                    )
                    .label("unknown type"));
            }
        };
        if let Some(extra) = args.get(2) {
            return Err(self
                .err(
                    Page::Inputs,
                    "rask::invalid_value",
                    "unexpected value",
                    extra.span(),
                )
                .label(UNEXPECTED_VALUE));
        }

        let variadic = match prop("variadic") {
            None => false,
            Some(e) => e.value().as_bool().ok_or_else(|| {
                self.err(
                    Page::Inputs,
                    "rask::invalid_value",
                    "`variadic` takes #true or #false",
                    e.span(),
                )
                .label(NOT_BOOL)
            })?,
        };

        let mut choices = Vec::new();
        for child in children(node) {
            if child.name().value() != "choices" {
                return Err(self
                    .err(
                        Page::Inputs,
                        "rask::unknown_node",
                        format!(
                            "unknown node `{}`; expected `choices`",
                            child.name().value()
                        ),
                        child.span(),
                    )
                    .label(UNKNOWN_NODE));
            }
            for entry in child.entries() {
                if entry.name().is_some() {
                    return Err(self
                        .err(
                            Page::Inputs,
                            "rask::unknown_property",
                            "`choices` takes values only",
                            entry.span(),
                        )
                        .label("a property in `choices`"));
                }
                choices.push(self.scalar(entry, ty, &name)?);
            }
        }

        let default = match prop("default") {
            None => DefaultValue::Required,
            Some(e) if e.value().is_null() => DefaultValue::Null,
            Some(e) => {
                let value = self.default_value(e, ty, &name)?;
                if !choices.is_empty() && !choices.contains(&value) {
                    return Err(self
                        .err(
                            Page::Inputs,
                            "rask::invalid_value",
                            format!("default for `{name}` is not one of its choices"),
                            e.span(),
                        )
                        .label("not one of the choices"));
                }
                DefaultValue::Value(value)
            }
        };

        Ok(Input {
            kind,
            name,
            desc,
            spec: Some(ValueSpec {
                ty,
                default,
                variadic,
                choices,
            }),
        })
    }

    fn default_value(&self, entry: &KdlEntry, ty: ValueType, name: &str) -> Result<String> {
        self.scalar(entry, ty, name).map_err(|_| {
            self.err(
                Page::Inputs,
                "rask::invalid_value",
                format!("default for `{name}` is not {}", ty_article(ty)),
                entry.span(),
            )
            .label(format!("not {}", ty_article(ty)))
        })
    }

    /// A string or integer literal checked against `ty`, as text.
    fn scalar(&self, entry: &KdlEntry, ty: ValueType, name: &str) -> Result<String> {
        let text = match entry.value() {
            KdlValue::String(s) => s.clone(),
            KdlValue::Integer(i) => i.to_string(),
            _ => {
                return Err(self
                    .err(
                        Page::Inputs,
                        "rask::invalid_value",
                        format!("value for `{name}` must be a string or int"),
                        entry.span(),
                    )
                    .label(NOT_STRING_OR_INT));
            }
        };
        if ty == ValueType::Int && text.parse::<i64>().is_err() {
            return Err(self
                .err(
                    Page::Inputs,
                    "rask::invalid_value",
                    format!("`{text}` is not an int (for `{name}`)"),
                    entry.span(),
                )
                .label("not an int"));
        }
        Ok(text)
    }

    fn run(&self, node: &KdlNode) -> Result<Run> {
        let mut args = node.entries().iter().filter(|e| e.name().is_none());
        let base = args
            .next()
            .and_then(|e| e.value().as_string())
            .ok_or_else(|| {
                self.err(
                    Page::Run,
                    "rask::missing_value",
                    "`run` needs a command string",
                    node.span(),
                )
                .label("no command string")
            })?;
        if let Some(extra) = args.next() {
            return Err(self
                .err(
                    Page::Run,
                    "rask::invalid_value",
                    "`run` takes one command string",
                    extra.span(),
                )
                .label(UNEXPECTED_VALUE));
        }
        if let Some(prop) = node.entries().iter().find(|e| e.name().is_some()) {
            return Err(self
                .err(
                    Page::Run,
                    "rask::unknown_property",
                    "`run` takes no properties",
                    prop.span(),
                )
                .label(UNKNOWN_PROPERTY));
        }
        let pieces = children(node)
            .map(|c| self.piece(c))
            .collect::<Result<_>>()?;
        Ok(Run {
            base: base.to_string(),
            pieces,
        })
    }

    fn piece(&self, node: &KdlNode) -> Result<Piece> {
        let kind = match node.name().value() {
            "opt" => PieceKind::Opt,
            "pos" => PieceKind::Pos,
            other => {
                let mut e = self
                    .err(
                        Page::Run,
                        "rask::unknown_node",
                        format!("unknown node `{other}` in `run`; expected `opt` or `pos`"),
                        node.span(),
                    )
                    .label(UNKNOWN_NODE);
                let help = match other {
                    "option" | "flag" => Some("did you mean `opt`?"),
                    "arg" | "positional" => Some("did you mean `pos`?"),
                    "env" => Some("put `env` in the task, before `run`"),
                    _ => None,
                };
                if let Some(help) = help {
                    e = e.help(help);
                }
                return Err(e);
            }
        };
        let mut values = Vec::new();
        let mut cond = None;
        for entry in node.entries() {
            if let Some(key) = entry.name() {
                if !matches!(key.value(), "if" | "unless") {
                    return Err(self
                        .err(
                            Page::Run,
                            "rask::unknown_property",
                            format!("unknown property `{}`", key.value()),
                            entry.span(),
                        )
                        .label(UNKNOWN_PROPERTY));
                }
                self.cond(entry, &mut cond, Page::Run)?;
                continue;
            }
            let text = match entry.value() {
                KdlValue::String(s) => s.clone(),
                KdlValue::Integer(i) => i.to_string(),
                _ => {
                    return Err(self
                        .err(
                            Page::Run,
                            "rask::invalid_value",
                            "expected a string or int",
                            entry.span(),
                        )
                        .label(NOT_STRING_OR_INT));
                }
            };
            values.push(match entry.ty().map(|t| t.value()) {
                None => PieceValue::Literal(text),
                Some("var") => PieceValue::Var(text),
                Some(other) => {
                    return Err(self
                        .err(
                            Page::Run,
                            "rask::invalid_value",
                            format!("unknown annotation `({other})`; expected `(var)`"),
                            entry.span(),
                        )
                        .label(UNKNOWN_ANNOTATION));
                }
            });
        }
        if values.is_empty() {
            return Err(self
                .err(
                    Page::Run,
                    "rask::missing_value",
                    format!("`{}` needs at least one value", node.name().value()),
                    node.span(),
                )
                .label("no values"));
        }
        Ok(Piece {
            kind,
            values,
            cond: cond.map(|(c, _)| c),
        })
    }

    /// In `node`'s entries, `(var)` must name an option or arg, and `if=`/`unless=` must name a
    /// flag, of this task. In `env` (`single`), the option or arg must also not be variadic.
    fn check_references(&self, task: &Task, node: &KdlNode, single: bool) -> Result<()> {
        let page = if single { Page::Env } else { Page::Run };
        for entry in node.entries() {
            if let Some(key @ ("if" | "unless")) = entry.name().map(|n| n.value()) {
                let name = entry.value().as_string().unwrap_or_default();
                if !task.input(name).is_some_and(|i| i.kind == InputKind::Flag) {
                    return Err(self
                        .err(
                            page,
                            "rask::unknown_input",
                            format!("`{key}={name}` must name a flag"),
                            entry.span(),
                        )
                        .label("not a flag of this task"));
                }
            } else if entry.ty().is_some_and(|t| t.value() == "var") {
                let name = entry.value().as_string().unwrap_or_default();
                match task.input(name) {
                    None => {
                        return Err(self
                            .err(
                                page,
                                "rask::unknown_input",
                                format!("`(var){name}` does not refer to a declared option or arg"),
                                entry.span(),
                            )
                            .label("not declared in this task"));
                    }
                    Some(i) if i.kind == InputKind::Flag => {
                        return Err(self
                            .err(
                                page,
                                "rask::invalid_value",
                                format!("flag `{name}` cannot be used as a value; use `if={name}` or `unless={name}`"),
                                entry.span(),
                            )
                            .label("a flag, not an option or arg"));
                    }
                    Some(i) if single && i.spec.as_ref().is_some_and(|s| s.variadic) => {
                        return Err(self
                            .err(
                                page,
                                "rask::invalid_value",
                                format!("variadic `{name}` cannot be used in `env`"),
                                entry.span(),
                            )
                            .label("a variadic arg"));
                    }
                    Some(_) => {}
                }
            }
        }
        Ok(())
    }

    /// Reads an `if=` or `unless=` entry into `cond`, with the entry's span; a node takes at
    /// most one of them.
    fn cond(
        &self,
        entry: &KdlEntry,
        cond: &mut Option<(Cond, SourceSpan)>,
        page: Page,
    ) -> Result<()> {
        let key = entry.name().map_or("if", |n| n.value());
        if let Some((existing, first)) = cond {
            let e = if existing.negated == (key == "unless") {
                self.err(
                    page,
                    "rask::duplicate",
                    format!("`{key}=` is given more than once"),
                    entry.span(),
                )
                .label("given again here")
                .related(*first, FIRST_DEFINED)
            } else {
                self.err(
                    page,
                    "rask::invalid_value",
                    "use either `if=` or `unless=`, not both",
                    entry.span(),
                )
                .label("a second condition")
            };
            return Err(e);
        }
        let flag = entry.value().as_string().ok_or_else(|| {
            self.err(
                page,
                "rask::invalid_value",
                format!("`{key}` must name a flag"),
                entry.span(),
            )
            .label("not a flag name")
        })?;
        *cond = Some((
            Cond {
                flag: flag.to_string(),
                negated: key == "unless",
            },
            entry.span(),
        ));
        Ok(())
    }

    fn env(&self, node: &KdlNode) -> Result<EnvVar> {
        let name = self.name_arg(node, Page::Env)?;
        let valid = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(self
                .err(
                    Page::Env,
                    "rask::invalid_name",
                    format!("`{name}` is not a valid environment variable name"),
                    node.span(),
                )
                .label("not a valid name"));
        }
        let mut values = node.entries().iter().filter(|e| e.name().is_none()).skip(1);
        let positional = values.next();
        if let Some(extra) = values.next() {
            return Err(self
                .err(
                    Page::Env,
                    "rask::invalid_value",
                    "`env` takes one value",
                    extra.span(),
                )
                .label(UNEXPECTED_VALUE));
        }
        let mut default = None;
        let mut cond = None;
        for entry in node.entries().iter().filter(|e| e.name().is_some()) {
            match entry.name().map(|n| n.value()) {
                Some("default") => default = Some(entry),
                Some("if" | "unless") => self.cond(entry, &mut cond, Page::Env)?,
                Some(other) => {
                    return Err(self
                        .err(
                            Page::Env,
                            "rask::unknown_property",
                            format!("unknown property `{other}`"),
                            entry.span(),
                        )
                        .label(UNKNOWN_PROPERTY));
                }
                None => unreachable!("filtered to properties"),
            }
        }
        let (entry, is_default) = match (positional, default) {
            (Some(_), Some(d)) => {
                return Err(self
                    .err(
                        Page::Env,
                        "rask::invalid_value",
                        format!("`env {name}` takes a value or `default=`, not both"),
                        d.span(),
                    )
                    .label("`default=` after a value"));
            }
            (None, None) => {
                return Err(self
                    .err(
                        Page::Env,
                        "rask::missing_value",
                        format!("`env {name}` needs a value or `default=`"),
                        node.span(),
                    )
                    .label("no value"));
            }
            (Some(v), None) => (v, false),
            (None, Some(d)) => (d, true),
        };
        let text = match entry.value() {
            KdlValue::String(s) => s.clone(),
            KdlValue::Integer(i) => i.to_string(),
            _ => {
                return Err(self
                    .err(
                        Page::Env,
                        "rask::invalid_value",
                        "expected a string or int",
                        entry.span(),
                    )
                    .label(NOT_STRING_OR_INT));
            }
        };
        let value = match entry.ty().map(|t| t.value()) {
            None => EnvValue::Literal(text),
            Some(ty @ ("var" | "cmd")) => {
                if entry.value().as_string().is_none() {
                    return Err(self
                        .err(
                            Page::Env,
                            "rask::invalid_value",
                            format!("`({ty})` needs a string"),
                            entry.span(),
                        )
                        .label("not a string"));
                }
                if ty == "var" {
                    EnvValue::Var(text)
                } else {
                    EnvValue::Cmd(text)
                }
            }
            Some(other) => {
                return Err(self
                    .err(
                        Page::Env,
                        "rask::invalid_value",
                        format!("unknown annotation `({other})`; expected `(var)` or `(cmd)`"),
                        entry.span(),
                    )
                    .label(UNKNOWN_ANNOTATION));
            }
        };
        Ok(EnvVar {
            name,
            default: is_default,
            value,
            cond: cond.map(|(c, _)| c),
        })
    }

    /// The node's first argument, which must be a string.
    fn name_arg(&self, node: &KdlNode, page: Page) -> Result<String> {
        node.entries()
            .iter()
            .find(|e| e.name().is_none())
            .and_then(|e| e.value().as_string())
            .map(str::to_string)
            .ok_or_else(|| {
                self.err(
                    page,
                    "rask::missing_value",
                    format!("`{}` needs a name", node.name().value()),
                    node.span(),
                )
                .label("no name")
            })
    }

    fn desc(&self, node: &KdlNode, page: Page) -> Result<Option<String>> {
        match node
            .entries()
            .iter()
            .find(|e| e.name().is_some_and(|n| n.value() == "desc"))
        {
            None => Ok(None),
            Some(e) => e
                .value()
                .as_string()
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| {
                    self.err(
                        page,
                        "rask::invalid_value",
                        "`desc` must be a string",
                        e.span(),
                    )
                    .label("not a string")
                }),
        }
    }
}

/// Hook names git invokes (githooks(5)).
const GIT_HOOKS: &[&str] = &[
    "applypatch-msg",
    "pre-applypatch",
    "post-applypatch",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-rebase",
    "post-checkout",
    "post-merge",
    "pre-push",
    "pre-receive",
    "update",
    "proc-receive",
    "post-receive",
    "post-update",
    "reference-transaction",
    "push-to-checkout",
    "pre-auto-gc",
    "post-rewrite",
    "sendemail-validate",
    "fsmonitor-watchman",
    "p4-changelist",
    "p4-prepare-changelist",
    "p4-post-changelist",
    "p4-pre-submit",
    "post-index-change",
];

/// The `task` children of a hook or task, matching its calls one to one.
fn call_nodes(node: &KdlNode) -> impl Iterator<Item = &KdlNode> {
    children(node).filter(|c| c.name().value() == "call")
}

fn children(node: &KdlNode) -> impl Iterator<Item = &KdlNode> {
    node.children().into_iter().flat_map(|d| d.nodes())
}

fn literal_text(value: &KdlValue) -> String {
    match value {
        KdlValue::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn ty_article(ty: ValueType) -> &'static str {
    match ty {
        ValueType::String => "a string",
        ValueType::Int => "an int",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syntax_error_without_kdl_label_gets_a_specific_label() {
        let cx = Cx {
            src: NamedSource::new("rask.kdl", "task a {".to_string()),
        };
        let input = std::sync::Arc::new("task a {".to_string());
        let e = kdl::KdlError {
            input: input.clone(),
            diagnostics: vec![kdl::KdlDiagnostic {
                input,
                span: (7, 1).into(),
                message: Some("No closing '}' for child block".to_string()),
                label: None,
                help: None,
                severity: miette::Severity::Error,
            }],
        };
        let d = cx.syntax_error(&e);
        assert_eq!(d.code, "rask::syntax");
        assert_eq!(d.label, "invalid KDL");
    }
}
