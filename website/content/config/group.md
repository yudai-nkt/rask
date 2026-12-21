---
title: group
description: The group node — tasks under a shared first word, and how calls name them.
weight: 60
---

A group collects tasks under a shared first word.

```kdl
group lint desc="run linters" {
  task rust desc="run clippy" {
    run "cargo clippy --all-targets -- -D warnings"
  }
  task sh desc="run shellcheck" {
    run "shellcheck scripts/*.sh"
  }
}
```

```console
$ rask lint rust
$ rask lint --help
```

## group

```text
group <name> [desc="..."] {
  task <name> { ... }
  ...
}
```

| Argument | Meaning |
|---|---|
| `name` | The first word of its tasks' commands. It cannot contain `.`, and a group and a top-level task cannot share a name. |

| Property | Meaning | If omitted |
|---|---|---|
| `desc` | Shown in `rask <group> --help`. | No description. |

| Child | Meaning |
|---|---|
| [`task`](task.md) | A task of the group, run as `rask <group> <task>`. At least one. |

- A group holds only `task` nodes. It has no inputs, `env` or steps of its own, and
  groups cannot be nested.
- `rask lint` alone works like `rask` alone, limited to the group: a picker in a
  terminal, the group's tasks as JSON otherwise.

## Calling a task in a group

[Calls](call.md) name a task in a group with a `.`:

- From a top-level task or a hook, write `call lint.rust`.
- Inside a group, write the bare name: in `group lint`, `call rust` means `lint.rust`.
  A task in a group can call only tasks of the same group.
