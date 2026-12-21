---
title: task
description: The task node — a name, a description, and the inputs, environment and steps it is made of.
weight: 10
---

A task is something you run with `rask <name>`. It declares its command-line inputs, the
environment its commands get, and the steps it runs.

```kdl
task fmt desc="format shell scripts" {
  flag check desc="only check formatting; do not write"
  arg paths string variadic=#true default="scripts" desc="files to format"

  run "shfmt" {
    opt "--diff" if=check
    opt "--write" unless=check
    pos (var)paths
  }
}
```

## task

```text
task <name> [desc="..."] {
  // inputs: flag, option, arg
  // env
  // steps: run, call
}
```

| Argument | Meaning |
|---|---|
| `name` | What you type after `rask`. It cannot contain `.`, and it must be unique among top-level tasks and groups. |

| Property | Meaning | If omitted |
|---|---|---|
| `desc` | Shown in `--help`, in the picker and in the JSON task list. | No description. |

| Child | Meaning |
|---|---|
| [`flag`, `option`, `arg`](inputs.md) | The task's command-line inputs. |
| [`env`](env.md) | An environment variable for the task's commands. |
| [`run`](run.md) | A step: a command to run. |
| [`call`](call.md) | A step: another task to run. |

- A task needs at least one `run` or `call`.
- Steps run in written order and stop at the first one that fails; the task's exit
  status is that step's.
- By convention the inputs come first, then `env`, then the steps. Only the steps depend
  on their order: every `env` applies before the first step, wherever it is written.
- A task can also sit inside a [group](group.md), which changes how it is run
  (`rask <group> <task>`) and called.
