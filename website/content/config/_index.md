---
title: Configuration
linkTitle: Overview
description: How rask.kdl is laid out, and where each of its nodes is described.
weight: 20
---

rask reads `rask.kdl` from the current directory or the nearest parent. The file is
[KDL v2](https://kdl.dev). At the top level it holds three kinds of node: `task`,
`group` and `hook`.

```kdl
task test { run "cargo test" }

group fmt {
  task rust { run "cargo fmt" }
}

hook pre-commit {
  call test
}
```

## The nodes

Each node has its own page. Indentation shows which node goes inside which:

```text
task <name>                   a task, run as rask <name>
├── flag, option, arg         its command-line inputs
├── env                       an environment variable for its commands
├── run "<command>"           a command to run
│   └── opt, pos              words appended to the command
└── call <task>               another task to run
group <name>                  tasks under a shared first word
└── task <name>
hook <git-hook>               tasks to run from a git hook
├── call <task>
└── changed "<glob>"
```

| Page | Nodes |
|---|---|
| [task](task.md) | `task` |
| [Inputs](inputs.md) | `flag`, `option`, `arg`, `choices` |
| [run](run.md) | `run`, `opt`, `pos` |
| [env](env.md) | `env` |
| [call](call.md) | `call` |
| [group](group.md) | `group` |
| [hook](hook.md) | `hook`, `changed` |

Each node is described the same way: its syntax, its arguments (the values written after
the node name), its properties (`key=value`), the nodes it may contain, and an example.

## When mistakes are reported

Mistakes in the file — an unknown node, a reference to an undeclared input, a call to a
task that does not exist — are reported when rask loads it, before anything runs, with
the location in the file. Every mistake is reported at once, not only the first. The
exceptions are in hooks: the input values of a hook's calls and its `changed` glob are
checked when the hook runs.

[`rask doctor`](../cli.md#checking-raskkdl) reports all of these, the hook ones included,
without running anything, along with warnings for things that are probably wrong, such as
an input nothing uses.
