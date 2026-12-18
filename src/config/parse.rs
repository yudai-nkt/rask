//! KDL document → [`Config`], with every validation rask applies to `rask.kdl`.

use kdl::{KdlDocument, KdlEntry, KdlNode, KdlValue};
use miette::{NamedSource, SourceSpan};

use super::{
    Config, ConfigError, DefaultValue, Hook, Input, InputKind, Run, Task, ValueSpec, ValueType,
};

type Result<T> = std::result::Result<T, ConfigError>;

pub fn parse_str(source: &str, file_name: &str) -> Result<Config> {
    let cx = Cx { src: NamedSource::new(file_name, source.to_string()) };
    let doc: KdlDocument = source.parse().map_err(|e: kdl::KdlError| {
        let first = e.diagnostics.first();
        ConfigError {
            message: first
                .and_then(|d| d.message.clone())
                .unwrap_or_else(|| "invalid KDL".to_string()),
            help: first.and_then(|d| d.help.clone()),
            span: first.map(|d| d.span),
            src: cx.src.clone(),
        }
    })?;
    cx.document(&doc)
}

struct Cx {
    src: NamedSource<String>,
}

impl Cx {
    fn err(&self, message: impl Into<String>, span: SourceSpan) -> ConfigError {
        ConfigError { message: message.into(), help: None, span: Some(span), src: self.src.clone() }
    }

    fn document(&self, doc: &KdlDocument) -> Result<Config> {
        let mut tasks: Vec<Task> = Vec::new();
        let mut hooks = Vec::new();
        for node in doc.nodes() {
            match node.name().value() {
                "task" => {
                    let task = self.task(node)?;
                    if tasks.iter().any(|t| t.name == task.name) {
                        return Err(self.err(
                            format!("task `{}` is defined more than once", task.name),
                            node.span(),
                        ));
                    }
                    tasks.push(task);
                }
                "hook" => hooks.push(Hook {}),
                other => {
                    return Err(self.err(
                        format!("unknown node `{other}`; expected `task` or `hook`"),
                        node.span(),
                    ));
                }
            }
        }
        Ok(Config { tasks, hooks })
    }

    fn task(&self, node: &KdlNode) -> Result<Task> {
        let name = self.name_arg(node)?;
        let mut task = Task { name, desc: self.desc(node)?, inputs: Vec::new(), runs: Vec::new() };
        for child in children(node) {
            match child.name().value() {
                "flag" | "option" | "arg" => {
                    let input = self.input(child)?;
                    if task.input(&input.name).is_some() {
                        return Err(self.err(
                            format!("`{}` is declared more than once", input.name),
                            child.span(),
                        ));
                    }
                    if input.kind == InputKind::Arg {
                        self.check_arg_order(&task, &input, child)?;
                    }
                    task.inputs.push(input);
                }
                "run" => task.runs.push(self.run(child)?),
                other => {
                    return Err(self.err(
                        format!(
                            "unknown node `{other}` in task; expected `flag`, `option`, `arg` or `run`"
                        ),
                        child.span(),
                    ));
                }
            }
        }
        if task.runs.is_empty() {
            return Err(self.err(format!("task `{}` has no `run`", task.name), node.span()));
        }
        Ok(task)
    }

    fn check_arg_order(&self, task: &Task, input: &Input, node: &KdlNode) -> Result<()> {
        let Some(prev) = task.inputs.iter().rev().find(|i| i.kind == InputKind::Arg) else {
            return Ok(());
        };
        let prev_spec = prev.spec.as_ref().expect("args have a spec");
        if prev_spec.variadic {
            return Err(self.err(
                format!("variadic arg `{}` must be the last arg", prev.name),
                node.span(),
            ));
        }
        let required = input.spec.as_ref().is_some_and(|s| s.default == DefaultValue::Required);
        if required && prev_spec.default != DefaultValue::Required {
            return Err(self.err(
                format!(
                    "required arg `{}` cannot follow optional arg `{}`",
                    input.name, prev.name
                ),
                node.span(),
            ));
        }
        Ok(())
    }

    fn input(&self, node: &KdlNode) -> Result<Input> {
        let kind = match node.name().value() {
            "flag" => InputKind::Flag,
            "option" => InputKind::Option,
            _ => InputKind::Arg,
        };
        let name = self.name_arg(node)?;
        let args: Vec<&KdlEntry> = node.entries().iter().filter(|e| e.name().is_none()).collect();
        let prop = |key: &str| node.entries().iter().find(|e| e.name().is_some_and(|n| n.value() == key));

        for entry in node.entries() {
            let Some(key) = entry.name() else { continue };
            let allowed = match key.value() {
                "desc" => true,
                "default" => kind != InputKind::Flag,
                "variadic" => kind == InputKind::Arg,
                _ => false,
            };
            if !allowed {
                let message = match (kind, key.value()) {
                    (InputKind::Flag, "default") => "`flag` takes no type or default".to_string(),
                    (_, "variadic") => "`variadic` is only allowed on `arg`".to_string(),
                    (_, other) => format!("unknown property `{other}`"),
                };
                return Err(self.err(message, entry.span()));
            }
        }

        let desc = self.desc(node)?;
        if kind == InputKind::Flag {
            if let Some(extra) = args.get(1) {
                return Err(self.err("`flag` takes no type or default", extra.span()));
            }
            if children(node).next().is_some() {
                return Err(self.err("`flag` takes no children", node.span()));
            }
            return Ok(Input { kind, name, desc, spec: None });
        }

        let ty_entry = args.get(1).ok_or_else(|| {
            self.err(
                format!("`{}` needs a type (`string` or `int`)", node.name().value()),
                node.span(),
            )
        })?;
        let ty = match ty_entry.value().as_string() {
            Some("string") => ValueType::String,
            Some("int") => ValueType::Int,
            _ => {
                return Err(self.err(
                    format!(
                        "unknown type `{}`; expected `string` or `int`",
                        literal_text(ty_entry.value())
                    ),
                    ty_entry.span(),
                ));
            }
        };
        if let Some(extra) = args.get(2) {
            return Err(self.err("unexpected value", extra.span()));
        }

        let variadic = match prop("variadic") {
            None => false,
            Some(e) => e
                .value()
                .as_bool()
                .ok_or_else(|| self.err("`variadic` takes #true or #false", e.span()))?,
        };

        let mut choices = Vec::new();
        for child in children(node) {
            if child.name().value() != "choices" {
                return Err(self.err(
                    format!("unknown node `{}`; expected `choices`", child.name().value()),
                    child.span(),
                ));
            }
            for entry in child.entries() {
                if entry.name().is_some() {
                    return Err(self.err("`choices` takes values only", entry.span()));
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
                    return Err(self.err(
                        format!("default for `{name}` is not one of its choices"),
                        e.span(),
                    ));
                }
                DefaultValue::Value(value)
            }
        };

        Ok(Input { kind, name, desc, spec: Some(ValueSpec { ty, default, variadic, choices }) })
    }

    fn default_value(&self, entry: &KdlEntry, ty: ValueType, name: &str) -> Result<String> {
        self.scalar(entry, ty, name)
            .map_err(|_| self.err(format!("default for `{name}` is not {}", ty_article(ty)), entry.span()))
    }

    /// A string or integer literal checked against `ty`, as text.
    fn scalar(&self, entry: &KdlEntry, ty: ValueType, name: &str) -> Result<String> {
        let text = match entry.value() {
            KdlValue::String(s) => s.clone(),
            KdlValue::Integer(i) => i.to_string(),
            _ => return Err(self.err(format!("value for `{name}` must be a string or int"), entry.span())),
        };
        if ty == ValueType::Int && text.parse::<i64>().is_err() {
            return Err(self.err(format!("`{text}` is not an int (for `{name}`)"), entry.span()));
        }
        Ok(text)
    }

    fn run(&self, node: &KdlNode) -> Result<Run> {
        let base = node
            .entries()
            .iter()
            .find(|e| e.name().is_none())
            .and_then(|e| e.value().as_string())
            .ok_or_else(|| self.err("`run` needs a command string", node.span()))?;
        Ok(Run { base: base.to_string() })
    }

    /// The node's first argument, which must be a string.
    fn name_arg(&self, node: &KdlNode) -> Result<String> {
        node.entries()
            .iter()
            .find(|e| e.name().is_none())
            .and_then(|e| e.value().as_string())
            .map(str::to_string)
            .ok_or_else(|| self.err(format!("`{}` needs a name", node.name().value()), node.span()))
    }

    fn desc(&self, node: &KdlNode) -> Result<Option<String>> {
        match node.entries().iter().find(|e| e.name().is_some_and(|n| n.value() == "desc")) {
            None => Ok(None),
            Some(e) => e
                .value()
                .as_string()
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| self.err("`desc` must be a string", e.span())),
        }
    }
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
