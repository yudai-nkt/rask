---
title: env
description: The env node — environment variables for a task's commands, from literals, inputs or the output of a command.
weight: 40
---

`env` sets an environment variable for the task's commands, including the tasks it
calls.

```kdl
task pin desc="pin GitHub Actions" {
  flag verbose
  option level string default=#null
  env GITHUB_TOKEN default=(cmd)"gh auth token"
  env LOG_LEVEL (var)level
  env RUST_LOG "debug" if=verbose

  run "pinact run"
}
```

## env

```text
env <NAME> <value> [if=<flag> | unless=<flag>]
env <NAME> default=<value> [if=<flag> | unless=<flag>]
```

| Argument | Meaning |
|---|---|
| `NAME` | The variable's name: letters, digits and `_`, not starting with a digit. A variable may be declared once per task. |
| `value` | The [value](#values) to set. Give either this or `default=`, not both. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | A [value](#values) set only when the variable is not already set or is empty. | The variable is always set. |
| `if` | Set the variable only when this flag of the task is set. | Always set. |
| `unless` | Set the variable only when this flag of the task is not set. | Always set. |

`env` has no children.

- Wherever it is written in the task, `env` applies before the first step. By
  convention it comes after the inputs.
- Lines are applied in written order, so a later `(cmd)` sees the variables set before
  it.
- A called task gets the caller's variables; what it sets with `env` stays inside that
  call.
- `if=` and `unless=` work as on [`opt` and `pos`](run.md#conditions-if-and-unless): a
  line takes at most one of them.
- `--dry-run` shows the variables as `export` lines before the commands.

## Values

| Value | Sets |
|---|---|
| a string or an int | That value. |
| `(var)<name>` | The value of an option or arg of the task (not a variadic arg). If it refers to an input left out with `default=#null`, the line is dropped. |
| `(cmd)"<command>"` | The standard output of a shell command, with trailing newlines removed. If the command fails, the task fails. In `default=`, it runs only when the value is needed. |
