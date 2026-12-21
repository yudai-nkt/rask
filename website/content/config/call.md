---
title: call
description: The call node — running another task as a step, with its inputs set.
weight: 50
---

`call` runs another task as a step, as if it were typed on the command line.

```kdl
task test {
  flag release
  arg filter string default=#null

  run "cargo test" {
    opt "--release" if=release
    pos (var)filter
  }
}

task ci {
  call test "parser" release=#true
  run "cargo build --release"
}
```

`call test "parser" release=#true` is the same as `rask test --release parser`.

## call

```text
call <task> [<arg value>...] [<flag>=#true|#false] [<option>=<value>]
```

| Argument | Meaning |
|---|---|
| `task` | The task to run. A task in a group is written `group.task`, or by its bare name from inside the group; see [calling a task in a group](group.md#calling-a-task-in-a-group). |
| `arg value`... | Values for the called task's args, in order. Args left out take their defaults; required ones must be given. |

| Property | Meaning | If omitted |
|---|---|---|
| `<flag>=#true` or `#false` | Sets a flag of the called task. | The flag is not set. |
| `<option>=<value>` | Sets an option of the called task; a string or an int. | The option's default; a required option must be given. |

`call` has no children.

- A call is checked when rask loads `rask.kdl`: the task must exist and the properties
  must name its flags and options. In a task, the call must also give the called task's
  required inputs.
- A task cannot call itself, directly or through other tasks.
- The called task gets the caller's environment variables; what it sets with `env` stays
  inside it.
- In `--dry-run` output, each call is introduced by a `# <task> <args>` comment line.
- `call` is also how a [hook](hook.md) runs tasks.
