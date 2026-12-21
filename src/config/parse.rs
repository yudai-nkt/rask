//! KDL document → [`Config`], with every validation rask applies to `rask.kdl`.

// `Diagnostic` carries the whole source for miette; it is built once per error found, so its
// size on the error path does not matter.
#![allow(clippy::result_large_err)]

use std::cell::RefCell;

use kdl::{KdlDocument, KdlEntry, KdlNode, KdlValue};
use miette::{NamedSource, SourceSpan};

use crate::diagnostic::{self, Diagnostic, Page, Severity};
use crate::invocation;

use super::{
    Analysis, CallValue, Cond, Config, DefaultValue, EnvValue, EnvVar, GIT_HOOKS, Group, Hook,
    Input, InputKind, Piece, PieceKind, PieceValue, Run, Step, Task, TaskCall, ValueSpec,
    ValueType,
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

/// Every problem in `source`, and the model of the parts without problems (`None` only when the
/// KDL itself does not parse).
pub fn analyze(source: &str, file_name: &str) -> Analysis {
    let cx = Cx {
        src: NamedSource::new(file_name, source.to_string()),
        errors: RefCell::new(Vec::new()),
    };
    let (config, hooks) = match source.parse::<KdlDocument>() {
        Ok(doc) => {
            let (config, hooks) = cx.document(&doc);
            (Some(config), hooks)
        }
        Err(e) => {
            for d in cx.syntax_errors(&e) {
                cx.report(d);
            }
            (None, Vec::new())
        }
    };
    let mut diagnostics = cx.errors.into_inner();
    diagnostic::sort(&mut diagnostics);
    let hook_names = hooks.iter().map(|h| h.name.clone()).collect();
    let changed_globs = hooks
        .into_iter()
        .filter_map(|h| Some((h.changed?, h.changed_span?)))
        .collect();
    Analysis {
        config,
        hook_names,
        changed_globs,
        diagnostics,
        src: cx.src,
    }
}

struct Cx {
    src: NamedSource<String>,
    /// Errors found so far; each node is checked on its own, so one error does not stop others.
    errors: RefCell<Vec<Diagnostic>>,
}

/// A task as parsed, before calls are resolved and checked.
struct ParsedTask<'a> {
    task: Task,
    node: &'a KdlNode,
    /// The `call` children, one per call in `task.steps`.
    calls: Vec<CallSite<'a>>,
    /// No error in the task or any of its children.
    ok: bool,
    /// The task holds its name: it is not a duplicate of an earlier one. A duplicate is still
    /// checked, but calls never resolve to it.
    registered: bool,
}

/// A hook as parsed, before calls are resolved and checked.
struct ParsedHook<'a> {
    hook: Hook,
    node: &'a KdlNode,
    /// The `call` children, one per entry of `hook.tasks`.
    calls: Vec<CallSite<'a>>,
    ok: bool,
}

/// The node a call was parsed from.
struct CallSite<'a> {
    node: &'a KdlNode,
    /// The call's task name was resolved to an existing task's full name.
    resolved: bool,
}

impl<'a> CallSite<'a> {
    fn new(node: &'a KdlNode) -> Self {
        CallSite {
            node,
            resolved: false,
        }
    }
}

/// A group as parsed, with its tasks.
struct ParsedGroup<'a> {
    group: Group,
    members: Vec<ParsedTask<'a>>,
    /// Member names reported as invalid (they contain `.`).
    invalid_names: Vec<String>,
    /// No error in the group node itself or its non-task children.
    ok: bool,
}

impl Cx {
    fn report(&self, d: Diagnostic) {
        self.errors.borrow_mut().push(d);
    }

    /// The value, or `None` after reporting the error.
    fn check<T>(&self, result: Result<T>) -> Option<T> {
        result.map_err(|e| self.report(e)).ok()
    }

    /// Every KDL syntax error, with kdl's own message, label and help where it gives them.
    fn syntax_errors(&self, e: &kdl::KdlError) -> Vec<Diagnostic> {
        let diagnostic = |d: Option<&kdl::KdlDiagnostic>| Diagnostic {
            severity: Severity::Error,
            code: "rask::syntax",
            message: d
                .and_then(|d| d.message.clone())
                .unwrap_or_else(|| "invalid KDL".to_string()),
            span: d.map(|d| d.span),
            label: d
                .and_then(|d| d.label.clone())
                .unwrap_or_else(|| "invalid KDL".to_string()),
            related: Vec::new(),
            help: d.and_then(|d| d.help.clone()),
            url: Some(Page::Overview.url()),
            src: Some(self.src.clone()),
        };
        if e.diagnostics.is_empty() {
            return vec![diagnostic(None)];
        }
        e.diagnostics.iter().map(|d| diagnostic(Some(d))).collect()
    }

    fn err(
        &self,
        page: Page,
        code: &'static str,
        message: impl Into<String>,
        span: SourceSpan,
    ) -> Diagnostic {
        Diagnostic::at(Severity::Error, page, code, message, span, &self.src)
    }

    /// Checks every node, reporting each error, and returns the tasks, groups and hooks that
    /// have no error and call only such tasks, along with every hook whose name parsed.
    fn document(&self, doc: &KdlDocument) -> (Config, Vec<Hook>) {
        let mut tasks: Vec<ParsedTask> = Vec::new();
        // Each with whether it is free of errors.
        let mut groups: Vec<(Group, bool)> = Vec::new();
        let mut hooks: Vec<ParsedHook> = Vec::new();
        // Names of top-level tasks and groups, which share one namespace, with their nodes.
        let mut top_level: Vec<(String, &KdlNode)> = Vec::new();
        // Task names that were reported as invalid, with the group they were written in
        // (`None` at top level): calls to them from there raise nothing further.
        let mut invalid_names: Vec<(Option<String>, String)> = Vec::new();
        for node in doc.nodes() {
            match node.name().value() {
                "task" => {
                    let Some(task) = self.task(node, None) else {
                        let name = self.name_arg(node, Page::Task).ok();
                        invalid_names.extend(name.filter(|n| n.contains('.')).map(|n| (None, n)));
                        continue;
                    };
                    let name = task.task.name.clone();
                    if let Some((_, first)) = top_level.iter().find(|(n, _)| *n == name) {
                        let message = if groups.iter().any(|(g, _)| g.name == name) {
                            format!("`{name}` is defined more than once")
                        } else {
                            format!("task `{name}` is defined more than once")
                        };
                        self.report(
                            self.err(Page::Task, "rask::duplicate", message, node.span())
                                .label(DEFINED_AGAIN)
                                .related(first.span(), FIRST_DEFINED),
                        );
                        tasks.push(ParsedTask {
                            ok: false,
                            registered: false,
                            ..task
                        });
                        continue;
                    }
                    top_level.push((name, node));
                    tasks.push(task);
                }
                "group" => {
                    let Some(group) = self.group(node) else {
                        continue;
                    };
                    let name = &group.group.name;
                    if let Some((_, first)) = top_level.iter().find(|(n, _)| n == name) {
                        self.report(
                            self.err(
                                Page::Group,
                                "rask::duplicate",
                                format!("`{name}` is defined more than once"),
                                node.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(first.span(), FIRST_DEFINED),
                        );
                        continue;
                    }
                    top_level.push((name.clone(), node));
                    let scope = Some(name.clone());
                    invalid_names
                        .extend(group.invalid_names.into_iter().map(|n| (scope.clone(), n)));
                    // In a group with an error, its tasks count as failed too.
                    for mut member in group.members {
                        member.ok &= group.ok;
                        tasks.push(member);
                    }
                    groups.push((group.group, group.ok));
                }
                "hook" => {
                    let Some(hook) = self.hook(node) else {
                        continue;
                    };
                    if let Some(first) = hooks.iter().find(|h| h.hook.name == hook.hook.name) {
                        self.report(
                            self.err(
                                Page::Hook,
                                "rask::duplicate",
                                format!("hook `{}` is defined more than once", hook.hook.name),
                                node.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(first.node.span(), FIRST_DEFINED),
                        );
                        hooks.push(ParsedHook { ok: false, ..hook });
                        continue;
                    }
                    hooks.push(hook);
                }
                other => self.report(
                    self.err(
                        Page::Overview,
                        "rask::unknown_node",
                        format!("unknown node `{other}`; expected `task`, `group` or `hook`"),
                        node.span(),
                    )
                    .label(UNKNOWN_NODE),
                ),
            }
        }
        let group_list: Vec<Group> = groups.iter().map(|(g, _)| g.clone()).collect();
        self.resolve_calls(&mut tasks, &mut hooks, &group_list, &invalid_names);
        // Calls to these tasks are not checked further: what they would be checked against
        // may be what is broken.
        let broken: Vec<String> = tasks
            .iter()
            .filter(|t| t.registered && !t.ok)
            .map(|t| t.task.full_name())
            .collect();
        let lookup = Config {
            tasks: registered(&tasks),
            groups: Vec::new(),
            hooks: Vec::new(),
        };
        for hook in &mut hooks {
            for (call, site) in hook.hook.tasks.iter().zip(&hook.calls) {
                if !site.resolved || broken.contains(&call.task) {
                    continue;
                }
                let callee = lookup.task(&call.task).expect("resolved");
                hook.ok &= self
                    .check(self.check_props(callee, call, site.node))
                    .is_some();
            }
        }
        for task in &mut tasks {
            for (call, site) in task.task.calls().zip(&task.calls) {
                if !site.resolved || broken.contains(&call.task) {
                    continue;
                }
                let callee = lookup.task(&call.task).expect("resolved");
                task.ok &= self
                    .check(self.check_call(callee, call, site.node))
                    .is_some();
            }
        }
        self.check_cycles(&mut tasks, &broken);

        // Keep only what is free of errors, and drop what calls something dropped, until
        // nothing more is dropped.
        let mut keep: Vec<bool> = tasks.iter().map(|t| t.ok).collect();
        loop {
            let kept = |name: &str| {
                tasks
                    .iter()
                    .zip(&keep)
                    .any(|(t, k)| *k && t.task.full_name() == name)
            };
            let dropped: Vec<usize> = (0..tasks.len())
                .filter(|&i| keep[i] && !tasks[i].task.calls().all(|c| kept(&c.task)))
                .collect();
            if dropped.is_empty() {
                break;
            }
            for i in dropped {
                keep[i] = false;
            }
        }
        let tasks: Vec<Task> = tasks
            .into_iter()
            .zip(keep)
            .filter(|(_, k)| *k)
            .map(|(t, _)| t.task)
            .collect();
        let groups = groups
            .into_iter()
            .filter(|(g, ok)| *ok && tasks.iter().any(|t| t.group.as_ref() == Some(&g.name)))
            .map(|(g, _)| g)
            .collect();
        let parsed: Vec<Hook> = hooks.iter().map(|h| h.hook.clone()).collect();
        let hooks = hooks
            .into_iter()
            .filter(|h| {
                h.ok && h
                    .hook
                    .tasks
                    .iter()
                    .all(|c| tasks.iter().any(|t| t.full_name() == c.task))
            })
            .map(|h| h.hook)
            .collect();
        let config = Config {
            tasks,
            groups,
            hooks,
        };
        (config, parsed)
    }

    /// `group <name> { task ... }`: `None` (after reporting) when its name is not usable.
    fn group<'a>(&self, node: &'a KdlNode) -> Option<ParsedGroup<'a>> {
        let name = self.check(self.name_arg(node, Page::Group))?;
        if name.contains('.') {
            self.report(
                self.err(
                    Page::Group,
                    "rask::invalid_name",
                    "group names cannot contain `.`",
                    node.span(),
                )
                .label("name contains `.`"),
            );
            return None;
        }
        let desc = self.check(self.desc(node, Page::Group));
        let group = Group {
            desc: desc.clone().flatten(),
            name,
            span: node.span(),
        };
        // A non-task child failed; failed tasks fail only themselves.
        let mut child_failed = false;
        let mut members: Vec<ParsedTask> = Vec::new();
        let mut invalid_names = Vec::new();
        let mut wrote_task = false;
        for child in children(node) {
            match child.name().value() {
                "task" => {
                    wrote_task = true;
                    let Some(task) = self.task(child, Some(&group.name)) else {
                        let name = self.name_arg(child, Page::Task).ok();
                        invalid_names.extend(name.filter(|n| n.contains('.')));
                        continue;
                    };
                    if let Some(first) = members.iter().find(|t| t.task.name == task.task.name) {
                        self.report(
                            self.err(
                                Page::Task,
                                "rask::duplicate",
                                format!(
                                    "task `{}` is defined more than once",
                                    task.task.full_name()
                                ),
                                child.span(),
                            )
                            .label(DEFINED_AGAIN)
                            .related(first.node.span(), FIRST_DEFINED),
                        );
                        members.push(ParsedTask {
                            ok: false,
                            registered: false,
                            ..task
                        });
                        continue;
                    }
                    members.push(task);
                }
                "group" => {
                    child_failed = true;
                    self.report(
                        self.err(
                            Page::Group,
                            "rask::unknown_node",
                            "groups cannot be nested",
                            child.span(),
                        )
                        .label("group inside a group"),
                    );
                }
                other => {
                    child_failed = true;
                    self.report(
                        self.err(
                            Page::Group,
                            "rask::unknown_node",
                            format!("unknown node `{other}` in group; expected `task`"),
                            child.span(),
                        )
                        .label(UNKNOWN_NODE),
                    );
                }
            }
        }
        // Only unknown nodes fail here, and one may be the `task` meant to be there.
        if !wrote_task && !child_failed {
            child_failed = true;
            self.report(
                self.err(
                    Page::Group,
                    "rask::missing_value",
                    format!("group `{}` has no tasks", group.name),
                    node.span(),
                )
                .label("no `task` in this group"),
            );
        }
        Some(ParsedGroup {
            group,
            members,
            invalid_names,
            ok: desc.is_some() && !child_failed,
        })
    }

    /// Rewrites every call's name to the callee's full name, resolved from the caller's group.
    /// Every task whose name parsed is a callee, with or without errors; calls to
    /// `invalid_names` from the group they were written in are left unresolved without an
    /// error.
    fn resolve_calls(
        &self,
        tasks: &mut [ParsedTask],
        hooks: &mut [ParsedHook],
        groups: &[Group],
        invalid_names: &[(Option<String>, String)],
    ) {
        let invalid = |group: &Option<String>, name: &str| {
            invalid_names.iter().any(|(g, n)| g == group && n == name)
        };
        let lookup = Config {
            tasks: registered(tasks),
            groups: groups.to_vec(),
            hooks: Vec::new(),
        };
        for hook in hooks {
            let caller = format!("hook `{}` refers to", hook.hook.name);
            for (call, site) in hook.hook.tasks.iter_mut().zip(&mut hook.calls) {
                if invalid(&None, &call.task) {
                    continue;
                }
                match self.resolve(&lookup, None, &caller, call, site.node) {
                    Ok(full) => {
                        call.task = full;
                        site.resolved = true;
                    }
                    Err(e) => {
                        self.report(e);
                        hook.ok = false;
                    }
                }
            }
        }
        for task in tasks {
            let caller = format!("task `{}` calls", task.task.full_name());
            let group = task.task.group.clone();
            let calls = task.task.steps.iter_mut().filter_map(|s| match s {
                Step::Call(call) => Some(call),
                Step::Run(_) => None,
            });
            for (call, site) in calls.zip(&mut task.calls) {
                if invalid(&group, &call.task) {
                    continue;
                }
                match self.resolve(&lookup, group.as_deref(), &caller, call, site.node) {
                    Ok(full) => {
                        call.task = full;
                        site.resolved = true;
                    }
                    Err(e) => {
                        self.report(e);
                        task.ok = false;
                    }
                }
            }
        }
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
                // A group whose tasks all failed to parse has no example to give.
                let example = call
                    .args
                    .first()
                    .filter(|a| members.iter().any(|t| &t.name == *a))
                    .or(members.first().map(|t| &t.name))
                    .map_or(String::new(), |t| format!(", e.g. `call {single}.{t}`"));
                Err(self
                    .err(
                        Page::Call,
                        "rask::unknown_task",
                        format!("`{single}` is a group; call one of its tasks{example}"),
                        node.span(),
                    )
                    .label("a group, not a task"))
            }
            (None, _) => Err(unknown(name, "")),
        }
    }

    /// `hook <name> ...`: `None` (after reporting) when its name is not usable.
    fn hook<'a>(&self, node: &'a KdlNode) -> Option<ParsedHook<'a>> {
        let name = self.check(self.name_arg(node, Page::Hook))?;
        if !GIT_HOOKS.contains(&name.as_str()) {
            self.report(
                self.err(
                    Page::Hook,
                    "rask::invalid_name",
                    format!("unknown git hook `{name}`"),
                    node.span(),
                )
                .label("not a git hook"),
            );
            return None;
        }
        let parallel = self.check(self.hook_props(node, &name));
        let mut ok = parallel.is_some();
        let mut tasks = Vec::new();
        let mut calls = Vec::new();
        let mut changed = None;
        let mut changed_span = None;
        for child in children(node) {
            let result = match child.name().value() {
                "call" => self.call(child).map(|call| {
                    tasks.push(call);
                    calls.push(CallSite::new(child));
                }),
                "task" => Err(self.task_as_call(child, "hook")),
                "changed" => self.changed(child, &name).map(|glob| {
                    changed = Some(glob);
                    changed_span = child
                        .entries()
                        .iter()
                        .find(|e| e.name().is_none())
                        .map(|e| e.span());
                }),
                other => Err(self
                    .err(
                        Page::Hook,
                        "rask::unknown_node",
                        format!("unknown node `{other}` in hook; expected `call` or `changed`"),
                        child.span(),
                    )
                    .label(UNKNOWN_NODE)),
            };
            ok &= self.check(result).is_some();
        }
        Some(ParsedHook {
            hook: Hook {
                name,
                parallel: parallel.unwrap_or(false),
                tasks,
                changed,
                changed_span,
                span: node.span(),
            },
            node,
            calls,
            ok,
        })
    }

    /// A hook's properties: whether it runs its tasks in parallel.
    fn hook_props(&self, node: &KdlNode, name: &str) -> Result<bool> {
        let mut parallel = false;
        for entry in node.entries() {
            match entry.name().map(|n| n.value()) {
                None if entry.value().as_string() == Some(name) => {}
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
        Ok(parallel)
    }

    /// `changed <glob>` in hook `hook`.
    fn changed(&self, node: &KdlNode, hook: &str) -> Result<String> {
        if hook != "pre-commit" {
            return Err(self
                .err(
                    Page::Hook,
                    "rask::unknown_node",
                    "`changed` is only supported in `pre-commit`",
                    node.span(),
                )
                .label("not in `pre-commit`"));
        }
        self.name_arg(node, Page::Hook)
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
        Ok(TaskCall {
            task,
            args,
            props,
            span: node.span(),
        })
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

    /// A call inside a task must give `callee` valid inputs.
    fn check_call(&self, callee: &Task, call: &TaskCall, node: &KdlNode) -> Result<()> {
        self.check_props(callee, call, node)?;
        invocation::from_call(callee, call)
            .and_then(|provided| invocation::resolve(callee, provided))
            .map_err(|e| {
                self.err(
                    Page::Call,
                    "rask::call_value",
                    format!("`call {}`: {e}", call.task),
                    node.span(),
                )
                .label(format!("does not fit the inputs of `{}`", call.task))
            })?;
        Ok(())
    }

    /// Calls must not form a cycle: three-color depth-first search over the call graph, leaving
    /// out calls that were not resolved and calls to `broken` tasks. Each call that closes a
    /// cycle is reported, and its task marked as failed.
    fn check_cycles(&self, tasks: &mut [ParsedTask], broken: &[String]) {
        #[derive(Clone, Copy, PartialEq)]
        enum Color {
            Unvisited,
            OnStack,
            Done,
        }
        let names: Vec<String> = tasks.iter().map(|t| t.task.full_name()).collect();
        // For each task, the tasks it calls, with the call's node.
        let edges: Vec<Vec<(usize, &KdlNode)>> = tasks
            .iter()
            .map(|t| {
                t.task
                    .calls()
                    .zip(&t.calls)
                    .filter(|(call, site)| site.resolved && !broken.contains(&call.task))
                    .map(|(call, site)| {
                        let callee = names.iter().position(|n| *n == call.task);
                        (callee.expect("resolved"), site.node)
                    })
                    .collect()
            })
            .collect();
        let mut closing: Vec<usize> = Vec::new();
        let mut color = vec![Color::Unvisited; tasks.len()];
        for start in 0..tasks.len() {
            if color[start] != Color::Unvisited {
                continue;
            }
            // Each frame: a task and how many of its calls have been followed.
            let mut stack = vec![(start, 0usize)];
            color[start] = Color::OnStack;
            while let Some(&(task, i)) = stack.last() {
                stack.last_mut().expect("non-empty").1 += 1;
                let Some(&(callee, node)) = edges[task].get(i) else {
                    color[task] = Color::Done;
                    stack.pop();
                    continue;
                };
                match color[callee] {
                    Color::Done => {}
                    Color::Unvisited => {
                        color[callee] = Color::OnStack;
                        stack.push((callee, 0));
                    }
                    Color::OnStack => {
                        let from = stack.iter().position(|&(t, _)| t == callee).unwrap();
                        let path: Vec<&str> = stack[from..]
                            .iter()
                            .map(|&(t, _)| names[t].as_str())
                            .chain([names[callee].as_str()])
                            .collect();
                        self.report(
                            self.err(
                                Page::Call,
                                "rask::call_cycle",
                                format!(
                                    "task `{}` calls itself: {}",
                                    names[callee],
                                    path.join(" → ")
                                ),
                                node.span(),
                            )
                            .label("closes the cycle"),
                        );
                        closing.push(task);
                    }
                }
            }
        }
        for task in closing {
            tasks[task].ok = false;
        }
    }

    /// `task <name> ...`: `None` (after reporting) when its name is not usable. Each child is
    /// checked on its own; an input or env that fails still claims its name, so references to
    /// it are not reported again.
    fn task<'a>(&self, node: &'a KdlNode, group: Option<&str>) -> Option<ParsedTask<'a>> {
        let name = self.check(self.name_arg(node, Page::Task))?;
        if name.contains('.') {
            self.report(
                self.err(
                    Page::Task,
                    "rask::invalid_name",
                    "task names cannot contain `.`",
                    node.span(),
                )
                .label("name contains `.`"),
            );
            return None;
        }
        let desc = self.check(self.desc(node, Page::Task));
        let mut task = Task {
            name,
            group: group.map(str::to_string),
            desc: desc.clone().flatten(),
            inputs: Vec::new(),
            envs: Vec::new(),
            steps: Vec::new(),
            span: node.span(),
        };
        let mut calls = Vec::new();
        // Every input and env name, with the node that first claimed it, failed or not.
        let mut inputs: Vec<(String, &KdlNode)> = Vec::new();
        let mut envs: Vec<(String, &KdlNode)> = Vec::new();
        // Inputs that failed: references to them are not checked.
        let mut broken_inputs: Vec<String> = Vec::new();
        // Children that parsed, to check their references once all inputs are known.
        let mut runs = Vec::new();
        let mut env_nodes = Vec::new();
        let mut wrote_steps = false;
        let mut child_failed = false;
        // A child failed that may be a mistyped `run` or `call`.
        let mut mistyped = false;
        for child in children(node) {
            let result = match child.name().value() {
                "flag" | "option" | "arg" => {
                    let result = self.input(child).and_then(|input| {
                        self.unique(&inputs, &input.name, child, Page::Inputs, || {
                            format!("`{}` is declared more than once", input.name)
                        })?;
                        if input.kind == InputKind::Arg {
                            self.check_arg_order(&task, &input, child)?;
                        }
                        Ok(input)
                    });
                    let name = match &result {
                        Ok(input) => Some(input.name.clone()),
                        Err(_) => self.name_arg(child, Page::Inputs).ok(),
                    };
                    if let Some(name) = name.filter(|n| !inputs.iter().any(|(i, _)| i == n)) {
                        if result.is_err() {
                            broken_inputs.push(name.clone());
                        }
                        inputs.push((name, child));
                    }
                    result.map(|input| task.inputs.push(input))
                }
                "env" => {
                    let result = self.env(child).and_then(|env| {
                        self.unique(&envs, &env.name, child, Page::Env, || {
                            format!("`env {}` is declared more than once", env.name)
                        })?;
                        Ok(env)
                    });
                    let name = match &result {
                        Ok(env) => Some(env.name.clone()),
                        Err(_) => self.env_name(child).ok(),
                    };
                    if let Some(name) = name.filter(|n| !envs.iter().any(|(e, _)| e == n)) {
                        envs.push((name, child));
                    }
                    result.map(|env| {
                        task.envs.push(env);
                        env_nodes.push(child);
                    })
                }
                "run" => {
                    wrote_steps = true;
                    self.run(child).map(|run| {
                        task.steps.push(Step::Run(run));
                        runs.push(child);
                    })
                }
                "call" => {
                    wrote_steps = true;
                    self.call(child).map(|call| {
                        task.steps.push(Step::Call(call));
                        calls.push(CallSite::new(child));
                    })
                }
                "task" => {
                    mistyped = true;
                    Err(self.task_as_call(child, "task"))
                }
                other => {
                    mistyped = true;
                    Err(self
                    .err(
                        Page::Task,
                        "rask::unknown_node",
                        format!(
                            "unknown node `{other}` in task; expected `flag`, `option`, `arg`, `env`, `run` or `call`"
                        ),
                        child.span(),
                    )
                    .label(UNKNOWN_NODE))
                }
            };
            child_failed |= self.check(result).is_none();
        }
        if !wrote_steps && !mistyped {
            child_failed = true;
            self.report(
                self.err(
                    Page::Task,
                    "rask::missing_value",
                    format!("task `{}` has no `run` or `call`", task.full_name()),
                    node.span(),
                )
                .label("no `run` or `call` in this task"),
            );
        }
        for run in runs {
            let result = children(run)
                .try_for_each(|piece| self.check_references(&task, &broken_inputs, piece, false));
            child_failed |= self.check(result).is_none();
        }
        for env in env_nodes {
            let result = self.check_references(&task, &broken_inputs, env, true);
            child_failed |= self.check(result).is_none();
        }
        Some(ParsedTask {
            task,
            node,
            calls,
            ok: desc.is_some() && !child_failed,
            registered: true,
        })
    }

    /// `name` must not be among `declared` yet.
    fn unique(
        &self,
        declared: &[(String, &KdlNode)],
        name: &str,
        node: &KdlNode,
        page: Page,
        message: impl FnOnce() -> String,
    ) -> Result<()> {
        match declared.iter().find(|(n, _)| n == name) {
            None => Ok(()),
            Some((_, first)) => Err(self
                .err(page, "rask::duplicate", message(), node.span())
                .label(DEFINED_AGAIN)
                .related(first.span(), FIRST_DEFINED)),
        }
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
                span: node.span(),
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
            span: node.span(),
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
    /// Names in `broken` are inputs that failed to parse, so references to them are skipped.
    fn check_references(
        &self,
        task: &Task,
        broken: &[String],
        node: &KdlNode,
        single: bool,
    ) -> Result<()> {
        let page = if single { Page::Env } else { Page::Run };
        for entry in node.entries() {
            if let Some(key @ ("if" | "unless")) = entry.name().map(|n| n.value()) {
                let name = entry.value().as_string().unwrap_or_default();
                if broken.iter().any(|b| b == name) {
                    continue;
                }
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
                if broken.iter().any(|b| b == name) {
                    continue;
                }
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

    /// `env`'s first argument, which must be a valid environment variable name.
    fn env_name(&self, node: &KdlNode) -> Result<String> {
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
        Ok(name)
    }

    fn env(&self, node: &KdlNode) -> Result<EnvVar> {
        let name = self.env_name(node)?;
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

/// The tasks that hold their names, for looking up callees.
fn registered(tasks: &[ParsedTask]) -> Vec<Task> {
    tasks
        .iter()
        .filter(|t| t.registered)
        .map(|t| t.task.clone())
        .collect()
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
            errors: RefCell::new(Vec::new()),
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
        let d = cx.syntax_errors(&e).remove(0);
        assert_eq!(d.code, "rask::syntax");
        assert_eq!(d.label, "invalid KDL");
    }
}
